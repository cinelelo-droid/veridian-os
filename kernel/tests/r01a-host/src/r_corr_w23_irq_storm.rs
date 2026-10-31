//! CORRECTIVE leg -- lane `corr-w23-irq-storm` closing all
//! three findings of the hostile review `rev-w23-irq-storm`
//! (verdict REVISE -- 0c/0M/1m/2n,
//! `docs/reviews/REVIEW-W23-IRQ-STORM.md`, review of impl
//! `feat/w23-irq-storm` merged inside the fused tip
//! `6c39bde8a`). Branched off `origin/wave1/integration` tip
//! `6c39bde8a` (the review merge is inside).
//!
//!   * F-W23IS-REV-1 (m): the five stale comment sites in
//!     `vmm_smoke/src/linux_leg.rs` that narrated the REMOVED
//!     masked-RTE vec30 fallback as live behavior are rewritten
//!     to describe the outcome-gated post-fix contract (the
//!     RTE[2] verdict gates the commit; a masked/filtered edge
//!     drops on the wire; `take_irq0()` runs on every reached
//!     fire; the vec30 census is a tripwire that must print
//!     n=0).
//!   * F-W23IS-REV-2 (n): the 0x32 residual's mechanism is
//!     named UNISOLATED in `docs/tracku/W23_IRQ_STORM.md` and
//!     the TRACK-U impl row -- the in-guest (guest-internal)
//!     candidate is listed alongside the host-edge class
//!     (external-interrupt exiting deliberately off at
//!     pin=0x56 bit0; a real host wire edge pending at entry
//!     vectors into the guest IDT invisibly to `w16 del`;
//!     0x20 == 8259 ICW2 base).
//!   * F-W23IS-REV-3 (n): the lane doc names the coverage
//!     residual -- `out acc=0` in both logs, zero `w16intx
//!     park fire` lines, `wake_deliveries=0`, `io_out=0
//!     io_dlv=0` -- the commit arm and the park arm are
//!     verified structurally, not dynamically.
//!
//! `defect_*_w23is_rev*` pins flip green via the real fixes --
//! zero edits to the review file's defect tests or the review
//! doc's findings (a corrective addendum marks each CLOSED).
//! Lane doc `docs/tracku/CORR_W23_IRQ_STORM.md`; sidecar
//! `kernel/logs/solo-integration/corr-w23-irq-storm.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LANE_DOC: &str = "docs/tracku/W23_IRQ_STORM.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W23_IRQ_STORM.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W23-IRQ-STORM.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w23_irq_storm.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w23-irq-storm.cmd.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w23_irq_storm.rs";

    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    // === F-W23IS-REV-1 (m): the stale narration is gone and
    // === each rewritten block names the outcome-gated post-fix
    // === contract the code actually implements -- re-derived
    // === against the live text, not just the deleted phrases.

    #[test]
    fn corr_rev1_verdict_gated_narration() {
        let leg = read_anchor(LEG_RS);
        // The four banned narration phrases the defect pin
        // asserted absent -- re-derived here too.
        for needle in [
            "direct-inject 0x30 while it stays masked",
            "virtual-wire vector 0x30 while RTE[2] stays",
            "falls back to the legacy 0x30",
            "only runs on the commit path",
        ] {
            assert!(
                !leg.contains(needle),
                "stale fabricator narration survives: {needle}"
            );
        }
        // And the rewritten blocks describe the post-fix
        // contract on every site the review named.
        for needle in [
            "RTE[2] verdict gates whether a vector commits",
            "verdict gate the commit (a masked line drops\n",
            "runs on every reached fire",
            "this census is a tripwire that",
            "its fire rides the\n",
        ] {
            assert!(
                leg.contains(needle),
                "outcome-gated narration missing: {needle}"
            );
        }
        // The real behavior under the rewritten prose:
        // assert_line(2) returns a verdict the fire matches on,
        // and take_irq0 runs unconditionally on both sites.
        assert_eq!(
            count_lines(&leg, "let fire_outcome ="),
            2,
            "fire outcome not computed at both sites"
        );
        assert!(
            count_lines(&leg, "pit2.take_irq0();") >= 2,
            "take_irq0 not unconditional at the fire sites"
        );
        assert!(
            leg.contains("MaskedDrop/PendLatch/filtered consume"),
            "the masked-edge wire-drop class is not named"
        );
    }

    // === F-W23IS-REV-2 (n): the residual's mechanism is named
    // === unisolated and the host-edge candidate class is
    // === listed alongside the in-guest one -- on the lane doc
    // === AND the TRACK-U impl row.

    #[test]
    fn corr_rev2_residual_unisolated() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "unisolated",
            "host-edge",
            "PIN_BASED_EXT_INT_EXITING",
            "in-guest",
            // The preserved name still stands (impl pin binds it).
            "guest-internal",
        ] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        // The row names it too -- the finding's surfaces.
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w23-irq-storm |"))
            .expect("impl lane row missing");
        assert!(
            row.contains("unisolated"),
            "TRACK-U row does not name the mechanism unisolated"
        );
        assert!(
            row.contains("host-edge") || row.contains("host edge"),
            "TRACK-U row does not list the host-edge class"
        );
    }

    // === F-W23IS-REV-3 (n): the doc names the coverage
    // === residual honestly -- the drop side exercised, the
    // === commit and park arms unexercised -- with no
    // === fabricated carrier evidence.

    #[test]
    fn corr_rev3_coverage_residual_named() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "Coverage bound",
            "acc=0",
            "park fire",
            "wake_deliveries=0",
            "io_out=0 io_dlv=0",
        ] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        // The bound is a bound: the doc names the unexercised
        // state, never a fabricated commit-path observation.
        assert!(
            doc.contains("not dynamically by carrier evidence"),
            "the honest unexercised-path note is missing"
        );
    }

    // === defect pins + review doc stay byte-stable -- each
    // === `defect_*` pin name exists verbatim, zero edits; the
    // === corrective addendum marks every finding CLOSED.

    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_m_w23is_rev1_stale_fabricator_narration",
            "defect_n_w23is_rev2_guest_internal_overattribution",
            "defect_n_w23is_rev3_coverage_residual_unnamed",
        ] {
            assert!(rev.contains(name), "missing defect pin {name}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W23IS-REV-1", "F-W23IS-REV-2", "F-W23IS-REV-3"] {
            assert!(doc.contains(id), "missing finding {id}");
        }
        let addendum = doc
            .split("Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 3);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file and the
    /// corr doc.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w23-irq-storm |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w23-irq-storm |"));
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w23_irq_storm;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w23_irq_storm;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w23_irq_storm\""), "MODS admit");
        assert!(lib.contains("\"| corr-w23-irq-storm |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W23IS-REV-1", "F-W23IS-REV-2", "F-W23IS-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
    }
}
