//! Pins for lane `w16-nohz-broadcast` -- the committed wake that
//! died in VM-entry. The guest parked in `pv_native_safe_halt`
//! mid-initcall (`sti; hlt`): the ioapic-redirected PIT IRQ0 came
//! due (`w15 wake vec=0x20 src=4`), the commit landed through
//! `vm_inject_interrupt`, and VM-entry refused the vectoring
//! event -- `reason=0x80000021`, `intst=0x1` blocked-by-STI --
//! while `staged_inject.take()` had already consumed it. The
//! pre-fix bound tail is preserved verbatim at
//! `kernel/logs/w16-nohz-broadcast/carrier-bound-quiet-halt.log`:
//!
//! ```text
//! [vmm_smoke] w15 wake vec=0x20 src=4 entry=1 polls=1
//! [HYP] VM-exit reason=0x80000021 qual=0x0 rip=0xffffffff822b56cf -> stop
//! [HYP] entry-fail image: efer=0xd01 entry=0x13fb intst=0x1 act=0x0
//! [vmm_smoke] w15 park bound: 2048 polls without a deliverable vector if=1
//! ```
//!
//! The mechanism now deferred not dropped: `vcpu_run` pre-checks
//! deliverability per SDM Vol.3C 26.6.1 before writing
//! `VM_ENTRY_INTR_INFO` -- an undeliverable inject is re-latched
//! on `staged_inject` and CPU_BASED bit 2 (interrupt-window
//! exiting, `CPU_BASED_INTERRUPT_WINDOW_EXITING`) is armed for
//! that entry, so the vCPU exits at its first interruptible
//! boundary and the next entry carries the vector through the
//! same single inject path. The leg counts the reason-7 exit as
//! `w16_window_exits` with a bounded verbatim marker.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const LINUX_LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const BOUND_LOG: &str = "kernel/logs/w16-nohz-broadcast/carrier-bound-quiet-halt.log";
    const NEW_LOG: &str = "kernel/logs/w16-nohz-broadcast/carrier-release.host-smp1-m768.log";
    const LANE_ADR: &str = "docs/adr/W16_NOHZ_BROADCAST.md";
    const LANE_DOC: &str = "docs/tracku/W16_NOHZ_BROADCAST.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w16-nohz-broadcast.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// The preserved bound tail carries the eat-a-wake verbatim:
    /// the ioapic wake commit, the entry-fail with `intst=0x1`
    /// (blocked-by-STI verbatim), the flap marker, and the honest
    /// park bound -- in order.
    #[test]
    fn bound_tail_names_the_eaten_wake() {
        let log = read_anchor(BOUND_LOG);
        for needle in [
            "[vmm_smoke] w9 halt: rip=0xffffffff822b56cf",
            "rflags=0x206 if=1",
            "[vmm_smoke] w10 lapic lvtt=0x400ec",
            "[vmm_smoke] w15 wake vec=0x20 src=4 entry=1 polls=1",
            "[HYP] VM-exit reason=0x80000021",
            "intst=0x1 act=0x0",
            "[vmm_smoke] w4 exit 15 p0=0x80000021",
            "[vmm_smoke] w15 park bound: 2048 polls without a deliverable vector if=1",
            "[vmm_smoke] w15 done: halt_entries=2 wake_deliveries=1 resumed_exits=1 park_polls=2049",
            "[vmm_smoke] w4 run done: exits=34060",
        ] {
            assert!(log.contains(needle), "bound log missing {needle}");
        }
        // Order: halt dump -> wake commit -> entry-fail -> flap
        // marker -> park bound -> census tail.
        let mut pos = 0usize;
        for needle in [
            "w15 wake vec=0x20 src=4",
            "reason=0x80000021",
            "intst=0x1 act=0x0",
            "w15 park bound:",
            "w15 done: halt_entries=",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
    }

    /// The defer+arm mechanism is verbatim in the kernel source:
    /// the CPU_BASED bit-2 constant, the capability read off the
    /// allowed-1 mask, the deliverability pre-check (intst bits,
    /// NMI-only bit-3, IF for ext-int), the deferred re-latch,
    /// and the per-entry arm of 0x4002.
    #[test]
    fn defer_and_arm_mechanism_verbatim() {
        let vmx = read_anchor(VMX_RS);
        for needle in [
            "CPU_BASED_INTERRUPT_WINDOW_EXITING: u32 = 1 << 2",
            "pub int_window: bool",
            "int_window: (proc_allowed_one & CPU_BASED_INTERRUPT_WINDOW_EXITING) != 0",
        ] {
            assert!(vmx.contains(needle), "vmx.rs lost {needle}");
        }
        let run = read_anchor(VMXRUN_RS);
        for needle in [
            "let mut deferred_vector = None;",
            "vmx::vmread_field(0x4824)",
            "intst & 0b0111 == 0",
            "ty != 2 || intst & 0b1000 == 0",
            "ty != 0 || regs.rflags & 0x200 != 0",
            "deferred_vector = Some(vector);",
            "(*vcpu).staged_inject = deferred_vector;",
            "(*vcpu).reported_exception = exc;",
            "W16_DEFER_SEEN",
            "[HYP] w16 inject defer vec=",
            "vmx::vmread_field(0x4002)",
            "proc | 0b100",
            "proc & !0b100u64",
            "vmx::vmwrite_field(0x4002, want)",
        ] {
            assert!(run.contains(needle), "vmxrun.rs lost {needle}");
        }
        // The arm reads/writes CPU_BASED AFTER the pre-check and
        // BEFORE the intr-info write -- order pins the semantics:
        // deliverable entries carry bit-2 clear, deferred ones set.
        let mut pos = run
            .find("let mut deferred_vector = None;")
            .expect("defer latch present");
        for needle in [
            "deferred_vector = Some(vector);",
            "(*vcpu).staged_inject = deferred_vector;",
            "if caps.int_window {",
            "vmx::vmwrite_field(0x4002, want)",
            "vmx::vmwrite_field(0x4016, intr_info)",
        ] {
            let idx = run[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("out-of-order {needle}"));
            pos += idx + needle.len();
        }
    }

    /// The deliverability check's shape: VM-entry interrupt-info
    /// only written on the deliverable path -- a deferred vector
    /// carries `intr_info = 0` (no event) into the same write.
    #[test]
    fn deferred_entry_carries_no_event() {
        let run = read_anchor(VMXRUN_RS);
        let defer = run
            .find("deferred_vector = Some(vector);")
            .expect("defer arm");
        let window = &run[defer..defer + 200];
        assert!(
            window.contains("(0, 0)"),
            "deferred arm must carry intr_info=0"
        );
        // The window arm lives inside `if caps.int_window` -- a
        // platform folding the bit off keeps the latch anyway.
        let caps_arm = run.find("if caps.int_window {").expect("window arm gate");
        let body = &run[caps_arm..caps_arm + 400];
        assert!(body.contains("vmx::vmwrite_field(0x4002, want)"));
    }

    /// The leg counts the reason-7 window exit honestly -- a
    /// counted exit (it retires the boundary instruction the
    /// shadow covered), a bounded verbatim marker, and the
    /// `w16 done:` census line after the w15 init-runs tail.
    #[test]
    fn leg_counts_window_exits() {
        let leg = read_anchor(LINUX_LEG);
        for needle in [
            "let mut w16_window_exits = 0u64;",
            "let mut w16_window_log = 0u64;",
            "exit == VCPU_RUN_EXIT_UNKNOWN && p0 == 0x7",
            "w16_window_exits += 1;",
            "w16_window_log < 16",
            "[vmm_smoke] w16 irq-window exit @exits=",
            "[vmm_smoke] w16 done: window_exits=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The flap guard still precedes the window check --
        // entry-fail flaps stay uncounted ahead of the counted
        // window exits.
        let flap = leg.find("p0 == 0x8000_0021").expect("flap guard present");
        let window = leg.find("p0 == 0x7").expect("window exit check present");
        assert!(flap < window, "flap guard must precede window check");
    }

    /// The post-fix canonical log records the mechanism firing:
    /// at least one deferred inject, at least one reason-7
    /// window exit, and the census tail -- the parked bound is
    /// named verbatim if the run still closes there.
    #[test]
    fn new_tail_records_the_window() {
        let log = read_anchor(NEW_LOG);
        assert!(
            log.contains("[vmm_smoke] w16 done: window_exits="),
            "w16 census missing"
        );
        assert!(
            log.contains("[HYP] w16 inject defer vec="),
            "no deferred inject marker"
        );
        assert!(
            log.contains("[vmm_smoke] w16 irq-window exit @exits="),
            "no reason-7 window exit recorded"
        );
        // The deferred wake lands through the window it armed:
        // a `w16 irq-window` line exists after the wake commit
        // (earlier probe defers ride the same mechanism, so the
        // check is positional, not first-hit).
        let wake = log.find("[vmm_smoke] w15 wake vec=").expect("wake commit");
        let window = log[wake..]
            .find("[vmm_smoke] w16 irq-window exit @exits=")
            .expect("window exit after the wake");
        assert!(window > 0, "window exit must follow the wake");
        // The run closes by a named path either way.
        assert!(
            log.contains("[vmm_smoke] w4 run done: exits="),
            "run did not close"
        );
    }

    /// Docs carry the mechanism verbatim: the bound shape, the
    /// interruptibility semantics, the deferred latch, the window
    /// arm, and the parked bounds.
    #[test]
    fn docs_hold_mechanism() {
        let adr = read_anchor(LANE_ADR);
        for needle in [
            "pv_native_safe_halt",
            "0x80000021",
            "intst=0x1",
            "interrupt-window exiting",
            "staged_inject",
            "CPU_BASED",
            "w15 wake vec=0x20 src=4",
        ] {
            assert!(adr.contains(needle), "ADR missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "pv_native_safe_halt",
            "blocked-by-STI",
            "w16_window_exits",
            "CPU_BASED_INTERRUPT_WINDOW_EXITING",
            "0x4002",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: the END-row, the MODS/ROWS sorted admits,
    /// the END decl, the sidecar, and the gitignore negation for
    /// the new canonical log.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w16-nohz-broadcast |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w16_nohz_broadcast\"",
            "\"| w16-nohz-broadcast |\"",
            "pub mod r_w16_nohz_broadcast;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w16-nohz-broadcast", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w16-nohz-broadcast/**/*.log"),
            "gitignore negation missing"
        );
        // The union admits the successor lane: decl form, not the
        // bare name.
        assert!(successor_admits("pub mod r_w16_nohz_broadcast;"));
        assert!(successor_admits("| w16-nohz-broadcast |"));
    }
}
