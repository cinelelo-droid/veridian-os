//! U50 integration witnesses; actual controller/IRQ tests are check-u50-host.py.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    #[test]
    fn pending_oneshot_keeps_its_shadow_and_expiry_before_any_hardware_write() {
        let source = read_anchor("kernel/src/arch/x86_64/mod.rs");
        let body = source
            .split("fn set_oneshot(micros: u64)")
            .nth(1)
            .unwrap()
            .split("static LAST_ONESHOT_US")
            .next()
            .unwrap();
        let guard = body.find("interrupts::without_interrupts").unwrap();
        let preserve = body.find("smp::lapic_preserve_oneshot(micros)").unwrap();
        let skip = body.find("return;").unwrap();
        let arm = body.find("smp::lapic_set_oneshot(micros)").unwrap();
        let shadow = body.find("LAST_ONESHOT_US[cpu].store").unwrap();
        assert!(guard < preserve && preserve < skip && skip < arm && arm < shadow);
        assert!(body.contains("micros != 0"));
        assert!(
            body.split_whitespace()
                .collect::<String>()
                .contains("ONESHOT_PENDING.get(cpu)")
        );
    }

    #[test]
    fn comparison_uses_remaining_hardware_count_with_the_existing_calibration() {
        let source = read_anchor("kernel/src/arch/x86_64/smp.rs");
        let body = source
            .split("pub fn lapic_preserve_oneshot(")
            .nth(1)
            .unwrap()
            .split("/// Send Init")
            .next()
            .unwrap();
        assert!(body.contains("LAPIC_TICKS_10MS.load(Ordering::Acquire)"));
        assert!(body.contains("micros == 0 || ticks == 0"));
        assert!(body.contains("lapic_oneshot_count(micros, ticks).min(u32::MAX as u64)"));
        assert!(body.contains("lapic_read(0x390)"));
        assert!(body.contains("requested >= remaining"));
        assert!(!body.contains("lapic_write("));
    }

    #[test]
    fn irq_consumes_pending_arm_before_the_scheduler_and_preserves_accounting() {
        let source = read_anchor("kernel/src/arch/x86_64/timer.rs");
        let consume = source.find("consume_oneshot(cpu)").unwrap();
        let callback = source
            .find("crate::sched::scheduler::timer_tick(tick)")
            .unwrap();
        assert!(consume < callback);
        let arch = read_anchor("kernel/src/arch/x86_64/mod.rs");
        let body = arch
            .split("pub fn consume_oneshot(")
            .nth(1)
            .unwrap()
            .split("/// The one-shot interval")
            .next()
            .unwrap();
        assert!(body.contains("ONESHOT_PENDING.get(cpu)"));
        assert!(body.contains("slot.store(false, Ordering::Release)"));
        assert!(!body.contains("LAST_ONESHOT_US[cpu].store"));
    }

    #[test]
    fn native_observer_requires_exit_clock_progress_and_binary_ram_lifecycle() {
        let runner = read_anchor("tools/run-u50-tcg.py");
        for needle in [
            "wait pid=\\d+ exited code=7",
            "sleep 20ms",
            "end - start < 20_000",
            "run genfile tmp:u50 4097 Z",
            "GNU cksum",
            "run rm tmp:u50",
            "timeout 200ms hello",
            "exit_code",
            "paused_stack",
        ] {
            assert!(runner.contains(needle), "{needle}");
        }
    }

    #[test]
    fn single_end_record_scopes_the_native_clock_fix() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger.lines().filter(|l| l.starts_with("| U50 |")).count(),
            1
        );
        assert!(
            ledger
                .lines()
                .skip_while(|l| !l.starts_with("| U50 |"))
                .skip(1)
                .all(|l| l.trim().is_empty() || crate::successor_admits(l.trim()))
        );
        let sidecar = read_anchor("kernel/logs/solo-integration/u50.cmd.txt");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "COMMITS:",
            "SCOPE:",
        ] {
            assert!(sidecar.contains(field));
        }
        let doc = read_anchor("docs/tracku/U50_SCHEDULER_TIMER_PROGRESS.md");
        assert!(doc.contains("No wire or syscall change"));
        assert!(doc.contains("same or later"));
    }
}
