//! Scoped host regressions mount production code without the monolithic audit
//! harness or freestanding Cargo build-std configuration.
#![allow(dead_code)]

#[cfg(test)]
mod boot02_files;
#[cfg(test)]
mod sec01_boot_info;

#[cfg(test)]
#[path = "../../../../bootloader/src/deposit.rs"]
mod deposit;

#[cfg(test)]
mod tests {
    use super::deposit::{ClaimOutcome, claim_candidate};
    use std::cell::RefCell;
    use std::collections::BTreeSet;

    #[test]
    fn complete_candidate_keeps_every_claimed_page() {
        let pages = RefCell::new(BTreeSet::new());
        assert_eq!(
            claim_candidate(
                0x200000,
                4,
                |p| pages.borrow_mut().insert(p),
                |_| -> Result<(), ()> { panic!("successful candidate released") }
            ),
            Ok(ClaimOutcome::Claimed)
        );
        assert_eq!(
            *pages.borrow(),
            BTreeSet::from([0x200000, 0x201000, 0x202000, 0x203000])
        );
    }

    #[test]
    fn refusal_at_every_position_rolls_back_only_our_prefix() {
        for refused in 0..4 {
            let foreign = 0x200000 + refused * 4096;
            let owned = RefCell::new(BTreeSet::from([foreign]));
            let allocated = RefCell::new(Vec::new());
            let released = RefCell::new(Vec::new());
            assert_eq!(
                claim_candidate(
                    0x200000,
                    4,
                    |p| {
                        allocated.borrow_mut().push(p);
                        owned.borrow_mut().insert(p)
                    },
                    |p| {
                        assert_ne!(p, foreign);
                        assert!(owned.borrow_mut().remove(&p));
                        released.borrow_mut().push(p);
                        Ok::<_, ()>(())
                    }
                ),
                Ok(ClaimOutcome::Rejected { at: foreign })
            );
            assert_eq!(*owned.borrow(), BTreeSet::from([foreign]));
            let prefix: Vec<_> = (0..refused).map(|i| 0x200000 + i * 4096).collect();
            assert_eq!(&allocated.borrow()[..refused as usize], prefix.as_slice());
            assert_eq!(
                *released.borrow(),
                prefix.into_iter().rev().collect::<Vec<_>>()
            );
            assert_eq!(allocated.borrow().last(), Some(&foreign));
        }
    }

    #[test]
    fn freed_prefix_can_be_reclaimed_by_the_next_candidate() {
        let owned = RefCell::new(BTreeSet::from([0x202000]));
        assert_eq!(
            claim_candidate(
                0x200000,
                4,
                |p| owned.borrow_mut().insert(p),
                |p| {
                    assert!(owned.borrow_mut().remove(&p));
                    Ok::<_, ()>(())
                }
            ),
            Ok(ClaimOutcome::Rejected { at: 0x202000 })
        );
        assert_eq!(
            claim_candidate(
                0x200000,
                2,
                |p| owned.borrow_mut().insert(p),
                |_| -> Result<(), ()> { panic!("retry should succeed") }
            ),
            Ok(ClaimOutcome::Claimed)
        );
        assert_eq!(
            *owned.borrow(),
            BTreeSet::from([0x200000, 0x201000, 0x202000])
        );
    }

    #[test]
    fn release_failure_propagates_before_retry_or_further_side_effects() {
        let attempted = RefCell::new(Vec::new());
        let released = RefCell::new(Vec::new());
        assert_eq!(
            claim_candidate(
                0x200000,
                4,
                |p| {
                    attempted.borrow_mut().push(p);
                    p != 0x202000
                },
                |p| {
                    released.borrow_mut().push(p);
                    Err("firmware refused release")
                }
            ),
            Err("firmware refused release")
        );
        assert_eq!(*attempted.borrow(), [0x200000, 0x201000, 0x202000]);
        assert_eq!(*released.borrow(), [0x201000]);
    }

    #[test]
    fn malformed_ranges_never_reach_firmware() {
        use std::sync::atomic::{AtomicBool, Ordering};
        for (base, pages) in [
            (0, 1),
            (0x200001, 1),
            (0x200000, 0),
            (u64::MAX & !4095, 2),
            (4096, usize::MAX),
        ] {
            let touched = AtomicBool::new(false);
            assert!(
                std::panic::catch_unwind(|| {
                    let _ = claim_candidate(
                        base,
                        pages,
                        |_| {
                            touched.store(true, Ordering::SeqCst);
                            false
                        },
                        |_| {
                            touched.store(true, Ordering::SeqCst);
                            Ok::<_, ()>(())
                        },
                    );
                })
                .is_err()
            );
            assert!(!touched.load(Ordering::SeqCst));
        }
    }

    #[test]
    fn production_loader_uses_rollback_and_retains_all_volume_search() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let source = std::fs::read_to_string(root.join("bootloader/src/main.rs")).unwrap();
        assert!(source.contains("deposit::claim_candidate("));
        assert!(source.contains("boot::free_pages("));
        assert!(source.contains("Kernel deposit rollback failed"));
        let load = source
            .split("fn load_file(")
            .nth(1)
            .unwrap()
            .split("fn get_framebuffer_info")
            .next()
            .unwrap();
        assert!(load.contains("for handle in handles.iter()"));
        assert!(load.contains("Status::NOT_FOUND => continue"));
        assert!(!load.contains(".first()"));
        assert!(!load.contains("data.truncate"));
    }

    #[test]
    fn send_pending_trace_is_once_after_commit_before_wake() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let source = std::fs::read_to_string(root.join("kernel/src/syscall/mod.rs")).unwrap();
        let send = source
            .split("        SYS_SEND => {")
            .nth(1)
            .unwrap()
            .split("        SYS_RECV => {")
            .next()
            .unwrap();
        let events: Vec<_> = send
            .split("r01b3_trace::event(")
            .skip(1)
            .map(|tail| tail.split('"').nth(1).unwrap())
            .collect();
        let commit = events.iter().position(|p| *p == "TRANSFER_COMMIT").unwrap();
        assert_eq!(
            &events[commit..],
            [
                "TRANSFER_COMMIT",
                "PENDING_AFTER_SET",
                "RECEIVER_BEFORE_WAKE",
                "RECEIVER_AFTER_WAKE"
            ]
        );
        assert_eq!(
            events.iter().filter(|p| **p == "PENDING_AFTER_SET").count(),
            1
        );
        let pending = send.find("\"PENDING_AFTER_SET\"").unwrap();
        let wake = send
            .find("scheduler::unblock_thread_if_generation(receiver.idx, receiver.generation)")
            .unwrap();
        assert!(pending < wake && wake < send.find("\"RECEIVER_AFTER_WAKE\"").unwrap());
    }
}
