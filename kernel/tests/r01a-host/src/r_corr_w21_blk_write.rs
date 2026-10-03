//! CORRECTIVE leg -- lane `corr-w21-blk-write` closing both
//! findings of the hostile review `rev-w21-blk-write`
//! (verdict SOUND -- 0c/0M/0m/2n, report
//! `kernel/logs/rev-w21-blk-write/REVIEW-W21-BLK-WRITE.md`).
//! The `defect_n_w21bw_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w21_blk_write.rs assert the
//! correct state and flip green on this tree with zero edits to
//! the review file and zero edits to the review doc's findings
//! (append-only corrective addendum). Both closures are
//! narration-only: one miscited roster window+endpoint in the
//! impl doc `docs/tracku/W21_BLK_WRITE.md`, one truncated
//! `preads` typo in the `| w21-blk-write |` TRACK-U row. Zero
//! `kernel/src`/`shared`/`vmm_smoke`/`init`/`tools` bytes.
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W21BW-REV-1 (n) -- the committed log's `/sys/block`
//!      roster is re-parsed line-by-line: it spans
//!      :47728..:55898 ending `blk=loop3`, `blk=vda` is
//!      second-to-last at :54874, and :55894 is a HYP VMCS
//!      line. The doc now cites the committed ordering.
//!  F-W21BW-REV-2 (n) -- the lane's TRACK-U row is re-read
//!      and the `baseline-preas` token is gone (spelled
//!      `baseline-preads`).
//!
//! Corr doc `docs/tracku/CORR_W21_BLK_WRITE.md`; sidecar
//! `kernel/logs/solo-integration/corr-w21-blk-write.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const CARRIER_LOG: &str =
        "kernel/logs/w21-blk-write/carrier-release.host-smp1-m768.log";
    const IMPL_DOC: &str = "docs/tracku/W21_BLK_WRITE.md";
    const REVIEW_DOC: &str =
        "kernel/logs/rev-w21-blk-write/REVIEW-W21-BLK-WRITE.md";
    const REV_PIN: &str =
        "kernel/tests/r01a-host/src/r_rev_w21_blk_write.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_W21_BLK_WRITE.md";
    const SIDECAR: &str =
        "kernel/logs/solo-integration/corr-w21-blk-write.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str =
        "kernel/tests/r01a-host/src/r_corr_w21_blk_write.rs";
    const MARK: &str = "corr (w21-blk-write";

    // === F-W21BW-REV-1 (n): roster window+endpoint corrected ===

    /// The ground truth is re-parsed off the committed carrier
    /// log, not literals: the `/sys/block` roster is every
    /// `w21 blkinit blk=` line, it runs :47728 (blk=loop1)
    /// through :55898 (blk=loop3), `blk=vda` is the
    /// second-to-last roster line at :54874, and :55894 is a
    /// `[HYP]` VMCS-controls line that is not in the roster at
    /// all. The doc must cite the committed window and
    /// endpoint -- the wrong `:55894` endpoint and the wrong
    /// `ends blk=vda` claim are both gone.
    #[test]
    fn corr_rev1_roster_window_corrected() {
        let log = read_anchor(CARRIER_LOG);
        let lines: Vec<&str> = log.lines().collect();
        let roster: Vec<(usize, &str)> = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.contains("w21 blkinit blk="))
            .map(|(i, l)| (i + 1, *l))
            .collect();
        let (first_ln, first) = roster.first().expect("a roster");
        let (last_ln, last) = roster.last().expect("a roster");
        assert_eq!(*first_ln, 47728, "roster start drifted");
        assert!(first.contains("blk=loop1"), "first roster entry");
        assert_eq!(*last_ln, 55898, "roster end drifted");
        assert!(last.contains("blk=loop3"), "last roster entry");
        // vda is in the roster, second-to-last at :54874.
        assert!(lines[54873].contains("blk=vda"), "vda at :54874");
        assert!(
            roster[roster.len() - 2].1.contains("blk=vda"),
            "vda is the second-to-last roster line"
        );
        // :55894 is a HYP VMCS-controls line, not a roster line.
        let l55894 = lines[55893];
        assert!(l55894.contains("[HYP]"), ":55894 not HYP");
        assert!(!l55894.contains("blk="), ":55894 is roster?");
        // Corrected state in the doc.
        let doc = read_anchor(IMPL_DOC);
        assert!(
            !doc.contains(":47728..:55894"),
            "F-W21BW-REV-1: doc still cites roster ending :55894"
        );
        assert!(
            !doc.contains("ends `blk=vda`"),
            "F-W21BW-REV-1: doc still claims roster ends blk=vda"
        );
        for needle in [":47728..:55898", "blk=loop3", ":54874"] {
            assert!(
                doc.contains(needle),
                "F-W21BW-REV-1: doc lost the corrected {needle}"
            );
        }
    }

    // === F-W21BW-REV-2 (n): TRACK-U preads spelled ===

    /// The `| w21-blk-write |` row is re-read off the ledger:
    /// the truncated `baseline-preas` token is gone and the
    /// intended `baseline-preads` spelling is what the row now
    /// carries. (The `| w21-blk-write-rev |` row keeps the
    /// token verbatim inside its own defect description --
    /// that is the frozen review row.)
    #[test]
    fn corr_rev2_tracku_preads_spelled() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w21-blk-write |"))
            .expect("w21-blk-write TRACK-U row missing");
        assert!(
            !row.contains("preas"),
            "F-W21BW-REV-2: row still carries `preas`"
        );
        assert!(
            row.contains("baseline-preads"),
            "F-W21BW-REV-2: row lost the preads spelling"
        );
    }

    // === defect pins + addendum ===

    /// Every `defect_n_w21bw_rev*` pin is present verbatim in
    /// the frozen review file, both finding ids are named in
    /// the review doc, and the corrective addendum closes
    /// exactly the two findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_n_w21bw_rev1_roster_endpoint",
            "defect_n_w21bw_rev2_tracku_preas",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        for n in 1..=2 {
            assert!(
                doc.contains(&format!("F-W21BW-REV-{n}")),
                "finding F-W21BW-REV-{n} absent from review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            2,
            "addendum must close exactly the two findings"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar + .gitignore negation all present;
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
            last_row.starts_with("| corr-w21-blk-write |")
                || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w21-blk-write |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w21_blk_write;"
                || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w21_blk_write;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w21_blk_write\""),
            "MODS admit"
        );
        assert!(
            lib.contains("\"| corr-w21-blk-write |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=2 {
            assert!(
                corr.contains(&format!("F-W21BW-REV-{n}")),
                "corr doc missing F-W21BW-REV-{n}"
            );
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore
                .contains("!kernel/logs/corr-w21-blk-write/**/*.log"),
            "gitignore negation missing"
        );
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, IMPL_DOC] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
