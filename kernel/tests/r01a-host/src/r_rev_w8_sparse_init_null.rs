//! Review lane `rev-w8-sparse-init-null` — hostile independent
//! review pins for lane `w8-sparse-init-null` @`9346a6487` (PR #103,
//! KI-2 follow-up: `zero_runs` staged-end resume closing the
//! sparse_init NULL-deref + the `sreg_effective` EFER.LMA compose
//! closing the `0x80000021` entry-fail storm + the `Pit2` 8254-ch2
//! carrier model; review doc
//! `docs/reviews/REVIEW_W8_SPARSE_INIT_NULL.md`). Read-only on
//! production files and on the lane's own pins: every committed
//! claim was re-derived first-hand and the KVM leg was re-executed
//! on this machine's nested-VMX (bound verbatim: `native_halt`
//! rip 0xffffffff8107d59d — `f4 hlt` confirmed inside the committed
//! bzImage's halt thunk — exits=349, guest_bytes=0,
//! unsupported_msrs=0, zero 0x80000021, zero guest-window EPT
//! violations, no panic).
//!
//! Verdict REVISE — 0c/1M/3m/0n. Defect pins (`defect_*`) assert the
//! FIXED shape and are expected-red on this head:
//!
//! - F-W8SIN-REV-1 (M): the evidence log the commit message, the
//!   sidecar ("committed serial + runner sidecar"), and THREE of the
//!   lane's own pins name —
//!   `kernel/logs/w8-sparse-init-null/carrier-release.host-smp1-m512.log`
//!   — is NOT committed: `git ls-files` has no
//!   `kernel/logs/w8-sparse-init-null/` at tip. The lane's
//!   `leg_serial_chain_ordered`, `defect_classes_absent`, and
//!   `init_marker_honestly_absent` panic harness-env on the absent
//!   anchor — 3 of its 9 committed pins are un-runnable at tip. The
//!   bound itself is real (re-executed first-hand from this head);
//!   the defect is commit completeness + a false sidecar claim, the
//!   F-W7LGI-REV-1 class in miniature.
//!
//! - F-W8SIN-REV-2 (m): `Pit2::tick`'s else arm
//!   `self.reload - (PIT2_TICKS_PER_EXIT - self.count)` underflows
//!   u64 whenever `reload + count < PIT2_TICKS_PER_EXIT` — any
//!   guest-authored latch below ~11,932 (a legal 8254 input) wraps
//!   the count to a huge value in release (garbage `in 0x42` reads)
//!   or panics in debug. Fix = modulo/loop wrap at the reload
//!   period.
//!
//! - F-W8SIN-REV-3 (m): `sreg_effective`'s EFER arm is field-sticky
//!   (`(value & !EFER_LMA) | (field & EFER_LMA)`) rather than
//!   architecturally re-derived (`LMA = authored LME && landed
//!   CR0.PG`) — diverges on admitted door inputs: a fresh-configured
//!   long-mode image lands `LMA=0` (cannot enter vs the SVM twin's
//!   authored-EFER honoring), and a non-ia32e re-write after an
//!   ia32e run lands the reserved `LMA && !LME`. The sibling
//!   corr-w7-linux-guest-init lane fixed the same defect by
//!   re-deriving (strictly more correct on this axis) while
//!   swallowing the door write entirely (w8's forward is strictly
//!   more correct on that axis) — the merge collides at the same
//!   hunks; the union (forward + re-derive) is the fix.
//!
//! - F-W8SIN-REV-4 (m): bookkeeping — sidecar/TRACK-U say "8 pins"
//!   while the committed pin module carries 9 `#[test]` fns.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LOG: &str = "kernel/logs/w8-sparse-init-null/carrier-release.host-smp1-m512.log";
    const LANE_PINS: &str = "kernel/tests/r01a-host/src/r_w8_sparse_init_null.rs";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w8-sparse-init-null.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W8_SPARSE_INIT_NULL.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W8_SPARSE_INIT_NULL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w8-sparse-init-null.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// The EPT-coverage fix is exact: the second zero run resumes at
    /// the STAGED initrd end (abutting, disjoint — no double-map) and
    /// covers the pad through ram_size (no hole left). The first run
    /// abuts the authored initrd span from below.
    #[test]
    fn rev_consumer_zero_runs_exact_cover() {
        let con = read_anchor(CONSUMER_RS);
        for needle in [
            "push(plan.kernel_end_gpa, plan.initrd_gpa)",
            "plan.initrd_gpa + plan.initrd_pages * 4096",
            "plan.ram_size",
        ] {
            assert!(con.contains(needle), "consumer.rs missing {needle}");
        }
        // The buggy resume at the leaf-aligned edge must not survive.
        assert!(
            !con.contains("push(\n        plan.initrd_end_gpa,"),
            "zero run still resumes at the leaf-aligned edge — pad unmapped"
        );
    }

    /// The EFER compose arm and BOTH landed-field sync sites: the
    /// apply arm and the configure tail each re-derive the ia32e
    /// entry bit from `vmread(VMCS_GUEST_EFER)` — never from the
    /// door stash (whose LMA bit is meaningless).
    #[test]
    fn rev_vmx_compose_and_both_sync_sites() {
        let vmx = read_anchor(VMX_RS);
        for needle in [
            "(value & !EFER_LMA) |",
            "vmread(VMCS_GUEST_EFER)",
            "let landed = unsafe { vmread(VMCS_GUEST_EFER) }?;",
            "sync_ia32e_entry_bit(landed)?;",
            "sync_ia32e_entry_bit(unsafe { vmread(VMCS_GUEST_EFER) }?)?;",
            "fn sync_ia32e_entry_bit",
            "const VM_ENTRY_IA32E_MODE: u64 = 1 << 9;",
        ] {
            assert!(vmx.contains(needle), "vmx.rs missing {needle}");
        }
        assert!(
            !vmx.contains("sync_ia32e_entry_bit(sregs.get("),
            "raw-stash EFER still drives VM_ENTRY_CONTROLS"
        );
    }

    /// The lane's door-forward claim: the carrier's MSR arm forwards
    /// guest EFER writes through `vcpu_sreg_write` (the axis w8 is
    /// strictly more correct than corr's carrier-local swallow), and
    /// the Pit2 wiring is bound in the leg.
    #[test]
    fn rev_leg_efer_forward_and_pit2_wiring() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "vcpu_sreg_write(vcpu_cptr, VCPU_SREG_EFER, p1)",
            "[vmm_smoke] w8 msr ",
            "let mut pit2 = con::Pit2::new();",
            "pit2.tick();",
            "pit2.write_gate(p1);",
            "pit2.write_data(1, p1);", /* Re-aim (sweep-w13): w13 Pit2 API gained the channel arg */
            "pit2.read(1)",            /* Re-aim (sweep-w13): w13 Pit2 API gained the channel arg */
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
    }

    /// The carried w7 legs are present at their feat-tip shape — the
    /// diff vs `5eeae5059` was zero on vmxrun.rs and reduced to the
    /// w8 EFER arm + sync sites on vmx.rs (verified first-hand; the
    /// corr overlap is a same-hunk conflict, not double-apply).
    #[test]
    fn rev_carried_w7_legs_shape() {
        let vmxrun = read_anchor(VMXRUN_RS);
        for needle in [
            "cr_access_source_gpr",
            "cr_access_set_gpr",
            "w7 entry image",
        ] {
            assert!(vmxrun.contains(needle), "vmxrun.rs missing {needle}");
        }
        let vmx = read_anchor(VMX_RS);
        for needle in [
            "CR4_SMXE",
            "emulate_cr4_write",
            "sreg_shadow_field",
            "CR4_READ_SHADOW",
        ] {
            assert!(vmx.contains(needle), "vmx.rs missing carried {needle}");
        }
    }

    /// F-W8SIN-REV-1's documented contradiction: the lane's pin
    /// module, its commit message, and its sidecar all name
    /// `kernel/logs/w8-sparse-init-null/` evidence — three lane pins
    /// read the log anchor — while the artifact is absent at tip.
    #[test]
    fn rev_lane_pins_reference_absent_log() {
        let pins = read_anchor(LANE_PINS);
        assert!(
            pins.contains(LOG),
            "lane pin module no longer anchors the evidence log"
        );
        let refs = pins.matches(LOG).count();
        assert!(refs >= 1, "log anchor count drifted");
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("kernel/logs/w8-sparse-init-null/"),
            "lane sidecar no longer claims the committed log dir"
        );
    }

    /// F-W8SIN-REV-4's fact cell: the committed lane pin module
    /// carries 9 `#[test]` functions — the sidecar/TRACK-U "8 pins"
    /// claim is a miscount.
    #[test]
    fn rev_lane_pin_count_is_nine() {
        let pins = read_anchor(LANE_PINS);
        let count = pins
            .lines()
            .filter(|line| line.trim_start() == "#[test]")
            .count();
        assert_eq!(count, 9, "lane pin module test count drifted");
    }

    /// Review bookkeeping: END ledger row (517 + 1 = 518), END
    /// lib.rs decl through the successor_admits hatch, sorted
    /// MODS/ROWS admits, own sidecar + review doc on disk.
    #[test]
    fn rev_tracker_census_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */
            "TRACK-U `| ` census drifted"
        ); /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* heal (w25-heal-derived, r_rev_w8_sparse_init_null::rev_tracker_census_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U row");
        assert!(
            last_row.starts_with("| rev-w8-sparse-init-null |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_rev_w8_sparse_init_null\""),
            "MODS missing the review mod admit"
        );
        assert!(
            lib.contains("\"| rev-w8-sparse-init-null |\""),
            "ROWS missing the review ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod.trim() == "pub mod r_rev_w8_sparse_init_null;"
                || successor_admits(last_mod.trim()),
            "own decl not at lib.rs END: {last_mod}"
        );
        for (path, needle) in [
            (REVIEW_DOC, "REVISE"),
            (REVIEW_DOC, "F-W8SIN-REV-1"),
            (REVIEW_DOC, "F-W8SIN-REV-4"),
            (SIDECAR, "BASE:"),
            (SIDECAR, "VERDICT"),
            (SIDECAR, "GATES"),
            (LANE_DOC, "BOUNDED-ADVANCED"),
        ] {
            let text = read_anchor(path);
            assert!(text.contains(needle), "{path} missing {needle}");
        }
    }

    /// F-W8SIN-REV-1 (M) — expected-red defect pin asserting the
    /// FIXED shape: the evidence log the lane's own pins and sidecar
    /// name is present in the tree.
    ///
    /// RED today: `git ls-files kernel/logs/w8-sparse-init-null/` is
    /// empty at `9346a6487` — the committed pin module's three
    /// log-reading tests panic harness-env on the absent anchor.
    #[test]
    fn defect_n_w8sin_rev1_evidence_log_committed() {
        assert!(
            anchor_path(LOG).exists(),
            "F-W8SIN-REV-1: evidence log absent at tip — the commit \
             message and three lane pins name {LOG}"
        );
    }

    /// F-W8SIN-REV-2 (m) — expected-red defect pin asserting the
    /// FIXED shape: the tick wraps at the reload period, not a
    /// bare `reload - (TICKS - count)` subtraction that underflows
    /// u64 whenever `reload + count < PIT2_TICKS_PER_EXIT`.
    ///
    /// RED today: consumer.rs:369 carries the underflowing arm.
    #[test]
    fn defect_n_w8sin_rev2_pit2_tick_wraps_at_reload() {
        let con = read_anchor(CONSUMER_RS);
        assert!(
            !con.contains("self.reload - (PIT2_TICKS_PER_EXIT - self.count)"),
            "F-W8SIN-REV-2: Pit2::tick still underflows — \
             wrap modulo the reload latch"
        );
    }

    /// F-W8SIN-REV-3 (m) — expected-red defect pin asserting the
    /// FIXED shape: the EFER arm re-derives LMA from the authored
    /// LME bit AND the landed CR0.PG (hardware semantics — the corr
    /// lane's compose), instead of OR-ing the stale field LMA.
    ///
    /// RED today: vmx.rs:2137 keeps `(value & !EFER_LMA) |
    /// (vmread(VMCS_GUEST_EFER).unwrap_or(0) & EFER_LMA)` with no
    /// CR0 consult in the arm.
    #[test]
    fn defect_n_w8sin_rev3_efer_lma_rederived_from_lme_and_pg() {
        let vmx = read_anchor(VMX_RS);
        // The arm's window: from the EFER-idx gate to the else arm.
        let arm_at = vmx
            .find("VCPU_SREG_EFER - crate::syscall::VCPU_REG_END")
            .expect("sreg_effective EFER arm");
        let arm = &vmx[arm_at..(arm_at + 3000).min(vmx.len())];
        assert!(
            arm.contains("vmread(VMCS_GUEST_CR0)"),
            "F-W8SIN-REV-3: EFER arm does not re-derive LMA from \
             authored LME && landed CR0.PG (corr compose)"
        );
    }
}
