//! Corrective pins closing rev/corr-echo-verifier-nits's four nits:
//! n-CVN1-1 merge-order radius disclosed, n-CVN1-2 sidecar TIMESTAMP
//! no longer post-dates its commit, n-CVN1-3 sidecar BASE resolves in
//! the repo, n-CVN1-4 the r1 sidecar's over-claim is scoped to the
//! post-bound region like the ledger row it mirrors.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const CORR_SIDECAR: &str = "kernel/logs/solo-integration/corr-echo-verifier-nits.cmd.txt";
    const R1_SIDECAR: &str = "kernel/logs/solo-integration/echo-readback-r1.cmd.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-bookkeeping-nits.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// n-CVN1-1/2/3/4 fixed shapes are load-bearing: the merge-order
    /// radius is disclosed on the record, TIMESTAMP precedes its own
    /// commit, BASE resolves to a real commit, and the r1 prose matches
    /// the scoped region.
    #[test]
    fn cvn1_fixes_are_load_bearing() {
        let corr = read_anchor(CORR_SIDECAR);
        assert!(
            corr.contains("MERGE-ORDER"),
            "merge-order radius undisclosed (n-CVN1-1)"
        );
        assert!(
            corr.contains("whichever lands second must re-aim"),
            "merge-order consequence unstated (n-CVN1-1)"
        );
        let timestamp = corr
            .lines()
            .find_map(|line| line.strip_prefix("TIMESTAMP: "))
            .expect("sidecar TIMESTAMP");
        assert_eq!(
            timestamp, "2026-09-28T15:44:00Z",
            "TIMESTAMP must precede the commit that carries it (n-CVN1-2)"
        );
        let base = corr
            .lines()
            .find_map(|line| line.strip_prefix("BASE: "))
            .expect("sidecar BASE");
        let sha = base.split_whitespace().next().expect("BASE sha");
        let resolves = Command::new("git")
            .args(["cat-file", "-t"])
            .arg(sha)
            .current_dir(repo_root())
            .output()
            .expect("git cat-file");
        assert!(
            resolves.status.success() && String::from_utf8_lossy(&resolves.stdout).trim() == "commit",
            "sidecar BASE {sha} unresolvable (n-CVN1-3)"
        );
        let r1 = read_anchor(R1_SIDECAR);
        assert!(
            !r1.contains("anywhere in the capture"),
            "r1 sidecar over-claim survives (n-CVN1-4)"
        );
        assert!(
            r1.contains("anywhere after the bound echo"),
            "r1 sidecar scoped prose absent (n-CVN1-4)"
        );
    }

    /// The defect repros stay rejected: a TIMESTAMP post-dating the
    /// recorded commit and an unresolvable BASE both fail the check.
    #[test]
    fn cvn1_defect_repros_rejected() {
        let corr = read_anchor(CORR_SIDECAR);
        assert!(
            !corr.contains("TIMESTAMP: 2026-09-28T15:50:00Z"),
            "post-dated TIMESTAMP back"
        );
        assert!(
            !corr.contains("a8618c91e92258d8e09a2d49ad3bb1dc11d4f5c7"),
            "unresolvable BASE back"
        );
    }

    /// Lane bookkeeping: END ledger row, sidecar fields, lib.rs
    /// admissions, census re-aim.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(row.starts_with("| corr-bookkeeping-nits |") || successor_admits(row));
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_bookkeeping_nits\","));
        assert!(lib.contains("\"| corr-bookkeeping-nits |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_corr_bookkeeping_nits;" || successor_admits(last_mod));
        assert!(successor_admits("pub mod r_corr_bookkeeping_nits;"));
        assert!(successor_admits("| corr-bookkeeping-nits |"));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/bookkeeping-nits", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(rows, 440, /* Re-aim (rev2-corr-bookkeeping-nits): +1 END row */ "TRACK-U row census drifted");
    }
}
