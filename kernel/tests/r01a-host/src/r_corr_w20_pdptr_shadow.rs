//! CORRECTIVE leg -- lane `corr-w20-pdptr-shadow` closing all
//! three findings of the hostile review `rev-w20-pdptr-shadow`
//! (verdict REVISE -- 0c/0M/1m/2n, report
//! `kernel/logs/rev-w20-pdptr-shadow/REVIEW-W20-PDPTR-SHADOW.md`).
//! The `defect_*_w20ps_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w20_pdptr_shadow.rs assert
//! the correct state and flip green on this tree with zero
//! edits to the review file and zero edits to the review
//! doc's findings (append-only corrective addendum). Every
//! closure lands on the pdptr-shadow lane's own report
//! machinery -- the impl doc `docs/tracku/W20_PDPTR_SHADOW.md`
//! and the rl legend comment in
//! `kernel/src/arch/x86_64/vmxrun.rs` (comment text only; zero
//! behavioral change).
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W20PS-REV-1 (m) -- the probe log is re-counted: exactly
//!      three `w20 pdptr n=` census events over the run's
//!      three boots (initial boot + the two `w17r reset
//!      commit` generations; `w17r done` is an end-of-run
//!      tally, `gen=2` counts committed reset generations, so
//!      per-boot events = 3 / (1 + 2) = 1). The doc now says
//!      one PAE-active entry per boot (one per wedge cycle).
//!  F-W20PS-REV-2 (n) -- the rl assignment is re-parsed out of
//!      vmxrun.rs: `rl = if wr.is_ok() { 1 } else { 2 };`
//!      records rl=2 on a failed chained vmwrite just as the
//!      `else { rl = 2; }` arm records it on a PDPT read miss;
//!      a partial write self-heals next entry (`sh != frv`
//!      re-triggers). The code comment and the doc now name
//!      both causes. (The review's "pin text" phrase resolves
//!      to those two surfaces -- the impl pin file never named
//!      rl=2; it pins the rl=0/rl=1 log lines only.)
//!  F-W20PS-REV-3 (n) -- the fixed run's `w17r done: reqs=0
//!      ... commit=0` is re-derived off the committed carrier
//!      log against the probe run's `reqs=2 commit=2 gen=2`;
//!      the doc now states the w19 reset-door evidence chain
//!      retires by design on this path.
//!
//! Corr doc `docs/tracku/CORR_W20_PDPTR_SHADOW.md`; sidecar
//! `kernel/logs/solo-integration/corr-w20-pdptr-shadow.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const VMXRUN: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const PROBE_LOG: &str = "kernel/logs/w20-pdptr-shadow/carrier-probe.host-smp1-m768.log";
    const CARRIER_LOG: &str = "kernel/logs/w20-pdptr-shadow/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W20_PDPTR_SHADOW.md";
    const REVIEW_DOC: &str = "kernel/logs/rev-w20-pdptr-shadow/REVIEW-W20-PDPTR-SHADOW.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w20_pdptr_shadow.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_W20_PDPTR_SHADOW.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w20-pdptr-shadow.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w20_pdptr_shadow.rs";
    const MARK: &str = "corr (w20-pdptr-shadow";

    /// Count lines containing a needle.
    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    // === F-W20PS-REV-1 (m): one PAE-active entry per boot ===

    /// The committed probe census is re-counted: exactly three
    /// `w20 pdptr n=` events over the run's three boots. Boot
    /// count is re-derived from the log itself -- one initial
    /// boot plus the two `w17r reset commit` generations
    /// (`w17r done` is an end-of-run tally; `gen=2` counts
    /// committed reset generations, and the third triple hits
    /// `w19 bound: triple past reset door`). The doc must no
    /// longer claim two per boot and must name the one-per
    /// count.
    #[test]
    fn corr_rev1_pae_entry_count_fixed() {
        let log = read_anchor(PROBE_LOG);
        let events = count_lines(&log, "w20 pdptr n=");
        assert_eq!(events, 3, "probe census event count drifted");
        // Re-derive the boot count: initial boot + committed
        // reset generations.
        let commits = count_lines(&log, "w17r reset commit");
        assert_eq!(commits, 2, "reset-commit census drifted");
        let boots = 1 + commits;
        assert_eq!(boots, 3, "boot census drifted");
        // One event per boot: 3 events / 3 boots.
        assert_eq!(events / boots, 1, "not one event per boot");
        // The tally field names the generations committed.
        assert!(log.contains("w17r done: reqs=2"), "probe tally drifted");
        assert!(log.contains("commit=2"), "probe commit census drifted");
        assert!(log.contains("gen=2"), "probe gen census drifted");
        // The third triple hits the bound and ends the run.
        assert!(
            log.contains("w19 bound: triple past reset door"),
            "w19 bound line gone"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("two PAE-active entries occur per boot"),
            "F1: doc still claims two PAE-active entries per boot"
        );
        // The corrected doc counts one per boot and names the
        // three-boot scope.
        assert!(
            doc.contains("one PAE-active entry") || doc.contains("One PAE-active"),
            "F1: doc lost the one-per-boot count"
        );
        assert!(
            doc.contains("three boots"),
            "F1: doc lost the three-boot scope"
        );
    }

    // === F-W20PS-REV-2 (n): rl=2 names both causes ===

    /// The rl assignment is re-parsed out of vmxrun.rs: the
    /// `else { rl = 2; }` arm records the PDPT read miss, and
    /// `rl = if wr.is_ok() { 1 } else { 2 };` records rl=2 when
    /// the chained vmwrite fails -- in which case an earlier
    /// field may already have been refreshed (a partial write),
    /// self-healing on the next entry because `sh != frv`
    /// re-triggers. The code comment and the doc must both name
    /// the vmwrite-failure cause.
    #[test]
    fn corr_rev2_rl2_names_both_causes() {
        let vmxrun = read_anchor(VMXRUN);
        // Re-derive the two rl=2 arms from the code itself.
        assert!(
            vmxrun.contains("rl = if wr.is_ok() { 1 } else { 2 };"),
            "the vmwrite-failure arm moved -- re-audit rl=2"
        );
        // The read-miss arm is the `} else { rl = 2; }` tail of
        // the same decision.
        let tail = &vmxrun[vmxrun.find("rl = if wr.is_ok()").unwrap()..];
        assert!(
            tail.contains("} else {\n") && tail.contains("rl = 2;"),
            "the read-miss else arm lost its rl = 2"
        );
        // The self-heal gate is verbatim.
        assert!(
            vmxrun.contains("if sh != frv {"),
            "the sh != frv re-trigger moved"
        );
        // The code comment now names the vmwrite-failure cause.
        assert!(
            vmxrun.contains("vmwrite failure") || vmxrun.contains("vmwrite fail"),
            "F2: rl legend still names read-miss only"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("vmwrite"),
            "F2: doc still names read-miss only"
        );
        // The partial-write possibility is named.
        assert!(
            doc.contains("partial"),
            "F2: doc never names the partial write"
        );
    }

    // === F-W20PS-REV-3 (n): reset-door chain retires ===

    /// The retirement is re-derived from the committed logs:
    /// the probe run's `w17r done` reads `reqs=2 ... commit=2
    /// ... gen=2` while the fixed run reads `reqs=0 ...
    /// commit=0` -- the door's triple stimulus was the defect's
    /// own symptom and disappears with the honest entry check.
    /// The doc must state the consequence.
    #[test]
    fn corr_rev3_reset_chain_retired() {
        let probe = read_anchor(PROBE_LOG);
        assert!(probe.contains("w17r done: reqs=2"), "probe reqs drifted");
        let fixed = read_anchor(CARRIER_LOG);
        assert!(
            fixed.contains("w17r done: reqs=0"),
            "fixed-run reqs census drifted"
        );
        assert!(fixed.contains("commit=0"), "fixed-run commit drifted");
        let doc = read_anchor(LANE_DOC);
        // The doc names the consequence explicitly.
        assert!(
            doc.contains("reqs=0"),
            "F3: doc never names the fixed-run reqs=0"
        );
        assert!(
            doc.contains("retires by design") || doc.contains("by design"),
            "F3: doc never states the retirement is by design"
        );
        // And explains why: the door's stimulus was the
        // defect's own symptom.
        assert!(
            doc.contains("symptom"),
            "F3: doc never explains the reqs=0 drop"
        );
    }

    // === defect pins + addendum ===

    /// Every `defect_*_w20ps_rev*` pin is present verbatim in
    /// the frozen review file, every finding id is named in
    /// the review doc, and the corrective addendum closes
    /// exactly the three findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w20ps_rev1_pae_entry_count",
            "defect_n_w20ps_rev2_rl2_names_both_causes",
            "defect_n_w20ps_rev3_reset_chain_retired",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        for n in 1..=3 {
            assert!(
                doc.contains(&format!("F-W20PS-REV-{n}")),
                "finding F-W20PS-REV-{n} absent from the review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "addendum must close exactly the three findings"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits +
    /// corr doc + sidecar + .gitignore negation all present;
    /// US-ASCII on this file, the corr doc, the corrected impl
    /// doc, and the review addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w20-pdptr-shadow |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w20-pdptr-shadow |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w20_pdptr_shadow;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w20_pdptr_shadow;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w20_pdptr_shadow\""), "MODS admit");
        assert!(lib.contains("\"| corr-w20-pdptr-shadow |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=3 {
            assert!(
                corr.contains(&format!("F-W20PS-REV-{n}")),
                "corr doc missing F-W20PS-REV-{n}"
            );
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/corr-w20-pdptr-shadow/**/*.log"),
            "gitignore negation missing"
        );
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, LANE_DOC] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
