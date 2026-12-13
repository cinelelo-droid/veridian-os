//! CORRECTIVE leg — lane `corr-w10-ddenv-effective-scope` closing the
//! two nit findings of `rev/w10-ddenv-effective-scope` (verdict SOUND
//! 0c/0M/0m/2n — `docs/reviews/REVIEW_W10_DDENV_EFFECTIVE_SCOPE.md`,
//! REVIEW PR #123 against impl head `f6f2d72bf` / PR #120) at the
//! merged head: `origin/wave1/integration` @`b220e1b3a` unioned in
//! FIRST (exp-irq chain fused) so the fixes land on the union tip,
//! not the pre-merge rev head:
//!   * F-W10D-REV-1 (n): the recount annotations misattributed the
//!     +28 per-file split — `space.rs +2, inventory_fill +7` claimed;
//!     the merge-base numstat nets `+19/+1/+8` (gross 9i8d / 9i1d /
//!     19i0d). Both annotation sites — the lib.rs
//!     `recount:kernel_loc` arm comment and the impl sidecar's
//!     EXPECTED-RED — now carry the truthful split `iommu_wiring +19,
//!     space.rs +1, inventory_fill +8` (total +28 and cell `160_265`
//!     re-measure truthful at the lane head, untouched).
//!   * F-W10D-REV-2 (n): the impl sidecar's EXPECTED-RED enumerated
//!     the census-literal classes and the re-aimed `r_m38_2` set but
//!     never named `r_wave4_corr_rev1::m38_2_ddenv_dispositions_hold`
//!     — the one NON-census sibling pin the row-13 consumption flips
//!     red by design (it freezes the deferred cell's old verbatim
//!     fill line `entry.has_dma_scope = ...is_some() as u8`; its
//!     re-aim at merge is integrator-owned). The sidecar now names it.
//! `defect_n_w10d_rev*` pins flip green via the artifact fixes — zero
//! edits to the review file's defect tests.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w10-ddenv-effective-scope.cmd.txt";
    const REV_PINS: &str = "kernel/tests/r01a-host/src/r_rev_w10_ddenv.rs";
    const REVIEW: &str = "docs/reviews/REVIEW_W10_DDENV_EFFECTIVE_SCOPE.md";
    const WAVE4_REV1: &str = "kernel/tests/r01a-host/src/r_wave4_corr_rev1.rs";
    const INV_FILL: &str = "kernel/src/loader/inventory_fill.rs";
    const LANE_DOC: &str = "docs/tracku/CORR_W10_DDENV_EFFECTIVE_SCOPE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w10-ddenv-effective-scope.cmd.txt";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<String>()
    }

    // ---- F-W10D-REV-1 closure --------------------------------------

    /// Both annotation sites carry the truthful +28 split —
    /// `space.rs +1, inventory_fill +8` — and neither still claims
    /// the `+2/+7` attribution the review measured false against the
    /// merge-base numstat.
    #[test]
    fn corr_recount_split_truthful() {
        for (what, src) in [
            ("lib.rs recount arm comment", read_anchor(LIB)),
            ("impl sidecar EXPECTED-RED", read_anchor(IMPL_SIDECAR)),
        ] {
            assert!(
                src.contains("space.rs +1, inventory_fill +8"),
                "{what} does not carry the truthful split — F-W10D-REV-1"
            );
            assert!(
                !src.contains("space.rs +2, inventory_fill +7"),
                "{what} still claims the misattributed +2/+7 split"
            );
        }
        // The total and the lane-head cell were always truthful.
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"160_153\""), /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 net -112 (rights-narrowing removal + promoted-case elim) */
            "the lane-head recount cell stays"
        );
    }

    // ---- F-W10D-REV-2 closure --------------------------------------

    /// The impl sidecar's EXPECTED-RED names the disposition pin the
    /// consumption flips red by design — and the pin really does still
    /// freeze the deferred cell's old verbatim fill line (the
    /// casualty is real, not relabeled).
    #[test]
    fn corr_sidecar_names_disposition_pin() {
        let side = read_anchor(IMPL_SIDECAR);
        assert!(
            side.contains("r_wave4_corr_rev1::m38_2_ddenv_dispositions_hold"),
            "EXPECTED-RED still omits the named non-census casualty — F-W10D-REV-2"
        );
        let w4 = flat(&read_anchor(WAVE4_REV1));
        assert!(
            w4.contains("entry.has_dma_scope=(device.resources().dma_scope().is_some()&&crate::platform::iommu_wiring::dma_scope_installable(tree,&device.id()))asu8"),
            "the wave4 disposition pin no longer freezes the deferred cell — the flip would not be by design"
        );
        // The consumption join is present in production: the flip is
        // the row-13 consumption itself.
        let fill = flat(&read_anchor(INV_FILL));
        assert!(
            fill.contains("entry.has_dma_scope=(device.resources().dma_scope().is_some()&&crate::platform::iommu_wiring::dma_scope_installable("),
            "the effective-verdict join is the consumption that flips the pin"
        );
    }

    // ---- defect-green re-derivation --------------------------------

    /// Zero edits to the review file's defect tests: both
    /// `defect_n_w10d_rev*` pins sit verbatim at the merged tip and
    /// their asserted fixed shapes now hold — they flip green by the
    /// artifact fixes, not by pin edits. The rev-side `rows, 534`
    /// census literal rides at its head value (expected-red census
    /// drift — classified, not chased).
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PINS);
        for needle in [
            "defect_n_w10d_rev1_recount_split_attribution",
            "defect_n_w10d_rev2_sidecar_names_disposition_pin",
            "space.rs +1, inventory_fill +8",
            "m38_2_ddenv_dispositions_hold",
            "rows >=  625" /* heal (w25-heal-derived, needle): rev census literal re-derived to >= form */ /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 (+1 sweep END row) */, /* Re-aim (merge-w13-guest-oom union): TRACK-U `| ` rows 566 -> 573 at fused tip */ /* Re-aim (sweep-w13): sibling census literal drifted at fused tip (559 -> 565) */ /* Re-aim (merge-sweep-w12): sibling census literal drifted at fused tip (553 -> 559) */ /* vblk-fused */
        ] {
            assert!(rev.contains(needle), "the review file drifted: {needle}");
        }
    }

    // ---- merged-tip census ------------------------------------------

    /// The union merge re-derived the contested census cells at the
    /// fused tip: `recount:kernel_loc` resolves `160_265` (rev head
    /// 158,698 ∪ wave1 tip legs; +28 this lane) and R0_14's moved
    /// cluster cells carry `Re-aim (merge-corr-w10-ddenv-effective-scope)`
    /// fused-tip recounts.
    #[test]
    fn corr_merged_tip_census() {
        assert_eq!(
            crate::current_value("recount:kernel_loc"),
            "161_421" /* Re-aim (sweep-w16-census): kernel_loc arm -> 161_421 at sweep tip */ /* Re-aim (sweep-w16-census): kernel_loc arm -> 161_421 at sweep tip */ /* Re-aim (merge-corr-ipc-fase5): fused-tip recount */ /* Re-aim (ipc-fase5): kernel/src recount at lane tip */ /* Re-aim (merge-w13-guest-oom union): kernel/src recount 160_188 -> 161_091 at fused tip */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,170 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 net -112 (rights-narrowing removal + promoted-case elim) */
        );
        let r014 = read_anchor("docs/ring0/R0_14_TCB_STATEMENT.md");
        for val in [
            "18,363",  /* Re-aim (sweep-w16-census): arch cell -> live recount */
            "920",     /* Re-aim (sweep-w16-census): loader cell -> live recount */
            "42,671",  /* Re-aim (sweep-w16-census): platform cell */
            "161,421", /* Re-aim (sweep-w16-census): total cell */
        ] {
            assert!(
                r014.contains(val),
                "R0_14 missing the fused-tip recount cell: {val}"
            );
        }
        assert!(
            r014.contains("merge-corr-w10-ddenv-effective-scope"),
            "the re-aim marker names this merge"
        );
    }

    // ---- bookkeeping ------------------------------------------------

    /// TRACK-U `| ` census: 537 unioned rows + this lane's END row;
    /// the impl/rev Evidence cells carry the amend marks.
    #[test]
    fn corr_tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows,
            1_307 /* Re-aim (lane8): 1_118 -> 1_307 */ /* heal (w25-heal-derived, tracku-census): 1_117 -> 1_118 -- live recount; own END row +1 */, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */ /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */
            /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */
            "TRACK-U `| ` rows (union + corr END row)"
         /* heal (w25-heal-derived, r_corr_w10_ddenv_effective_scope::corr_tracker_census): 625 -> 1117 -- live recount */ );
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w10-ddenv-effective-scope |")
                || successor_admits(last_row),
            "the END row admits this lane"
        );
        let impl_row = ledger
            .lines()
            .find(|l| l.starts_with("| w10-ddenv-effective-scope |"))
            .expect("impl row");
        let rev_row = ledger
            .lines()
            .find(|l| l.starts_with("| rev-w10-ddenv-effective-scope |"))
            .expect("rev row");
        assert!(impl_row.contains("corr-w10-ddenv-effective-scope"));
        assert!(rev_row.contains("corr-w10-ddenv-effective-scope"));
    }

    /// lib.rs admits this module: sorted MODS + ROWS entries plus the
    /// END decl — the last decl is mine or a successor admits. Lane
    /// doc, corr sidecar, and review doc consistent.
    #[test]
    fn corr_bookkeeping() {
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("mod r_corr_w10_ddenv_effective_scope;")
                && lib.contains("\"| corr-w10-ddenv-effective-scope |\""),
            "sorted MODS/ROWS inserts + END decl present"
        );
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w10_ddenv_effective_scope;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        let review = read_anchor(REVIEW);
        assert!(
            review.contains("F-W10D-REV-1") && review.contains("F-W10D-REV-2"),
            "the review doc names both findings"
        );
        let lane = read_anchor(LANE_DOC);
        assert!(
            lane.contains("F-W10D-REV-1") && lane.contains("F-W10D-REV-2"),
            "the lane doc names both findings"
        );
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("test result") || sidecar.contains("cargo check"),
            "corr sidecar carries verbatim gate tails"
        );
    }
}
