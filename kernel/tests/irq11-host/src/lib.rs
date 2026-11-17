#[cfg(test)]
#[path = "../../../src/syscall/irq_mask.rs"]
mod production;

#[cfg(test)]
mod tests {
    use super::production::mask_if_unbound;
    use spin::Mutex;

    #[derive(Clone, Copy)]
    struct Binding {
        irq: u16,
        incarnation: u64,
    }

    fn binding(irq: u16, incarnation: u64) -> Option<Binding> {
        Some(Binding { irq, incarnation })
    }

    #[test]
    fn effect_runs_with_registry_excluded() {
        let registry = Mutex::new([None::<Binding>; 16]);
        let result = mask_if_unbound(
            &registry,
            9,
            |b| b.irq,
            |irq| {
                assert_eq!(irq, 9);
                assert!(
                    registry.try_lock().is_none(),
                    "consult and effect need one hold"
                );
                Ok::<_, ()>(())
            },
        );
        assert_eq!(result, Ok(true));
        assert!(registry.try_lock().is_some());
    }

    #[test]
    fn rebound_incarnation_prevents_a_stale_mask() {
        let registry = Mutex::new([binding(9, 2), None]);
        assert_eq!(
            mask_if_unbound(
                &registry,
                9,
                |b| b.irq,
                |_| -> Result<(), ()> { panic!("new binding masked") }
            ),
            Ok(false)
        );
        assert_eq!(registry.lock()[0].unwrap().incarnation, 2);
    }

    #[test]
    fn surviving_shared_binding_keeps_the_line_armed() {
        let registry = Mutex::new([binding(9, 1), binding(9, 2)]);
        registry.lock()[0] = None;
        assert_eq!(
            mask_if_unbound(
                &registry,
                9,
                |b| b.irq,
                |_| -> Result<(), ()> { panic!("survivor masked") }
            ),
            Ok(false)
        );
    }

    #[test]
    fn other_lines_do_not_suppress_a_required_mask() {
        let registry = Mutex::new([binding(8, 1), None]);
        let mut calls = 0;
        assert_eq!(
            mask_if_unbound(
                &registry,
                9,
                |b| b.irq,
                |_| {
                    calls += 1;
                    Ok::<_, ()>(())
                }
            ),
            Ok(true)
        );
        assert_eq!(calls, 1);
        assert_eq!(registry.lock()[0].unwrap().incarnation, 1);
    }

    #[test]
    fn backend_failure_propagates_and_releases_the_hold() {
        let registry = Mutex::new([None::<Binding>; 16]);
        assert_eq!(
            mask_if_unbound(&registry, 9, |b| b.irq, |_| Err("refused")),
            Err("refused")
        );
        assert!(registry.try_lock().is_some());
    }

    fn assert_rebind_waits_for_mask(backend_result: Result<(), &'static str>) {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::{Arc, mpsc};
        use std::time::Duration;
        let registry = Arc::new(Mutex::new([None::<Binding>; 16]));
        let masked = Arc::new(AtomicBool::new(false));
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let (attempt_tx, attempt_rx) = mpsc::channel();
        let (rebound_tx, rebound_rx) = mpsc::channel();
        let old_registry = registry.clone();
        let old_masked = masked.clone();
        let old = std::thread::spawn(move || {
            mask_if_unbound(
                &old_registry,
                9,
                |b| b.irq,
                |_| {
                    entered_tx.send(()).unwrap();
                    release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
                    if backend_result.is_ok() {
                        old_masked.store(true, Ordering::SeqCst);
                    }
                    backend_result
                },
            )
        });
        entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let new_registry = registry.clone();
        let new_masked = masked.clone();
        let new = std::thread::spawn(move || {
            let excluded = new_registry.try_lock().is_none();
            attempt_tx.send(excluded).unwrap();
            let mut entries = new_registry.lock();
            entries[0] = binding(9, 2);
            new_masked.store(true, Ordering::SeqCst); // BIND masked
            new_masked.store(false, Ordering::SeqCst); // ACK arms B
            drop(entries);
            rebound_tx.send(()).unwrap();
        });
        let excluded = attempt_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        release_tx.send(()).unwrap();
        let outcome = old.join().unwrap();
        rebound_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        new.join().unwrap();
        assert!(excluded, "BIND entered between the old consult and effect");
        assert_eq!(outcome, backend_result.map(|()| true));
        assert_eq!(registry.lock()[0].unwrap().incarnation, 2);
        assert!(registry.try_lock().is_some());
        assert!(
            !masked.load(Ordering::SeqCst),
            "old mask disabled the new binding"
        );
    }

    #[test]
    fn rebind_and_ack_cannot_overtake_the_old_mask() {
        assert_rebind_waits_for_mask(Ok(()));
    }

    #[test]
    fn backend_failure_releases_the_hold_to_a_waiting_rebind() {
        assert_rebind_waits_for_mask(Err("refused"));
    }

    #[test]
    fn all_five_sites_use_the_irq_atomic_commit() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let dispatch = std::fs::read_to_string(root.join("kernel/src/syscall/mod.rs")).unwrap();
        assert_eq!(
            dispatch
                .matches("abi::mask_unbound_irq_line(dead_irq);")
                .count(),
            4
        );
        assert!(!dispatch.contains("ioapic::mask(dead_irq)"));
        let abi = std::fs::read_to_string(root.join("kernel/src/syscall/abi.rs")).unwrap();
        assert!(abi.contains("mask_unbound_irq_line(entry.irq);"));
        assert!(!abi.contains("ioapic::mask(entry.irq)"));
        let commit = abi
            .split("pub(crate) fn mask_unbound_irq_line(")
            .nth(1)
            .unwrap()
            .split("pub fn irq_line_still_bound")
            .next()
            .unwrap();
        assert!(commit.contains("without_interrupts(commit)"));
        assert!(commit.contains("irq_mask::mask_if_unbound"));
        assert!(commit.contains("irq >= crate::arch::x86_64::ioapic::MAX_IRQ_LINE"));
        assert!(!commit.contains("CAP_SPACE.lock()"));
        assert!(!commit.contains("CDT.lock()"));
    }
}
