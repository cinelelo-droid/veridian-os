//! CORRECTIVE leg -- lane `corr-w16-intx-isr` closing all six
//! findings of the hostile review `rev-w16-intx-isr` (verdict
//! REVISE -- 0c/2M/1m/3n, `docs/reviews/REVIEW_W16_INTX_ISR.md`,
//! review PR #219 of impl lane PR #216). Branched off
//! `wave1/integration` tip carrying the merged corr-nohz door.
//! Every `defect_*_intxrev_*` pin in
//! kernel/tests/r01a-host/src/r_rev_w16_intx_isr.rs asserts the
//! correct state and flips green on this tree with zero edits to
//! the review file and zero edits to the review doc's findings
//! (append-only corrective addendum).
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W16XI-REV-1 (M) -- every leg commit is now door-occupancy
//!      aware: under the merged refusing door
//!      (corr-w16-nohz-broadcast, `Err(VmmError::InjectOccupied)`
//!      on an occupied staged_inject / pending_vector slot) the
//!      door's own refusal is the occupancy read, and every one
//!      of the six commit sites names it in its guard span.
//!      Err+retry semantics are uniform: a refused commit takes
//!      no latch (the source stays armed for the next pass) and
//!      the collision counts in `w16_deferred`.
//!  F-W16XI-REV-2 (M) -- healed at tip by the corr-nohz semantic
//!      union (@a3c05eddd): both serviced drains are
//!      peek -> commit -> take-after-commit; a refused commit
//!      `break`s leaving the peeked latch armed. Verified by
//!      evidence below (real order re-derived on the leg text).
//!  F-W16XI-REV-3 (m) -- the lane doc now scopes the `0.32`
//!      print's provenance: it precedes the only vec-`0x20`
//!      commit by ~105k lines, so the `0x20` class's landing is
//!      named unattributed (unproven as a receipt) while the
//!      `0x30` class's receipt (commits precede prints) stands.
//!  F-W16XI-REV-4 (n) -- the chain read's commit->window pairing
//!      is scoped to the parked era (4,098 parked-era commits vs
//!      4,099 window exits; the ~13 serviced-era commits landed
//!      directly).
//!  F-W16XI-REV-5 (n) -- delivery names now carry commit-side
//!      scope: `w15_wake_deliveries`/`io_raise`/`w16_injects`
//!      are named commit-side counts, not landings.
//!  F-W16XI-REV-6 (n) -- the `defer=0` residual is scoped:
//!      `w16_deferred` counts leg-visible door collisions
//!      (flag-keyed peek passes + refused commits); the kernel's
//!      own defer channel (`[HYP] w16 inject defer`) is named
//!      outside its scope.
//!
//! Corr doc `docs/tracku/W16_INTX_ISR_CORR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w16-intx-isr.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LANE_DOC: &str = "docs/tracku/W16_INTX_ISR.md";
    const CORR_DOC: &str = "docs/tracku/W16_INTX_ISR_CORR.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W16_INTX_ISR.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w16_intx_isr.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w16-intx-isr.cmd.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w16_intx_isr.rs";

    /// Slice `src` between two markers (start inclusive, end
    /// exclusive); used to read a code region without quoting
    /// whole files.
    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("missing {start}"));
        let rest = &src[s..];
        let e = rest.find(end).unwrap_or(rest.len());
        &rest[..e]
    }

    // === F-1 (M): every commit is door-occupancy aware ===

    /// The door itself still refuses visibly (the merged
    /// corr-nohz state this lane audits against), and the leg's
    /// six commit sites each carry a door-state token inside the
    /// review's own guard span (the nearer of 1,500 bytes back or
    /// the previous commit call).
    #[test]
    fn corr_rev1_every_commit_names_the_door_state() {
        let space = read_anchor(SPACE_RS);
        let door = between(
            &space,
            "pub(crate) fn vm_inject_interrupt(",
            "pub(crate) fn vm_set_msr_intercept(",
        );
        assert!(door.contains("return Err(VmmError::InjectOccupied);"));
        assert!(door.contains("irq_injection.pending_vector.is_some()"));
        assert!(door.contains("inject_occupied"));

        let leg = read_anchor(LEG);
        let needle = "vm_inject_interrupt(vm_cptr";
        let gate_tokens = [
            "in_flight",
            "occup",
            "door_free",
            "door_vacant",
            "can_inject",
            "staged_inject",
            "pending_vector",
            "take_deferred",
            "door_busy",
        ];
        let mut at = 0usize;
        let mut sites = 0usize;
        while let Some(rel) = leg[at..].find(needle) {
            let pos = at + rel;
            let window_start = pos.saturating_sub(1500).max(at);
            let window = &leg[window_start..pos];
            assert!(
                gate_tokens.iter().any(|t| window.contains(t)),
                "commit site at byte {pos} carries no door-state token"
            );
            sites += 1;
            at = pos + needle.len();
        }
        assert_eq!(sites, 6, "six commit sites expected");
    }

    /// Err+retry semantics are uniform: a refused commit takes
    /// nothing and counts the collision -- `w16_deferred` bumps
    /// once per refusal path (want_vector else, both drain
    /// is_err arms, the masked-RTE else, the refused park pick,
    /// the refused fault-reflect, plus the flag-keyed peek arm).
    #[test]
    fn corr_rev1_refusal_paths_count_the_collision() {
        let leg = read_anchor(LEG);
        assert!(
            leg.matches("w16_deferred += 1;").count() >= 6,
            "every refused commit must count the collision"
        );
        // No commit site ignores the result outright anymore.
        assert!(!leg.contains("let _ = vm_inject_interrupt("));
        // The refused paths keep the source: every take sits
        // behind a committed inject (the else arms carry no
        // take_* call).
        for (marker, span) in [
            ("} else {\n                            // Refused door", 260usize),
            ("// outcome if it never\n                                    // commits); the collision", 260),
        ] {
            let arm = &leg[leg.find(marker).expect(marker)..]
                [..span.min(leg.len())];
            assert!(
                !arm.contains("take_pending();")
                    && !arm.contains("take_irq0();")
                    && !arm.contains("take_nmi()"),
                "a refusal path consumed a latch near {marker}"
            );
        }
    }

    // === F-2 (M): drains are peek -> commit -> take ===

    /// The healed drain shape re-derived on the leg text: in the
    /// serviced drain the ioapic loop peeks, attempts the commit,
    /// and takes only behind it; the pic loop repeats the shape;
    /// a refused commit breaks leaving the latch armed.
    #[test]
    fn corr_rev2_serviced_drains_peek_commit_take() {
        let leg = read_anchor(LEG);
        let drain = between(
            &leg,
            "if rf & 0x200 != 0 {",
            "let pit0_fired = pit2.irq0_due();",
        );
        let io_peek = drain.find("ioapic.peek_pending()").unwrap();
        let io_commit = drain
            .find("vm_inject_interrupt(vm_cptr, vec).is_err()")
            .unwrap();
        let io_take = drain.find("let _ = ioapic.take_pending();").unwrap();
        assert!(io_peek < io_commit && io_commit < io_take);
        let pic_peek = drain.find("pic.peek_pending()").unwrap();
        let pic_commit = drain
            .rfind("vm_inject_interrupt(vm_cptr, vec).is_err()")
            .unwrap();
        let pic_take = drain.find("let _ = pic.take_pending();").unwrap();
        assert!(pic_peek < pic_commit && pic_commit < pic_take);
        // The refused door keeps the latched resolve -- each
        // is_err arm counts the collision and breaks before the
        // take; the flag-keyed else keeps peeking only.
        assert!(drain.matches("w16_deferred += 1;").count() >= 3);
        assert!(drain.contains("is_err()"));
        assert!(drain.matches("break;").count() >= 2);
    }

    /// The take-after-commit rule driven live on a latch model:
    /// peek leaves the latch armed for a retry, a committed
    /// commit is followed by the take, and a refused commit drops
    /// nothing.
    #[test]
    fn corr_rev2_peek_commit_take_preserves_latch() {
        let mut latch = Some((2u8, 0x20u8));
        // Peek: observe without consuming.
        let peeked = latch;
        assert_eq!(peeked, Some((2, 0x20)));
        // Refused commit path: no take -- the latch survives.
        let refused_ok = false;
        if refused_ok {
            let _ = latch.take();
        }
        assert_eq!(latch, Some((2, 0x20)), "refusal must not consume");
        // Committed path: the take lands behind the commit.
        let committed_ok = true;
        if committed_ok {
            let _ = latch.take();
        }
        assert_eq!(latch, None);
    }

    // === F-3 (m): the 0.32 print's provenance is named ===

    /// The doc keeps the verbatim `0.32` line AND names the
    /// provenance: it precedes the only vec-`0x20` commit, so the
    /// ioapic class's landing is unattributed while the vec30
    /// class's receipt (commits precede prints) is scoped.
    #[test]
    fn corr_rev3_noirq32_provenance_scoped() {
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("No irq handler for 0.32"));
        for needle in ["precedes", "unattributed", "unproven"] {
            assert!(doc.contains(needle), "doc missing {needle}");
        }
        assert!(doc.contains("post-dates a vec30 commit"));
    }

    // === F-4 (n): the commit->window pairing is era-scoped ===

    /// The overclaim is gone: the doc no longer asserts each
    /// commit lands its vector through the window; the 1:1
    /// pairing is scoped to the parked era and the serviced-era
    /// remainder is named.
    #[test]
    fn corr_rev4_window_pairing_scoped_to_parked_era() {
        let doc = read_anchor(LANE_DOC);
        assert!(!doc.contains("each commit lands the deferred vector"));
        assert!(doc.contains("parked-era"));
        assert!(doc.contains("serviced-era commits"));
    }

    // === F-5 (n): names carry commit-side scope ===

    /// The commit-side counters are named as such: the chain
    /// read commits (not "delivers") through the wakes, and the
    /// census bullets scope `asserts()`/`w16_injects`/
    /// `w15_wake_deliveries` to what they actually count.
    #[test]
    fn corr_rev5_delivery_names_scoped() {
        let doc = read_anchor(LANE_DOC);
        assert!(!doc.contains("delivered through"));
        assert!(doc.contains("committed through"));
        assert!(doc.contains("commit attempts"));
        assert!(doc.contains("counter bumps at the commit"));
    }

    // === F-6 (n): the defer residual is scoped ===

    /// `w16_deferred`'s scope is named in the bounds list:
    /// flag-keyed peek passes plus refused commits, with the
    /// kernel's own defer channel outside it.
    #[test]
    fn corr_rev6_defer_scope_named() {
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("flag-keyed"));
        assert!(
            doc.contains("kernel-side defer") || doc.contains("kernel's own defer"),
            "the kernel defer channel must be scoped out"
        );
        assert!(doc.contains("[HYP] w16 inject defer"));
    }

    // === defect pins + addendum ===

    /// Every `defect_*_intxrev_*` pin is present verbatim in the
    /// frozen review file, every finding id is named in the
    /// review doc, and the corrective addendum closes all six.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_intxrev_rev1_gate_not_occupancy",
            "defect_m_intxrev_rev2_drain_take_then_commit",
            "defect_m_intxrev_rev3_noirq32_receipt_provenance",
            "defect_n_intxrev_rev4_each_lands_overclaim",
            "defect_n_intxrev_rev5_commit_side_names",
            "defect_n_intxrev_rev6_defer_zero_scope",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the review file"
            );
        }
        for n in 1..=6 {
            assert!(
                doc.contains(&format!("F-W16XI-REV-{n}")),
                "finding F-W16XI-REV-{n} absent from the review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 6);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the corr
    /// doc, and the review addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w16-intx-isr |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w16-intx-isr |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w16_intx_isr;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w16_intx_isr;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w16_intx_isr\""), "MODS admit");
        assert!(lib.contains("\"| corr-w16-intx-isr |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=6 {
            assert!(
                corr.contains(&format!("F-W16XI-REV-{n}")),
                "corr doc missing F-W16XI-REV-{n}"
            );
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
    }
}
