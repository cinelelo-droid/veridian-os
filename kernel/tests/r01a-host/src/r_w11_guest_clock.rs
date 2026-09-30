//! Pins for lane `impl/w11-guest-clock` — the guest-clock lane: give the
//! Linux guest a ticking clock from two minimal, proven-shape sources so
//! the w9 `Calibrating delay loop...` jiffies park can advance.
//!
//! Guest evidence this lane answers (canonical log
//! `kernel/logs/w9-native-halt-console/carrier-release.host-smp1-m512.log`):
//! `tsc: Fast TSC calibration failed` → `Unable to calibrate against PIT` →
//! `No reference (HPET/PMTIMER) available` → `Marking TSC unstable` →
//! `Calibrating delay loop...` parked at `rip=0xffffffff810023ef` (IF=1),
//! serviced only by VMX-preemption exits (reason 0x34). The guest's MSR
//! census shows zero x2APIC/TSC-deadline touches (no 0x80x/0x6E0, APIC_BASE
//! reads only) — the guest never reaches the LAPIC-timer path; it dies at
//! TSC calibration + the missing IRQ0 tick. So this lane supplies exactly:
//!
//! 1. CPUID TSC-frequency leaves (0x15/0x16) so `tsc_khz` computes with no
//!    reference hardware — pure table data, zero exit-path change.
//! 2. A PIT channel-0 periodic model (`Pit0`) + per-terminal-count IRQ0
//!    (vector 0x30) through the proven VM-entry inject door — the same
//!    door/latch/vector the w9 leg proved delivered (`__common_interrupt:
//!    0.48 No irq handler for vector` reached the guest five times).
//!
//! Deliberately NOT in this lane: LAPIC MMIO, TSC-deadline MSR,
//! HPET/PMTIMER, IOAPIC/ELCR, MSR-kind changes, CPUID leaf-1 TSC-bit
//! changes. Each is named in the lane doc as the explicit non-goal with
//! its reason.
//!
//! Verdict: **bounded-advanced** — host-pinned model shapes + wiring (this
//! box has no /dev/kvm and no QEMU, so the K-Intel serial leg is the
//! lane's venue on silicon, re-runnable not re-run — named, not faked).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::vmm_boot::consumer as con;

    const RUNNER: &str = "tools/run-w3-linux-guest-r2.sh";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LANE_DOC: &str = "docs/tracku/W11_GUEST_CLOCK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w11-guest-clock.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const CANON_LOG: &str =
        "kernel/logs/w9-native-halt-console/carrier-release.host-smp1-m512.log";

    /// The lane ran the W3 linux-guest carrier runner unchanged.
    #[test]
    fn runner_shape_and_env_probe() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "/dev/kvm",
            "nested-VMX-KVM-Intel",
            "linux-guest-carrier",
            "carrier_cpu=",
            "build_mode=",
            "bzImage",
            "_terminal_marker=observed",
        ] {
            assert!(runner.contains(needle), "runner missing {needle}");
        }
    }

    /// The bound this lane answers is real: the canonical log shows the
    /// full TSC-calibration failure chain into the delay-loop park.
    #[test]
    fn bound_evidence_in_canonical_log() {
        let log = read_anchor(CANON_LOG);
        let mut pos = 0usize;
        for needle in [
            "tsc: Fast TSC calibration failed",
            "tsc: Unable to calibrate against PIT",
            "tsc: No reference (HPET/PMTIMER) available",
            "tsc: Marking TSC unstable",
            "Calibrating delay loop...",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("canonical log missing {needle}"));
            pos += idx + needle.len();
        }
        // The guest never reaches LAPIC-timer programming: no x2APIC MSR
        // or TSC-deadline touches in the MSR census.
        for absent in ["w8 msr w0x80", "w8 msr r0x80", "w8 msr w0x6e0", "w8 msr r0x6e0"] {
            assert!(
                !log.contains(absent),
                "guest touches LAPIC-timer MSRs ({absent}) — scope premise wrong"
            );
        }
        // The 0x30 door is proven delivered — the vector this lane reuses.
        assert!(
            log.contains("__common_interrupt: 0.48 No irq handler for vector"),
            "0x30 delivery proof missing — IRQ0 vector premise unproven"
        );
    }

    /// CPUID 0x15/0x16, executed: denominator/numerator/crystal derive
    /// exactly 3.0 GHz; 0x16 advertises 3000 MHz; max-leaf and unknown
    /// leaves unchanged.
    #[test]
    fn cpuid_tsc_frequency_leaves_executed() {
        let _l = crate::HARNESS_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let (den, num, crystal, _) = con::cpuid_result(0x15, 0);
        assert_eq!(den, 1, "0x15 denominator drifted");
        assert_eq!(num, 120, "0x15 numerator drifted");
        assert_eq!(crystal, 25_000_000, "0x15 crystal drifted");
        // tsc = crystal × numerator / denominator = 3.0 GHz exactly.
        assert_eq!(
            (crystal as u128 * num as u128 / den as u128) as u64,
            3_000_000_000,
            "leaves must derive exactly 3.0 GHz"
        );
        let (base, max, bus, _) = con::cpuid_result(0x16, 0);
        assert_eq!(base, 3000, "0x16 base MHz drifted");
        assert_eq!(max, 3000, "0x16 max MHz drifted");
        assert_eq!(bus, 100, "0x16 bus MHz drifted");
        // Neighbors unchanged.
        let (a, _b, _c, _d) = con::cpuid_result(0, 0);
        assert_eq!(a, 0xD);
        assert_eq!(con::cpuid_result(0x4000_0000, 0), (0, 0, 0, 0));
    }

    /// CPUID source anchors (behavior above proves it; this pins the
    /// shape against silent refactors).
    #[test]
    fn cpuid_source_anchors() {
        let con = read_anchor(CONSUMER_RS);
        for needle in [
            "0x15 => (1, 120, 25_000_000, 0),",
            "0x16 => (3000, 3000, 100, 0),",
        ] {
            assert!(con.contains(needle), "consumer.rs missing {needle}");
        }
    }

    /// Pit0 periodic model, executed: zero latch = 0x10000; terminal
    /// count latches exactly once per period; small latches wrap (the
    /// F-W8SIN-REV-2 class stays fixed); unarmed model never fires;
    /// read-back walks lobyte/hibyte.
    #[test]
    fn pit0_periodic_model_executed() {
        let _l = crate::HARNESS_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // Unarmed: no expiry ever.
        let mut p = con::Pit0::new();
        for _ in 0..10 {
            p.tick();
            assert!(!p.take_expired(), "unarmed Pit0 fired");
        }
        // Zero latch = 0x10000 convention.
        let mut p = con::Pit0::new();
        p.write_mode();
        p.write_data(0x00);
        p.write_data(0x00);
        // Debit is 11_932/exit: 5 ticks = 59,660 < 65,536, no fire.
        for _ in 0..5 {
            p.tick();
        }
        assert!(!p.take_expired(), "full-latch Pit0 fired early");
        // 6th tick crosses 65,536 → fires exactly once.
        p.tick();
        assert!(p.take_expired(), "full-latch Pit0 missed terminal count");
        assert!(!p.take_expired(), "expiry latched more than once");
        // Small latch wraps (latch 1000 < 11,932 debit): fires every
        // tick, never underflows.
        let mut p = con::Pit0::new();
        p.write_mode();
        p.write_data(0xE8);
        p.write_data(0x03); // 1000
        for _ in 0..4 {
            p.tick();
            assert!(p.take_expired(), "small-latch Pit0 missed a period");
        }
        // Read-back flip-flop walks lobyte then hibyte.
        let mut p = con::Pit0::new();
        p.write_mode();
        p.write_data(0x34);
        p.write_data(0x12); // latch 0x1234
        assert_eq!(p.read(), 0x34, "lobyte read-back drifted");
        assert_eq!(p.read(), 0x12, "hibyte read-back drifted");
        // Mode-word channel select constant.
        assert_eq!(con::PIT_MODE_CH0_SEL, 0x00, "ch0 select bits drifted");
        assert_eq!(con::PIT0_DATA_PORT, 0x40, "ch0 data port drifted");
    }

    /// Pit0 source anchors.
    #[test]
    fn pit0_source_anchors() {
        let con = read_anchor(CONSUMER_RS);
        for needle in [
            "pub const PIT0_DATA_PORT: u16 = 0x40;",
            "pub const PIT_MODE_CH0_SEL: u64 = 0b00 << 6;",
            "pub struct Pit0 {",
            "pub fn take_expired(&mut self) -> bool",
        ] {
            assert!(con.contains(needle), "consumer.rs missing {needle}");
        }
    }

    /// Leg wiring: pit0 declared + ticked, terminal count raises 0x30
    /// IF-gated through the proven door, 0x43 routes by channel select
    /// (ch2 keeps Pit2 ownership), 0x40 serves the ch0 counter.
    #[test]
    fn leg_pit0_irq0_wiring_present() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut pit0 = con::Pit0::new();",
            "pit0.tick();",
            "pit0.take_expired()",
            "w11 irq0 tick n=",
            "PIT_MODE_CH0_SEL",
            "con::PIT0_DATA_PORT",
            "pit0.write_mode();",
            "pit0.write_data(p1);",
            "pit0.read()",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The IRQ0 vector is the proven 0x30 — no new vector invented.
        assert!(
            leg.contains("const W9_IRQ_VECTOR: u64 = 0x30;"),
            "IRQ0 must reuse the proven 0x30 door vector"
        );
        // ch2 ownership preserved: non-ch0 mode words still arm Pit2.
        assert!(
            leg.contains("pit2.write_mode();"),
            "Pit2 ch2 ownership lost on the shared mode port"
        );
    }

    /// No scope creep: this lane adds no LAPIC/TSC-deadline/HPET/IOAPIC
    /// surface and no MSR-kind or leaf-1 changes.
    #[test]
    fn no_scope_creep_surface() {
        let con = read_anchor(CONSUMER_RS);
        // NOTE: mixed-case prose ("reference-clock hardware") is allowed —
        // the gate is on model surface (consts/ports/MSRs), not comments.
        for absent in [
            "0x6E0",
            "0x80B",
            "0x832",
            "TSC_DEADLINE",
            "TscDeadline",
            "Hpet(",
            "Hpet {",
            "HPET_BASE",
            "HpetBase",
            "IOAPIC",
            "Ioapic(",
            "Ioapic {",
        ] {
            assert!(
                !con.contains(absent),
                "consumer.rs gained out-of-scope surface ({absent})"
            );
        }
        let leg = read_anchor(LEG_RS);
        // Re-aim (merge-w11-union): HPET/IOAPIC device models arrived via
        // the sibling feat/w11-hpet-ioapic lane (union half) — the no-creep
        // gate narrows to what THIS lane forbade itself: the TSC-deadline
        // MSR, ELCR ports, and MSR-kind changes (all still absent).
        for absent in ["0x6E0", "TSC_DEADLINE", "TscDeadline", "ELCR", "0x4D0"] {
            assert!(
                !leg.contains(absent),
                "linux_leg.rs gained out-of-scope surface ({absent})"
            );
        }
        // MSR disposition unchanged (EFER/FS/GS bind; KGS wedge intact).
        assert_eq!(con::msr_write_kind(0xC000_0080), con::MsrWrite::Efer);
        assert_eq!(con::msr_write_kind(0xC000_0102), con::MsrWrite::Unsupported);
    }

    /// Lane doc names the bound evidence, the two sources, the reuse
    /// argument, and every explicit non-goal with its reason.
    #[test]
    fn lane_doc_names_bound_and_non_goals() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "Marking TSC unstable",
            "Calibrating delay loop",
            "0x15",
            "0x16",
            "Pit0",
            "0x30",
            "__common_interrupt: 0.48",
            "LAPIC",
            "TSC-deadline",
            "HPET",
            "IOAPIC",
            "BOUNDED-ADVANCED",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own sidecar
    /// fields, TRACK-U census growth by exactly one.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| w11-guest-clock |") || successor_admits(last_row)
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_w11_guest_clock;" || successor_admits(last_mod)
        );
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "wave1/integration",
            "GATES",
            "BOUNDED-ADVANCED",
            "never_touched",
        ] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows, 549, /* Re-aim (merge-w11-all): union holds all w11 END rows (clock+hpet+blk+rev+corr) */ /* this lane's END row (544 wave1 + 1) */
            "TRACK-U row census drifted"
        );
    }
}
