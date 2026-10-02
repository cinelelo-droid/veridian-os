//! CORRECTIVE leg -- lane `corr-w16-pf-delivery` closing the
//! leg/doc/findings class of the hostile review
//! `rev-w16-pf-delivery` (verdict REVISE -- 0c/2M/2m/3n,
//! `kernel/logs/rev-w16-pf-delivery/REVIEW-W16-PF-DELIVERY.md`).
//! Branched off `wave1/integration` tip `db3121b0e` = the
//! review's merge commit. The in-scope `defect_*_pfrev_*` pins
//! in kernel/tests/r01a-host/src/r_rev_w16_pf_delivery.rs
//! assert the correct state and flip green on this tree with
//! zero edits to the review file and zero edits to the review
//! doc's findings (append-only corrective addendum).
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W16PF-REV-1 (M) -- the semantic union had inverted the
//!      `w16 inj` census literal: the lane build printed it
//!      behind `is_ok()` (committed reflect) but the merge
//!      parked the identical literal inside the door-refusal
//!      else-arm beside `w16_deferred += 1`. The marker is
//!      back behind `is_ok()`; the refusal arm prints its own
//!      `w16 ref` literal (substring-distinct -- `w16
//!      inj-defer` would still contain the banned `w16 inj`
//!      inside the pin's 1,500-byte post-else window), and the
//!      census declaration comment names both markers. The
//!      frozen `leg_census_surface_present` needle is retained
//!      verbatim, so no pin re-aim is owed.
//!  F-W16PF-REV-3 (m) -- the bounce count is four on every
//!      surface that states it: lane doc, impl sidecar, the
//!      `| w16-pf-delivery |` TRACK-U row, and the lane pin's
//!      own prose (re-aim tagged). The canonical log's 4
//!      `reason=0x80000021` + 4 `entry-fail image:` lines
//!      stand as ground truth.
//!  F-W16PF-REV-4 (m) -- the doc names the bound honestly:
//!      the printed census chain is bounded-exhausted (`w16
//!      del` 64 ends :29531, `w16 pfd`/`w16 inj` 48 end
//!      :32731) before the ring-3 probe window opens at
//!      :34697; each ring-3 delivery is proven by the
//!      announce -> `reason=0x0` exit-qual -> progress-print
//!      receipt, not by a printed census line.
//!  F-W16PF-REV-5 (n) -- doc-scope half closed: the lane doc
//!      names gaps (2)/(3) code-closed but unexercised in the
//!      canonical run (`w16 def`=0, `[HYP] w16 inject
//!      defer`=0, `irq-window exit`=0).
//!  F-W16PF-REV-2 (M) / the tail-mechanism half of F-5 /
//!  F-W16PF-REV-6 / F-W16PF-REV-7 -- `kernel/src` machinery
//!  (the `entry_failed` re-latch hole, the vestigial
//!  `Option<u32>` tail code slot, the tail-full `let _ =`
//!  drops, the door's tail-blind occupancy) assigned to the
//!  `w17-inject-starvation` lane, which rewrites that queue;
//!  their defect pins stay red here by assignment. Zero
//!  `kernel/src`/`shared/` bytes on this lane.
//!
//! Corr doc `docs/tracku/W16_PF_DELIVERY_CORR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w16-pf-delivery.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LANE_DOC: &str = "docs/tracku/W16_PF_DELIVERY.md";
    const CORR_DOC: &str = "docs/tracku/W16_PF_DELIVERY_CORR.md";
    const REVIEW_DOC: &str = "kernel/logs/rev-w16-pf-delivery/REVIEW-W16-PF-DELIVERY.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w16_pf_delivery.rs";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w16_pf_delivery.rs";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w16-pf-delivery.cmd.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w16-pf-delivery.cmd.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w16_pf_delivery.rs";

    // === F-1 (M): `w16 inj` marks commits; refusal prints `w16 ref` ===

    /// The same 1,500-byte window the defect pin reads,
    /// re-derived: `w16 inj` sits in the commit arm behind
    /// `is_ok()`, the refusal arm prints `w16 ref` beside its
    /// `w16_deferred` bump, and no `w16 inj` substring survives
    /// anywhere after `} else {` in the window.
    #[test]
    fn corr_rev1_inj_marker_behind_is_ok() {
        let leg = read_anchor(LEG);
        let commit = "vm_inject_interrupt(vm_cptr, vec8)";
        let pos = leg.rfind(commit).expect(commit);
        let window = &leg[pos..(pos + 1500).min(leg.len())];
        let split = window.find("} else {").expect("else arm");
        let ok_arm = &window[..split];
        let err_arm = &window[split..];
        assert!(ok_arm.contains("is_ok()"));
        assert!(ok_arm.contains("[vmm_smoke] w16 inj v=0xe\\n"));
        assert!(err_arm.contains("[vmm_smoke] w16 ref v=0xe\\n"));
        assert!(err_arm.contains("w16_deferred += 1;"));
        assert!(
            !err_arm.contains("w16 inj"),
            "the refusal arm must not carry the commit literal"
        );
    }

    /// The census declaration comment names both markers and
    /// the frozen surface needle (`[vmm_smoke] w16 inj v=0xe\n`)
    /// is retained verbatim -- the literal still exists, now
    /// only on the arm it describes, so no frozen pin needed a
    /// re-aim.
    #[test]
    fn corr_rev1_census_comment_names_both_markers() {
        let leg = read_anchor(LEG);
        assert!(leg.contains("[vmm_smoke] w16 inj v=0xe\\n"));
        let s = leg.find("the trapped-#PF census").expect("census comment");
        let block = &leg[s..(s + 1200).min(leg.len())];
        assert!(block.contains("`w16 inj` marks each committed reflect"));
        assert!(block.contains("`w16 ref`"));
        assert!(block.contains("door-refused"));
    }

    // === F-3 (m): the bounce count is four on every surface ===

    /// Lane doc + impl sidecar + the `| w16-pf-delivery |`
    /// TRACK-U row slice + the lane pin's own prose all say
    /// four and none carries the undercount literal.
    #[test]
    fn corr_rev3_bounce_count_is_four_everywhere() {
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("Four `reason=0x80000021`"));
        assert!(!doc.contains("Three `reason=0x80000021`"));
        let side = read_anchor(IMPL_SIDECAR);
        assert!(side.contains("Four `reason=0x80000021`"));
        assert!(!side.contains("Three `reason=0x80000021`"));
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| w16-pf-delivery |"))
            .expect("the impl lane row");
        assert!(row.contains("Four `reason=0x80000021`"));
        assert!(!row.contains("Three `reason=0x80000021`"));
        // The lane pin's own prose was re-aimed (tagged) to the
        // log's real count.
        let pin = read_anchor(LANE_PIN);
        assert!(pin.contains("the four"));
        assert!(pin.contains("Re-aim (corr-w16-pf-delivery)"));
        assert!(!pin.contains("Three `reason=0x80000021`"));
        assert!(!pin.contains("the three `reason=0x80000021`"));
    }

    // === F-4 (m): the printed-witness bound is named ===

    /// The overclaim is gone and the doc scopes the census
    /// prints to their bounds: `w16 del` 64 ends :29531, `w16
    /// pfd`/`w16 inj` 48 end :32731, before the probe window
    /// :34697; ring-3 delivery is proven by the announce ->
    /// exit-qual -> progress-print receipt.
    #[test]
    fn corr_rev4_census_bound_named() {
        let doc = read_anchor(LANE_DOC);
        assert!(!doc.contains("each user fault witnessed"));
        for token in [
            "bound 64", "bound 48", ":29531", ":32731", ":34697", "receipt",
        ] {
            assert!(doc.contains(token), "doc missing {token}");
        }
    }

    // === F-5 (n): the zero-defer evidence scope is named ===

    /// The lane doc records that the queue-side gaps are
    /// code-closed but unexercised in the canonical run and
    /// names the w17 assignment for the tail machinery itself.
    #[test]
    fn corr_rev5_unexercised_scope_named() {
        let doc = read_anchor(LANE_DOC);
        for token in [
            "def`=0",
            "unexercised",
            "code-closed",
            "w17-inject-starvation",
        ] {
            assert!(doc.contains(token), "doc missing {token}");
        }
    }

    // === F-2/F-6/F-7: recorded as assigned to w17 ===

    /// Every kernel/src finding (the entry-bounce re-latch, the
    /// tail-full silent drops, the tail-blind door occupancy)
    /// is tied to `w17-inject-starvation` in both the corr doc
    /// and the review addendum -- recorded, not silently
    /// dropped, and not touched here.
    #[test]
    fn corr_w17_assignment_recorded() {
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W16PF-REV-2", "F-W16PF-REV-6", "F-W16PF-REV-7"] {
            let pos = corr
                .find(id)
                .unwrap_or_else(|| panic!("corr doc missing {id}"));
            let window = &corr[pos..(pos + 1200).min(corr.len())];
            assert!(
                window.contains("w17-inject-starvation") || window.contains("ASSIGNED-TO-W17"),
                "{id} not tied to w17 in the corr doc"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("ASSIGNED-TO-W17").count(), 3);
    }

    // === defect pins + addendum ===

    /// Every `defect_*_pfrev_*` pin is present verbatim in the
    /// frozen review file, every finding id is named in the
    /// review doc, and the corrective addendum closes the four
    /// in-scope findings while recording the three w17
    /// assignments.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_pfrev_rev1_inj_marker_inverted",
            "defect_m_pfrev_rev2_bounce_re_latch",
            "defect_m_pfrev_rev3_bounce_count",
            "defect_m_pfrev_rev4_census_bound_scope",
            "defect_n_pfrev_rev5_unexercised_tail_scope",
            "defect_n_pfrev_rev6_tail_full_silent",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the review file"
            );
        }
        for n in 1..=7 {
            assert!(
                doc.contains(&format!("F-W16PF-REV-{n}")),
                "finding F-W16PF-REV-{n} absent from the review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 4);
        assert_eq!(addendum.matches("ASSIGNED-TO-W17").count(), 3);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the
    /// corr doc, and the review addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w16-pf-delivery |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w16-pf-delivery |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w16_pf_delivery;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w16_pf_delivery;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w16_pf_delivery\""), "MODS admit");
        assert!(lib.contains("\"| corr-w16-pf-delivery |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=7 {
            assert!(
                corr.contains(&format!("F-W16PF-REV-{n}")),
                "corr doc missing F-W16PF-REV-{n}"
            );
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
    }
}
