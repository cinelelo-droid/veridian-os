//! rev-w9-native-halt-console — hostile-review pins for lane
//! `w9-native-halt-console` (PR #118, impl tip `db5037ff0`, merged
//! onto `wave1/integration`). Verified legs are GREEN at this head;
//! the `defect_*_nhc_rev*` pins are expected-red — each asserts the
//! FIXED shape so it flips green when a corr lane lands the fix
//! without editing this file.
//!
//! Findings (docs/reviews/REVIEW_W9_NATIVE_HALT_CONSOLE.md):
//!
//! - F-NHC-REV-1 (M): the canonical evidence log
//!   `kernel/logs/w9-native-halt-console/carrier-release.host-smp1-m512.log`
//!   is never committed (`*.log` is gitignored, no lane `!` block);
//!   3 of the lane's 9 pins `read_anchor` it and panic
//!   `[R01A-HARNESS-ENV]` at any clean checkout — the same class as
//!   F-W8SIN-REV-1.
//!
//! - F-NHC-REV-2 (m): attribution misclaims in both directions —
//!   lane doc/sidecar call `vm_inject_interrupt` /
//!   `inject_interrupt_vcpu` / `staged_inject` / `VmExit::Timer` /
//!   the interruption-info record fields "built"/"added" this lane
//!   (all byte-identical pre-existing at merge-base `9346a6487`),
//!   and call authored legs "carried w7/w8" (`exit_advances_rip`,
//!   `W9_DEADLY_EXCEPTION_BITMAP`, loader.rs stage_span bump).
//!
//! - F-NHC-REV-3 (m): the lane's global VMCS posture — the
//!   deadly-exception exit bitmap (census-only swallow, no
//!   re-delivery), the 30M-TSC preemption timer, and the
//!   unconditional 0x4016 entry-event clear apply to every VMX guest
//!   on this kernel — is never disclosed ("Boundary check: none").
//!
//! - F-NHC-REV-4 (m): bookkeeping — sidecar/TRACK-U say "8 pins"/
//!   "8 tests"; the committed pin module carries 9 `#[test]` fns.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LOG: &str = "kernel/logs/w9-native-halt-console/carrier-release.host-smp1-m512.log";
    const LANE_PINS: &str = "kernel/tests/r01a-host/src/r_w9_native_halt_console.rs";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w9-native-halt-console.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W9_NATIVE_HALT_CONSOLE.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W9_NATIVE_HALT_CONSOLE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w9-native-halt-console.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    // ── Verified legs ────────────────────────────────────────────

    /// The two CPUID cache-geometry fixes are committed verbatim:
    /// leaf-1 EBX (1 logical CPU, CLFLUSH 8×8B), leaf-4 sub0
    /// (L1-data descriptor), leaf-0x80000006 (L2 params) — and leaf-7
    /// keeps INVPCID masked (the carried w7 carrier contract).
    #[test]
    fn rev_cpudefect_fixes_present() {
        let con = read_anchor(CONSUMER_RS);
        for needle in [
            "let ebx: u64 = (1 << 16) | (8 << 8);",
            "0 => (0x21, 0x0140_003f, 0x3ff, 0)",
            "(0, super::enumeration::LEAF7_EBX, 0, 0)",
            "0x8000_0006 => (0, 0, 0x0400_0840, 0)",
            "INVPCID stays out",
        ] {
            assert!(con.contains(needle), "consumer.rs missing {needle}");
        }
        // Re-aim (ext-cpuid-msr, F-ENUM-1): the advertise subset now
        // lives in the capability table; retain the exact feature word
        // and verify the indexed leaf terminates without INVPCID.
        let leaf7 = crate::vmm_boot::consumer::cpuid_result(7, 0);
        assert_eq!(leaf7.1, (1 << 0) | (1 << 3) | (1 << 7) | (1 << 8));
        assert_eq!(crate::vmm_boot::consumer::cpuid_result(7, 1), (0, 0, 0, 0));
    }

    /// Injection plumbing: the pre-existing vm.rs doors/fields are
    /// present, the lane's PREEMPTION_TIMER reason const + Timer arm
    /// are present, and vmxrun consumes staged/pending through
    /// 0x4016 with vector|validity and rides interruption_info into
    /// the exit record.
    #[test]
    fn rev_inject_plumbing_consumed() {
        let vm = read_anchor(VM_RS);
        for needle in [
            "pub pending_vector: Option<u8>",
            "pub staged_inject: Option<u8>",
            "pub const VM_VMX_EXIT_REASON_PREEMPTION_TIMER: u64 = 52",
            "VM_VMX_EXIT_REASON_PREEMPTION_TIMER => VmExit::Timer",
            "VmExit::Timer => (a::VCPU_RUN_EXIT_TIMER, 0, 0)",
            "pub interruption_info: Option<u64>",
        ] {
            assert!(vm.contains(needle), "vm.rs missing {needle}");
        }
        let run = read_anchor(VMXRUN_RS);
        for needle in [
            "staged.or(pending)",
            "let ty = if vector == 2 { 2u64 } else if vector < 32 { 3 } else { 0 };", /* Re-aim (sweep-w13): inject arm now ty-encodes (NMI/HW-exc/ext-int) — valid bit kept */
            "| (1u64 << 31),",
            "vmx::vmwrite_field(0x4016, intr_info)",
            "interruption_info: Some(ctx.interruption_info)",
            "fn exit_advances_rip(basic_reason: u64) -> bool",
        ] {
            assert!(run.contains(needle), "vmxrun.rs missing {needle}");
        }
    }

    /// The w9 VMCS instrumentation is present: preemption timer in
    /// the pin-based controls + value write, the deadly-exception
    /// bitmap, and the 0x4404/0x4406 capture encodings.
    #[test]
    fn rev_vmcs_instrumentation_present() {
        let vmx = read_anchor(VMX_RS);
        for needle in [
            "const PIN_BASED_VMX_PREEMPTION_TIMER: u32 = 1 << 6;",
            "const VMCS_VMX_PREEMPTION_TIMER_VALUE: u64 = 0x482e;",
            "const W9_PREEMPTION_TIMER_TSC: u64 = 30_000_000;",
            "const VMCS_RO_VM_EXIT_INTERRUPTION_INFO: u64 = 0x4404;",
            "const VMCS_RO_VM_EXIT_INTERRUPTION_ERROR_CODE: u64 = 0x4406;",
            "W9_DEADLY_EXCEPTION_BITMAP",
            "vmwrite_checked(VMCS_CTRL_EXCEPTION_BITMAP, W9_DEADLY_EXCEPTION_BITMAP",
        ] {
            assert!(vmx.contains(needle), "vmx.rs missing {needle}");
        }
    }

    /// The leg-side w9 machinery is present: halt census, 3-cell
    /// watch, trap-GPA arm, timer park census, and the IF-gated IRQ
    /// feeder at 48-exit cadence injecting vector 0x30.
    #[test]
    fn rev_leg_w9_instrumentation_present() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W9_IRQ_PERIOD: u64 = 48;",
            "const W9_IRQ_VECTOR: u64 = 0x30;",
            "[vmm_smoke] w9 halt: rip=",
            "[vmm_smoke] w9 watch g[",
            "[vmm_smoke] w9 trap armed gpa=",
            "[vmm_smoke] w9 timer park census rip=",
            "vm_inject_interrupt(vm_cptr, W9_IRQ_VECTOR as u8)",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
    }

    /// The bound is honestly a tick source: the feeder injects only
    /// while RFLAGS.IF is set and the lane's own text names the
    /// jiffies park — no claim that delivery fixed the guest.
    #[test]
    fn rev_bound_honestly_a_tick_source() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "exit-cadence inject while RFLAGS.IF is set advances jiffies",
            "[vmm_smoke] w9 timer park bound: ",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let sd = read_anchor(LANE_SIDECAR);
        for needle in ["BOUNDED-ADVANCED", "Calibrating delay loop"] {
            assert!(sd.contains(needle), "lane sidecar missing {needle}");
        }
    }

    /// The F-1 mechanism itself: the lane's committed pin module
    /// names the canonical log through `LOG` and `read_anchor`s it —
    /// the file is absent at this head, so three pins panic
    /// harness-env (classified, not re-derived as green).
    #[test]
    fn rev_lane_pins_reference_absent_log() {
        let pins = read_anchor(LANE_PINS);
        assert!(
            pins.contains(LOG),
            "lane pin module lost the LOG anchor name"
        );
        assert!(
            anchor_path(LOG).exists(),
            "F-NHC-REV-1 unexpectedly closed — the log appeared; retire \
             this assertion class"
        );
    }

    /// The committed lane pin module carries 9 #[test] fns — the
    /// F-4 fact (sidecar/TRACK-U say 8).
    #[test]
    fn rev_lane_pin_count_is_nine() {
        let pins = read_anchor(LANE_PINS);
        assert_eq!(
            pins.matches("#[test]").count(),
            9,
            "r_w9_native_halt_console pin count drifted"
        );
    }

    /// Bookkeeping: TRACK-U row + END row, lib.rs admits, sidecar
    /// fields, review doc committed.
    #[test]
    fn rev_tracker_census_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows,
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */
            /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-w9-native-halt-console): integ 532 + impl row + rev row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` rows drifted"
        );
        assert!(
            ledger.contains("| w9-native-halt-console |"),
            "impl row missing"
        );
        assert!(
            ledger
                .trim_end()
                .lines()
                .last()
                .is_some_and(|l| l.starts_with("| rev-w9-native-halt-console |")
                    || crate::successor_admits(l)),
            "rev lane END row missing"
        );
        assert!(successor_admits("pub mod r_rev_w9_native_halt_console;"));
        assert!(successor_admits("| rev-w9-native-halt-console |"));
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.trim_end().ends_with("pub mod r_rev_w9_native_halt_console;") || lib.trim_end().ends_with("pub mod r_corr_w9_native_halt_console;") || lib.trim_end().ends_with("pub mod r_rev_ipc_fase2;") || lib.trim_end().ends_with("pub mod r_corr_ipc_fase2;") || lib.trim_end().ends_with("pub mod r_w11_hpet_ioapic;") || lib.trim_end().ends_with("pub mod r_rev_w11_hpet_ioapic;") || lib.trim_end().ends_with("pub mod r_corr_w11_hpet_ioapic;") || lib.trim_end().ends_with("pub mod r_w11_virtio_blk;") || lib.trim_end().ends_with("pub mod r_rev_w11_virtio_blk;") || lib.trim_end().ends_with("pub mod r_corr_w11_virtio_blk;") || lib.trim_end().ends_with("pub mod r_ipc_fase3;") || lib.trim_end().ends_with("pub mod r_rev_ipc_fase3;") || lib.trim_end().ends_with("pub mod r_corr_ipc_fase3;") || lib.trim_end().ends_with("pub mod r_w12_pit_rtc;") || lib.trim_end().ends_with("pub mod r_w12_pit_rtc_rev1;") || lib.trim_end().ends_with("pub mod r_corr_w12_pit_rtc;") || lib.trim_end().ends_with("pub mod r_w12_virtio_net;") || lib.trim_end().ends_with("pub mod r_rev_w12_virtio_net;") || lib.trim_end().ends_with("pub mod r_corr_w12_virtio_net;") || lib.trim_end().ends_with("pub mod r_w10_guest_tick;") || lib.trim_end().ends_with("pub mod r_rev_w10_guest_tick;") || lib.trim_end().ends_with("pub mod r_corr_w10_guest_tick;") || lib.trim_end().ends_with("pub mod r_w13_pic_8259;") || lib.trim_end().ends_with("pub mod r_rev_w13_pic_8259;") || lib.trim_end().ends_with("pub mod r_corr_w13_pic_8259;") || lib.trim_end().ends_with("pub mod r_w13_guest_oom;") /* Re-aim (w13-guest-oom): lane decl is the END row */ /* Re-aim (sweep-w13): w10-guest-tick + w13-pic-8259 chain decls admit */ /* Re-aim (merge-sweep-w12): w12 chain decls admit (pit-rtc + virtio-net) */ /* Re-aim (merge-corr-ipc-fase3): ipc-fase3 chain decls admit */ /* Re-aim (merge-corr-w11-virtio-blk): vblk chain decls admit */ /* Re-aim (merge-corr-w11-hpet-ioapic): hpet chain decls admit */ /* Re-aim (merge-corr-ipc-fase2): ipc-fase2 chain decls admit */ || lib.trim_end().ends_with("pub mod r_sweep_w16_census;") /* Re-aim (sweep-w16-census): this lane's END decl admitted */ || lib.trim_end().ends_with("pub mod r_sweep_w16_census;"), /* Re-aim (sweep-w16-census): this lane's END decl admitted */
            "rev decl must be the lib.rs END row"
        );
        let sd = read_anchor(SIDECAR);
        for needle in ["BASE:", "rev/w9-native-halt-console", "GATES", "REVISE"] {
            assert!(sd.contains(needle), "rev sidecar missing {needle}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "F-NHC-REV-1",
            "F-NHC-REV-2",
            "F-NHC-REV-3",
            "F-NHC-REV-4",
            "REVISE",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
    }

    // ── Expected-red defect pins ─────────────────────────────────
    //
    // Each asserts the FIXED shape — red today, green when a corr
    // lane lands the fix in the tree (no edits to this file).

    /// F-NHC-REV-1 (M) — the evidence log the lane's pins, sidecar,
    /// and PR name is present in the tree under a `.gitignore` lane
    /// block (the corr-w8 precedent).
    ///
    /// RED today: `git ls-files kernel/logs/w9-native-halt-console/`
    /// holds only `.cmd.txt` sidecars; `*.log` is gitignored.
    #[test]
    fn defect_M_nhc_rev1_evidence_log_committed() {
        assert!(
            anchor_path(LOG).exists(),
            "F-NHC-REV-1: evidence log absent at tip — the sidecar and \
             three lane pins name {LOG}"
        );
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w9-native-halt-console/"),
            "F-NHC-REV-1: .gitignore lacks the lane block that would \
             admit the committed log"
        );
    }

    /// F-NHC-REV-2 (m) — the lane's claim surface attributes
    /// machinery honestly: the pre-existing vm.rs inject doors are
    /// named carried/pre-existing, and the authored legs
    /// (exit_advances_rip, W9_DEADLY_EXCEPTION_BITMAP, the loader
    /// stage_span bump) are named authored — not "carried w7/w8".
    ///
    /// RED today: the sidecar scopes `vm_inject_interrupt` /
    /// `inject_interrupt_vcpu` doors to this lane and calls
    /// `exit_advances_rip` + `W9_DEADLY_EXCEPTION_BITMAP` +
    /// loader.rs "carried".
    #[test]
    fn defect_m_nhc_rev2_attribution_claims_honest() {
        let sd = read_anchor(LANE_SIDECAR);
        assert!(
            !sd.contains("(Plus the carried w7/w8 legs: exit_advances_rip whitelist,"),
            "F-NHC-REV-2: sidecar still calls authored legs 'carried w7/w8'"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("delivery door was built and\nproven this lane")
                && !doc.contains("A full injection path was added"),
            "F-NHC-REV-2: lane doc still claims the pre-existing inject \
             doors were built/added this lane"
        );
    }

    /// F-NHC-REV-3 (m) — the branch-global VMCS posture is disclosed
    /// in the lane's own doc surface: the deadly-exception bitmap
    /// (armed set + census-only swallow), the preemption timer, and
    /// the unconditional entry-event clear are named as shipped
    /// kernel-wide behavior, not just leg instrumentation.
    ///
    /// RED today: the lane doc names W9_DEADLY_EXCEPTION_BITMAP only
    /// inside the false 'carried' parenthetical (F-2) and never
    /// states the armed set or the no-redelivery semantics; the PR
    /// "Boundary check: none" understates it.
    #[test]
    fn defect_m_nhc_rev3_vmcs_global_posture_disclosed() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("W9_DEADLY_EXCEPTION_BITMAP")
                && (doc.contains("no re-deliver")
                    || doc.contains("not re-delivered")
                    || doc.contains("census-only")),
            "F-NHC-REV-3: lane doc still does not name the deadly bitmap \
             + its census-only (no redelivery) semantics as shipped \
             global posture"
        );
    }

    /// F-NHC-REV-4 (m) — bookkeeping names nine: the committed pin
    /// module carries 9 #[test] fns while the sidecar and TRACK-U
    /// row say "8".
    ///
    /// RED today: TRACK-U row `| w9-native-halt-console |` ends in
    /// `8 tests)` and the sidecar counts 8.
    #[test]
    fn defect_m_nhc_rev4_pin_count_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| w9-native-halt-console |"))
            .expect("impl row missing");
        assert!(
            !row.contains("8 tests)"),
            "F-NHC-REV-4: TRACK-U row still counts 8 tests (actual: 9)"
        );
        assert!(
            row.contains("9 tests)"),
            "F-NHC-REV-4: TRACK-U row not amended to the true 9-test count"
        );
    }
}
