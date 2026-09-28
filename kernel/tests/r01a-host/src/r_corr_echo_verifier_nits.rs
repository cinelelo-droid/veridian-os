#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    /// The three fixes the rev/echo-readback-r1 review pinned
    /// expected-red: the offset is mandatory on both surfaces (no
    /// default anywhere), the mid-line straddle binding is disclosed
    /// at the mechanism, and the ledger row's uniqueness claim is
    /// scoped to the post-bound region.
    #[test]
    fn n_err1_fixes_are_load_bearing() {
        let verifier = read_anchor("tools/verify-echo-readback.py");
        // n-ERR1-1: no default offset on the Python signature and no
        // defaulting CLI flag — every caller names its offset.
        assert!(!verifier.contains("from_offset: int = 0"));
        assert!(!verifier.contains("from_offset: int ="));
        assert!(verifier.contains("--from-offset\", type=int, required=True"));
        // n-ERR1-2: the straddle binding is disclosed at the line
        // computation, not just in a review appendix.
        assert!(
            verifier.contains("from_offset may straddle mid-line"),
            "straddle binding must be disclosed next to first_line"
        );
        // n-ERR1-3: the ledger row claims post-bound scope only.
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| echo-readback-r1 |"))
            .expect("lane row");
        assert!(!own_row.contains("anywhere in the capture"));
        assert!(own_row.contains("anywhere after the bound echo"));
        let fixtures = Command::new("python3")
            .arg(repo_root().join("tools/test-verify-echo-readback.py"))
            .output()
            .expect("verifier fixtures");
        assert!(
            fixtures.status.success(),
            "{}",
            String::from_utf8_lossy(&fixtures.stderr)
        );
    }

    /// The review's defect pins must now be green end to end: the
    /// committed r1 serial still re-verifies at its recorded offset,
    /// the offsetless CLI surface is closed, and lane bookkeeping
    /// holds.
    #[test]
    fn evidence_and_bookkeeping() {
        // An offsetless call now fails closed at argparse.
        let serial = repo_root()
            .join("kernel/logs/solo-integration/echo-readback-r1.serial.log");
        let refused = Command::new("python3")
            .arg(repo_root().join("tools/verify-echo-readback.py"))
            .arg(&serial)
            .output()
            .expect("offsetless verifier call");
        assert!(!refused.status.success());
        // The recorded offset still verifies the committed serial.
        let bound = Command::new("python3")
            .arg(repo_root().join("tools/verify-echo-readback.py"))
            .arg(&serial)
            .arg("--from-offset")
            .arg("34041")
            .output()
            .expect("offset-bound verifier call");
        assert!(
            bound.status.success(),
            "{}",
            String::from_utf8_lossy(&bound.stdout)
        );
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        let row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(row.starts_with("| corr-echo-verifier-nits |") || successor_admits(row));
        assert_eq!(
            ledger.lines().filter(|line| line.starts_with("| ")).count(),
            440 /* Re-aim (corr2-bookkeeping-nits): -> 440 — +1 END row */ // Re-aim (rev2-corr-bookkeeping-nits): +1 END row
        );
        assert!(successor_admits("pub mod r_corr_echo_verifier_nits;"));
        assert!(successor_admits("| corr-echo-verifier-nits |"));
    }
}
