//! W1 dma-unmap-tcg — the TCG unmap→reclaim consumer leg.
//!
//! The R0_14 gate audit's consolidated carry table names the bound
//! verbatim: "**TCG unmap→reclaim consumer** (zero in-tree
//! `virtio_dma_unmap` callers post-39.4) — a named carry of the
//! freeze's consumer surface — the TCG leg rides the first in-tree
//! consumer" (`docs/ring0/R0_14_GATE_AUDIT.md` §5, **open**).
//!
//! The first in-tree consumer is 41-ev's `vblk_ev_unmap_reclaim` arc
//! (`vmm_smoke/src/pt_leg.rs`), issued inside `vblk_live` between the
//! live map and the queue arm. This lane is the carry's TCG leg: the
//! authored leg ran under QEMU-TCG (`run-r38-2-tcg.sh`, `ptvblk`,
//! intremap=1, smp=1, three iterations) and the serial is committed
//! under `kernel/logs/tcg-dma-unmap/` — the leg's named bounds
//! verbatim: the unmap's success (`pt vblk ev unmap … ok`) and the
//! reclaim side (`pt vblk ev remap … ok` — the re-claim's
//! `get_or_insert` admitting the fresh record proves the retire ran
//! live), plus both edge verdicts (the never-mapped range's
//! no-record `Ok`; the zero-length typed refusal).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const AUDIT: &str = "docs/ring0/R0_14_GATE_AUDIT.md";
    const LOG_CELL: &str = "kernel/logs/tcg-dma-unmap";
    const SIDECAR: &str = "kernel/logs/solo-integration/dma-unmap-tcg.cmd.txt";
    const DOC: &str = "docs/tracku/W1_DMA_UNMAP_TCG.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// The carry row lives verbatim in the audit's consolidated table —
    /// the bound this lane's evidence discharges.
    #[test]
    fn carry_named_verbatim() {
        let audit = read_anchor(AUDIT);
        for needle in [
            "**TCG unmap→reclaim consumer**",
            "zero in-tree `virtio_dma_unmap` callers post-39.4",
            "the TCG leg rides the first in-tree consumer",
        ] {
            assert!(audit.contains(needle), "the carry row drifted: {needle}");
        }
    }

    /// The committed TCG serial: every iteration carries the leg's
    /// marker chain in order — live map → ev unmap ok → ev remap ok →
    /// unmap-stale ok → unmap-zero refused → live armed — and the
    /// cell's runner cmd.txt closes with `exit_status=0`.
    #[test]
    fn ev_markers_in_committed_logs() {
        for iter in 1..=3 {
            let path = format!("{LOG_CELL}/r38-2-pttcg.r{iter}.log");
            let log = read_anchor(&path);
            let mut cursor = 0usize;
            for needle in [
                "pt vblk live map iova=",
                "pt vblk ev unmap iova=0x40020000 ok",
                "pt vblk ev remap iova=0x40020000 ok",
                "pt vblk ev unmap-stale iova=0x40021000 ok",
                "pt vblk ev unmap-zero refused",
                "pt vblk live armed",
            ] {
                let at = log[cursor..]
                    .find(needle)
                    .unwrap_or_else(|| panic!("iter{iter}: marker missing: {needle}"));
                cursor += at + needle.len();
            }
        }
        let cmd = read_anchor(&format!("{LOG_CELL}/r38-2-pttcg.cmd.txt"));
        for needle in [
            "backend=QEMU-TCG",
            "init_features=ptvblk",
            "intremap=1",
            "smp=1",
            "iter1_exit_status=124",
            "iter1_marker_chains=",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), "the cell cmd.txt drifted: {needle}");
        }
    }

    /// The downstream wedge is recorded verbatim, never laundered:
    /// every iteration's serial carries the wave-a-c4 doorbell's
    /// `init-choreo FATAL` — the Notification retype at init slot 499
    /// hits `free=0` on the 4 MiB untyped pool under the ptvblk
    /// fixture, so the post-legs choreo (gen-2 re-claims, the vblk
    /// attach/fault arcs, `choreography complete`) never runs and the
    /// runner's full marker chains record `broken`. The ev leg's own
    /// bounds land earlier in the window and are unaffected — this pin
    /// binds the wedge's verbatim lines so the finding stays visible.
    #[test]
    fn downstream_doorbell_wedge_verbatim() {
        for iter in 1..=3 {
            let path = format!("{LOG_CELL}/r38-2-pttcg.r{iter}.log");
            let log = read_anchor(&path);
            for needle in [
                "dest_slot=499 requested_type=Notification",
                "error=insufficient memory in Untyped region",
                "[init-choreo] FATAL: doorbell retype failed",
                "pt legs done",
            ] {
                assert!(
                    log.contains(needle),
                    "iter{iter}: the wedge's verbatim lines drifted: {needle}"
                );
            }
        }
    }

    /// The lane doc exists and names the carry, the bounds, the
    /// evidence class, and the evidence paths verbatim.
    #[test]
    fn lane_doc_names_carry_bounds_and_evidence() {
        let doc = read_anchor(DOC);
        for needle in [
            "TCG unmap→reclaim consumer",
            "kernel/logs/tcg-dma-unmap",
            "pt vblk ev unmap iova=0x40020000 ok",
            "pt vblk ev remap iova=0x40020000 ok",
            "pt vblk ev unmap-stale iova=0x40021000 ok",
            "pt vblk ev unmap-zero refused",
            "run-r38-2-tcg.sh",
            "QEMU-TCG",
        ] {
            assert!(doc.contains(needle), "the lane doc drifted: {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, own sidecar
    /// fields, TRACK-U census. Per the W1 convention the integrator
    /// batches the MODS/ROWS admissions and the `rows, N` census
    /// re-aims — the successor_admits hatch is kept so later END
    /// appends stay admitted once the batch lands.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| dma-unmap-tcg |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w1_dma_unmap_tcg;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w1-dma-unmap-tcg", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* heal (w25-heal-derived, r_w1_dma_unmap_tcg::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }
}
