//! Corrective pins closing rev/w4-vcpu-sregs-live-write's three
//! findings (docs/reviews/REVIEW_W4_VCPU_SREGS_LIVE_WRITE.md —
//! REVISE 0c/0M/0m/3n) on `corr/w4-vcpu-sregs-live-write`, PR into
//! `wave1/integration`:
//!
//!   F-W4VSL-REV-1 (nit): `[vmm_smoke] vcpu paused (never-entered)`
//!       was a stale TCG-posture label — on the reviewed leg the
//!       paused vCPU ran six named exits (`ever_entered=true`). The
//!       marker is now posture-honest: `ever_entered=<bool>` driven
//!       by a carrier-side mirror of the kernel's `entered_backend`
//!       predicate; every chain gate's needle re-aimed; the
//!       sha256-pinned committed serial keeps the stale line
//!       verbatim with the rename noted in its sidecar.
//!   F-W4VSL-REV-2 (nit): the honest bound claimed "the SVM VMCB
//!       arm shares the staged-image contract" — false: the SVM
//!       backend variant carries no `sregs`/`VcpuSregImage` and
//!       `sreg_write` lands directly on the VMCB save area (live by
//!       construction). The bound now names that shape.
//!   F-W4VSL-REV-3 (nit): the impl TRACK-U row said "mid-flight
//!       kicks" — the leg's kicks were parked-latched (latched
//!       while `Parked`, consumed at generic entry as
//!       `VmExit::Kick`); "mid-flight" is vm.rs's defined term for
//!       the in-flight consume point that dispatches and applies
//!       first. The cell reads parked-latched.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SMOKE: &str = "vmm_smoke/src/main.rs";
    const VM: &str = "kernel/src/vm.rs";
    const IMPL_DOC: &str = "docs/tracku/W4_VCPU_SREGS_LIVE_WRITE.md";
    const REVIEW: &str = "docs/reviews/REVIEW_W4_VCPU_SREGS_LIVE_WRITE.md";
    const LANE_DOC: &str = "docs/tracku/CORR_W4_VCPU_SREGS_LIVE_WRITE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w4-vcpu-sregs-live-write.cmd.txt";
    const SERIAL_SIDECAR: &str = "kernel/logs/w4-vcpu-sregs-live-write/w4-sregs-live-write.cmd.txt";
    const SERIAL: &str = "kernel/logs/w4-vcpu-sregs-live-write/w4-sregs-live-write.log";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// F-W4VSL-REV-1 closure: the pause marker reports the leg's real
    /// entered posture. The carrier mirrors the kernel's
    /// `entered_backend` predicate — only a non-KICK `Ok` exit marks
    /// the vCPU entered (a KICK consume dispatches no backend), so
    /// this leg prints `ever_entered=true` and the TCG legs print
    /// `false`. Every runner's chain needle re-aimed; the committed
    /// serial keeps the stale line verbatim and its sidecar records
    /// the rename.
    #[test]
    fn f1_pause_marker_posture_honest() {
        let s = read_anchor(SMOKE);
        assert!(
            !s.contains("vcpu paused (never-entered)"),
            "pause marker still claims never-entered on every leg"
        );
        for needle in [
            "vcpu paused (ever_entered=",
            "vcpu_entered |= exit != VCPU_RUN_EXIT_KICK",
            "let mut vcpu_entered = false;",
        ] {
            assert!(s.contains(needle), "vmm_smoke lost {needle}");
        }
        // Every chain gate that carried the stale label re-aimed.
        // Split by what consumes the needle: runners whose markers
        // are ordered-matched onto a committed serial keep the
        // posture-neutral short form `[vmm_smoke] vcpu paused`
        // (matches both the sha-pinned serials, which keep the stale
        // line verbatim, and the new posture-carrying output); the
        // reviewed leg's own gate carries the honest
        // `ever_entered=true`; the never-entered TCG legs keep
        // `ever_entered=false` (r41_3 pins that needle verbatim).
        for (runner, needle) in [
            (
                "tools/run-w4-sregs-live-write.sh",
                "vcpu paused (ever_entered=true)",
            ),
            ("tools/run-w2-sregs-kvm.sh", "[vmm_smoke] vcpu paused"),
            ("tools/run-w1-vmx-kvm.sh", "[vmm_smoke] vcpu paused"),
            ("tools/run-r30-6-tcg.sh", "vcpu paused (ever_entered=false)"),
            ("tools/run-r36-1-tcg.sh", "vcpu paused (ever_entered=false)"),
        ] {
            let r = read_anchor(runner);
            assert!(
                !r.contains("vcpu paused (never-entered)"),
                "{runner} still carries the stale never-entered needle"
            );
            assert!(
                r.contains(needle),
                "{runner} lost its posture needle {needle}"
            );
        }
        // The committed serial is sha256-pinned evidence — the stale
        // line stays verbatim, and the rename is noted in its
        // sidecar.
        let serial = read_anchor(SERIAL);
        assert!(
            serial.contains("[vmm_smoke] vcpu paused (never-entered)"),
            "committed serial must keep the stale line verbatim"
        );
        let sc = read_anchor(SERIAL_SIDECAR);
        assert!(
            sc.contains("marker_rename=corr-w4-vcpu-sregs-live-write"),
            "serial sidecar lost the rename note"
        );
        // r41_3's runner needle re-aimed alongside (it pins the
        // runner text, not the serial).
        let r41 = read_anchor("kernel/tests/r01a-host/src/r41_3.rs");
        assert!(
            r41.contains("vcpu paused (ever_entered=false)"),
            "r41_3's runner needle not re-aimed"
        );
    }

    /// F-W4VSL-REV-2 closure: the honest bound names SVM's real
    /// shape — no staged image on that arm; `sreg_write` lands
    /// directly on the VMCB save area (live by construction).
    #[test]
    fn f2_svm_bound_direct_vmcb() {
        let doc = read_anchor(IMPL_DOC);
        assert!(
            !doc.contains("SVM VMCB arm shares the staged-image contract"),
            "honest bound still attributes the staged-image contract to SVM"
        );
        assert!(
            doc.contains("SVM arm carries no staged image") && doc.contains("VMCB save area"),
            "honest bound lost the direct-VMCB correction"
        );
        // The variant really carries no staged sreg image — the pin
        // re-derives the bound, not just the doc text.
        let vm = read_anchor(VM);
        let arm = vm
            .find("Svm {\n        vmcb:")
            .expect("SVM backend variant");
        let slice = &vm[arm..(arm + 400).min(vm.len())];
        assert!(
            slice.contains("vmcb") && !slice.contains("VcpuSregImage"),
            "SVM backend variant unexpectedly carries a staged sreg image"
        );
    }

    /// F-W4VSL-REV-3 closure: the impl row's kick cell reads
    /// parked-latched — the leg's kicks were latched while `Parked`
    /// and consumed at generic entry; vm.rs's defined "mid-flight"
    /// term names the other consume point (latched while `Entered`,
    /// dispatched, applied first).
    #[test]
    fn f3_kick_term_parked_latched() {
        let ledger = read_anchor(TRACKER);
        let impl_row = ledger
            .lines()
            .find(|line| line.starts_with("| w4-vcpu-sregs-live-write |"))
            .expect("impl row");
        assert!(
            !impl_row.contains("mid-flight kicks"),
            "impl row still borrows the mid-flight term for parked kicks"
        );
        assert!(
            impl_row.contains("parked-latched kicks"),
            "impl row lost the parked-latch term"
        );
        // The kernel's defined term stays put — this correction is
        // doc-accuracy, not semantics.
        let vm = read_anchor(VM);
        assert!(
            vm.contains("latched mid-flight"),
            "vm.rs lost the in-flight kick definition"
        );
        let doc = read_anchor(IMPL_DOC);
        assert!(
            !doc.contains("mid-flight kicks"),
            "impl doc still borrows the mid-flight term"
        );
    }

    /// The review doc carries the corrective addendum recording
    /// per-finding closure on this head — same convention the w1/w2/w3
    /// corrective lanes established.
    #[test]
    fn review_addendum_records_closure() {
        let doc = read_anchor(REVIEW);
        for needle in [
            "Corrective addendum",
            "corr-w4-vcpu-sregs-live-write",
            "F-W4VSL-REV-1",
            "F-W4VSL-REV-2",
            "F-W4VSL-REV-3",
        ] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, MODS/ROWS/END lib.rs
    /// admissions, impl/rev Evidence cells, own sidecar fields,
    /// named lane doc, TRACK-U census, the central recount cell
    /// unchanged on this head (zero kernel production bytes).
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| corr-w4-vcpu-sregs-live-write |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| corr-w4-vcpu-sregs-live-write |"))
            .expect("corr row");
        assert!(
            own_row.contains("ever_entered")
                && own_row.contains("VMCB")
                && own_row.contains("parked-latched"),
            "corr row lost the fix names"
        );
        // The impl/rev rows' Evidence cells record the correction.
        let impl_row = ledger
            .lines()
            .find(|line| line.starts_with("| w4-vcpu-sregs-live-write |"))
            .expect("impl row");
        let rev_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w4-vcpu-sregs-live-write |"))
            .expect("rev row");
        assert!(
            impl_row.contains("corr-w4-vcpu-sregs-live-write")
                && rev_row.contains("corr-w4-vcpu-sregs-live-write"),
            "impl/rev Evidence cells did not note the correction"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_w4_vcpu_sregs_live_write\","));
        assert!(lib.contains("\"| corr-w4-vcpu-sregs-live-write |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_w4_vcpu_sregs_live_write;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits("pub mod r_corr_w4_vcpu_sregs_live_write;"));
        assert!(successor_admits("| corr-w4-vcpu-sregs-live-write |"));
        // Central recount cell unchanged — the diff is vmm_smoke,
        // runners, docs and pins; kernel/src LoC stays at the
        // reviewed head's figure.
        assert!(
            lib.contains("\"recount:kernel_loc\" => \"161_421\", /* Re-aim (sweep-w16-census): kernel/src recount 161_249 -> 161_421 at sweep tip; 248 files / 645 unsafe / 141 asm */" /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — verbatim-delivery consolidation */),
            "central recount cell drifted"
        );
        let doc = read_anchor(LANE_DOC);
        for needle in ["F-W4VSL-REV-1", "REVISE", "host-model"] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/w4-vcpu-sregs-live-write", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */
            /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (corr-w4-vcpu-sregs-live-write): this lane's END row */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_corr_w4_vcpu_sregs_live_write::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
