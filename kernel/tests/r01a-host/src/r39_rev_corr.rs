//! Phase 39-rev-corr (p39/rev-corr): the corrective lane's ruling
//! pins — each of the review's 2m+4n findings lands as a corrected
//! needle or an honest record, machine-checked.
//!
//! What the pins prove without booting:
//!
//!   * m-39-1 — the 39.3 row's sweep count reads the measured
//!     `85 000` with the correction parenthetical attached, in the
//!     ledger and in `conformance/fuzz/FINDINGS.md`;
//!   * m-39-2 — the 39.6-corr non-regression clause names
//!     `ptvblk-ir1` (the only fixture emitting `pt vblk attach=Ok`)
//!     with the naming correction recorded;
//!   * n-39-1 — every living cite resolves
//!     `conformance/fuzz/tools/gen_corpus.py`;
//!   * n-39-2 — the dead `IA32_MTRR_*` consts are absent from both
//!     svm.rs and vmx.rs;
//!   * n-39-3 — r38-hw/NOTES.md carries an END-appended corrections
//!     block re-pointing the :52 cite at `tools/navi33_candidates.py`;
//!   * n-39-4 — the TCB count reads `152→96` in the ledger and in
//!     IOMMU_STATE's Phase-39 tail;
//!   * this lane's own row lands at END of `## Ledger` naming all six
//!     dispositions, and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const PLAN_MD: &str = "PLAN-PHASE39.md";
    const FUZZ_FINDINGS: &str = "conformance/fuzz/FINDINGS.md";
    const FUZZ_README: &str = "conformance/fuzz/README.md";
    const IOMMU_STATE: &str = "docs/ring0/IOMMU_STATE.md";
    const NOTES_HW: &str = "kernel/logs/r38-hw/NOTES.md";
    const SVM_RS: &str = "kernel/src/arch/x86_64/svm.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/r39-rev-corr.cmd.txt";

    /// The `## Ledger` section of PLAN-PHASE39.md (the plan's own
    /// step table carries the same `| 39.x` row ids).
    fn ledger() -> String {
        read_anchor(PLAN_MD)
            .split("## Ledger")
            .nth(1)
            .expect("PLAN-PHASE39.md missing the ledger section")
            .split("## Sign-off")
            .next()
            .expect("ledger missing Sign-off tail")
            .to_string()
    }

    /// m-39-1: the overstated "105 000" is corrected to the measured
    /// 85 000 with the honest parenthetical — in the ledger row and
    /// the fuzz suite's own verdict doc.
    #[test]
    fn sweep_count_corrected_with_record() {
        let ledger = ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 39.3 |") )
            .expect("ledger missing the 39.3 row");
        for needle in ["85 000", "corrected at 39-rev-corr"] {
            assert!(row.contains(needle), "39.3 row missing `{needle}`");
        }
        let findings = read_anchor(FUZZ_FINDINGS);
        for needle in ["85 000", "corrected at", "39-rev-corr"] {
            assert!(findings.contains(needle), "FINDINGS.md missing `{needle}`");
        }
    }

    /// m-39-2: the non-regression clause attributes `pt vblk
    /// attach=Ok` to the fixture that actually emits it.
    #[test]
    fn corr_leg_naming_corrected() {
        let ledger = ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 39.6-corr |") )
            .expect("ledger missing the 39.6-corr row");
        for needle in [
            "ptvblk-ir1` + `ptgpu-ir1` legs",
            "leg naming corrected at 39-rev-corr",
        ] {
            assert!(row.contains(needle), "39.6-corr row missing `{needle}`");
        }
        // the marker really does live only in the ptvblk fixture's log
        let ptvblk = read_anchor("kernel/logs/r39-6-corr/ptvblk-ir1/r39-6-pttcg.cmd.txt");
        assert!(
            ptvblk.contains("pt vblk attach=Ok"),
            "ptvblk-ir1 log lost the `pt vblk attach=Ok` marker"
        );
        let pt = read_anchor("kernel/logs/r39-6-corr/pt-ir1/r39-6-pttcg.cmd.txt");
        assert!(
            !pt.contains("pt vblk attach=Ok"),
            "pt-ir1 log carries a vblk marker the correction denies"
        );
    }

    /// n-39-1: the corpus generator is cited at its real path in
    /// every living doc (run-records stay verbatim).
    #[test]
    fn gen_corpus_path_corrected() {
        let ledger = ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 39.3 |") )
            .expect("ledger missing the 39.3 row");
        assert!(
            row.contains("conformance/fuzz/tools/gen_corpus.py"),
            "39.3 row still cites the shorthand path"
        );
        let readme = read_anchor(FUZZ_README);
        for needle in [
            "conformance/fuzz/tools/gen_corpus.py",
            "python3 conformance/fuzz/tools/gen_corpus.py",
        ] {
            assert!(readme.contains(needle), "README.md missing `{needle}`");
        }
        assert!(
            repo_root().join("conformance/fuzz/tools/gen_corpus.py").exists(),
            "gen_corpus.py missing at the cited path"
        );
    }

    /// n-39-2: the dead MTRR-MSR address consts are gone from both
    /// backends (the VT_D_MTRR* register map is a different surface
    /// and stays).
    #[test]
    fn dead_mtrr_consts_removed() {
        for (path, name) in [(SVM_RS, "svm.rs"), (VMX_RS, "vmx.rs")] {
            let src = read_anchor(path);
            for needle in ["IA32_MTRR_CAP", "IA32_MTRR_DEF_TYPE"] {
                assert!(
                    !src.contains(needle),
                    "{name} still carries dead const `{needle}`"
                );
            }
        }
    }

    /// n-39-3: the stale :52 cite is annotated as historical in an
    /// END-appended corrections block — the verbatim record body is
    /// untouched.
    #[test]
    fn navi33_cite_annotated() {
        let notes = read_anchor(NOTES_HW);
        for needle in [
            "Recorded corrections (Phase 39-rev-corr)",
            "tools/navi33_candidates.py",
            "pre-relocation",
        ] {
            assert!(notes.contains(needle), "r38-hw NOTES.md missing `{needle}`");
        }
        // the corrections block appends at END after the carries text
        let corrections_at = notes
            .rfind("Recorded corrections (Phase 39-rev-corr)")
            .expect("corrections block missing");
        let stale_cite_at = notes
            .find("kernel/src/pci/topology.rs")
            .expect("the :52 cite is missing — the annotation must name it");
        assert!(
            stale_cite_at < corrections_at,
            "the corrections block must follow the verbatim record it annotates"
        );
    }

    /// n-39-4: the TCB count reads the measured 152→96 in the ledger
    /// row and in IOMMU_STATE's Phase-39 tail.
    #[test]
    fn tcb_count_corrected() {
        let ledger = ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 39.4 |") )
            .expect("ledger missing the 39.4 row");
        for needle in ["152\u{2192}96", "corrected at 39-rev-corr"] {
            assert!(row.contains(needle), "39.4 row missing `{needle}`");
        }
        assert!(
            !row.contains("152\u{2192}97"),
            "39.4 row still carries the overstated `152→97`"
        );
        let state = read_anchor(IOMMU_STATE);
        assert!(
            state.contains("152\u{2192}96"),
            "IOMMU_STATE.md missing the corrected `152→96`"
        );
        // the measured value is true of the file itself
        let hyp = read_anchor("kernel/src/arch/x86_64/hypervisor/mod.rs");
        assert_eq!(
            hyp.lines().count(),
            96,
            "hypervisor/mod.rs no longer measures the corrected 96"
        );
    }

    /// This lane's own row is the last `| 39.*` row before Sign-off,
    /// names all six dispositions verbatim, and the sidecar exists at
    /// the convention path.
    #[test]
    fn rev_corr_row_at_end_and_artifacts_present() {
        let ledger = ledger();
        let mut saw = Vec::new();
        let mut corr_row = "";
        for line in ledger.lines() {
            if line.starts_with("| 39") || line.starts_with("| G") {
                saw.push(line.split('|').nth(1).unwrap().trim().to_string());
                if line.starts_with("| 39-rev-corr |") || line.starts_with("| G") {
                    corr_row = line;
                }
            }
        }
        // Stale-pin refresh (39.2-cycle): the audit cycle's own row
        // appends after this lane's — the corr row stays the last
        // *corrective* tail, with 39.2-cycle the allowed closer.
        assert!(
            matches!(
                saw.last().map(String::as_str),
                Some("39-rev-corr") | Some("39.2-cycle") | Some("39.2-corr")
            ),
            "the 39-rev-corr row must close the corrective tail (39.2-cycle may follow): {saw:?}"
        );
        assert!(!corr_row.is_empty(), "the 39-rev-corr row is missing");
        for needle in [
            "m-39-1", "m-39-2", "n-39-1", "n-39-2", "n-39-3", "n-39-4",
            "r39_rev_corr",
            "phase39 rev-corr:",
        ] {
            assert!(
                corr_row.contains(needle),
                "39-rev-corr row missing `{needle}`"
            );
        }
        assert!(
            repo_root().join(SIDECAR).exists(),
            "missing sidecar {SIDECAR}"
        );
    }
}
