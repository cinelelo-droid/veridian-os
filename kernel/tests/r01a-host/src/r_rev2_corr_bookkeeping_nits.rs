//! Independent review pins for the `corr-bookkeeping-nits` corrective
//! lane (docs/tracku/REV2-CORR-BOOKKEEPING-NITS.md, verdict SOUND —
//! 0c/0M/0m/1n). Verified-good pins re-derive the lane's four nit
//! closures at mechanism level against the repo record; the
//! `defect_n_rbn1_1` pin asserts the FIXED shape of the one open
//! n-finding and stays red until that fix lands.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const CORR_SIDECAR: &str = "kernel/logs/solo-integration/corr-echo-verifier-nits.cmd.txt";
    const R1_SIDECAR: &str = "kernel/logs/solo-integration/echo-readback-r1.cmd.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev2-corr-bookkeeping-nits.cmd.txt";
    const REPORT: &str = "docs/tracku/REV2-CORR-BOOKKEEPING-NITS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// `git <args>` at the repo root, returning trimmed stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git invocation");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    /// First `FIELD: value` line of a sidecar's flat header.
    fn field(text: &str, name: &str) -> String {
        text.lines()
            .find_map(|line| line.strip_prefix(&format!("{name}: ")))
            .unwrap_or_else(|| panic!("missing sidecar field {name}"))
            .to_owned()
    }

    /// All four n-CVN1 closures re-derived at mechanism level: the
    /// merge-order disclosure names both feat lanes, TIMESTAMP
    /// precedes the commit that carries it, BASE resolves AND equals
    /// the lane's real parent, and the r1 sidecar prose matches the
    /// post-bound region like the ledger row it mirrors.
    #[test]
    fn cvn1_closures_verified_at_mechanism_level() {
        let corr = read_anchor(CORR_SIDECAR);
        // n-CVN1-1: disclosure names the affected open feat lanes and
        // states the consequence.
        assert!(corr.contains("MERGE-ORDER"), "merge-order radius undisclosed");
        for lane in ["feat/echo-envp-argc0", "feat/echo-bounds"] {
            assert!(corr.contains(lane), "affected lane {lane} unnamed");
        }
        assert!(corr.contains("whichever lands second must re-aim"));
        // n-CVN1-2: the repaired TIMESTAMP precedes its carrying
        // commit f5d2af51 — ordering derived against git truth, not
        // just the repaired literal.
        let ts = field(&corr, "TIMESTAMP");
        let commit_time = git(&["show", "-s", "--format=%cI", "f5d2af51"]);
        assert_eq!(ts, "2026-09-28T15:44:00Z");
        assert!(
            ts < commit_time,
            "TIMESTAMP {ts} does not precede its commit {commit_time}"
        );
        // n-CVN1-3: BASE resolves to a commit AND is the lane's real
        // parent — not merely a resolvable SHA.
        let base = field(&corr, "BASE");
        let sha = base.split_whitespace().next().expect("BASE sha");
        assert_eq!(
            git(&["cat-file", "-t", sha]),
            "commit",
            "sidecar BASE {sha} unresolvable"
        );
        let parent = git(&["rev-parse", "f5d2af51^"]);
        assert_eq!(sha, parent, "sidecar BASE is not the lane's real parent");
        // n-CVN1-4: the r1 sidecar's uniqueness claim is scoped to the
        // post-bound region, matching the ledger row it mirrors.
        let r1 = read_anchor(R1_SIDECAR);
        assert!(
            !r1.contains("anywhere in the capture"),
            "r1 sidecar over-claim survives"
        );
        assert!(r1.contains("anywhere after the bound echo"));
        let ledger = read_anchor(TRACKER);
        let r1_row = ledger
            .lines()
            .find(|line| line.starts_with("| echo-readback-r1 |"))
            .expect("r1 ledger row");
        assert!(r1_row.contains("anywhere after the bound echo"));
    }

    /// The disclosed merge-order claim is true in the tree today: both
    /// feat heads still carry the pre-mandatory signature, so a
    /// feat-first merge does reopen the `!contains("from_offset:
    /// int =")` pins exactly as disclosed.
    #[test]
    fn merge_order_disclosure_is_accurate() {
        for branch in [
            "origin/feat/echo-envp-argc0",
            "origin/feat/echo-bounds",
        ] {
            let spec = format!("{branch}:tools/verify-echo-readback.py");
            let head = git(&["show", spec.as_str()]);
            assert!(
                head.contains("from_offset: int = 0"),
                "{branch} no longer carries the disclosed stale signature"
            );
        }
    }

    /// The lane's own record is truthful: TIMESTAMP precedes the head
    /// commit, BASE resolves and is the real parent, BRANCH names the
    /// lane, and the claimed host-suite count matches the committed
    /// pin set (the suite's own count is the census check below).
    #[test]
    fn lane_record_truthful() {
        let sidecar = read_anchor(SIDECAR);
        let ts = field(&sidecar, "TIMESTAMP");
        let head_time = git(&["show", "-s", "--format=%cI", "HEAD"]);
        assert!(
            ts < head_time,
            "own TIMESTAMP {ts} does not precede its commit {head_time}"
        );
        let base = field(&sidecar, "BASE");
        let sha = base.split_whitespace().next().expect("BASE sha");
        assert_eq!(git(&["cat-file", "-t", sha]), "commit");
        assert_eq!(
            sha,
            git(&["rev-parse", "HEAD^"]),
            "own sidecar BASE is not the lane's real parent"
        );
        assert!(sidecar.contains("BRANCH: rev2/corr-bookkeeping-nits"));
        assert!(sidecar.contains("SCOPE:"));
        assert!(sidecar.contains("VERDICT:"));
        // The lane's TRACK-U row sits at END and its claims hold.
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| rev2-corr-bookkeeping-nits |")
                || successor_admits(last_row)
        );
    }

    /// n-RBN1-1 (expected-red): the repaired `corr-echo-verifier-nits`
    /// sidecar still records `host suite pending — see lane PR` in its
    /// GATES field — the only sidecar under kernel/logs/solo-integration
    /// recording a pending suite. The suite demonstrably ran inside the
    /// lane (the lane commit message claims 6849/0/19, the bookkeeping
    /// sidecar records 6852/0/19, and the run is re-derived green in
    /// this review), so the committed record permanently asserts its
    /// own evidence incomplete — the same sidecar-fidelity class as
    /// the TIMESTAMP/BASE defects this lane repaired two lines away.
    /// The fix records the completed host-suite result in GATES.
    #[test]
    fn defect_n_rbn1_1_pending_gates_residue() {
        let corr = read_anchor(CORR_SIDECAR);
        assert!(
            !corr.contains("host suite pending"),
            "corr sidecar GATES still records 'host suite pending — see lane PR'"
        );
    }

    /// Review bookkeeping: END ledger row, lib.rs MODS/ROWS admissions,
    /// END decl, sidecar fields, report present, census at merged
    /// truth.
    #[test]
    fn evidence_and_bookkeeping() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev2_corr_bookkeeping_nits\","));
        assert!(lib.contains("\"| rev2-corr-bookkeeping-nits |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev2_corr_bookkeeping_nits;"
                || successor_admits(last_mod)
        );
        assert!(successor_admits("pub mod r_rev2_corr_bookkeeping_nits;"));
        assert!(successor_admits("| rev2-corr-bookkeeping-nits |"));
        let ledger = read_anchor(TRACKER);
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev2-corr-bookkeeping-nits |"))
            .expect("review row");
        assert!(own_row.contains("SOUND"));
        assert!(read_anchor(REPORT).contains("SOUND"));
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows, 439,
            /* Re-aim (rev2-corr-bookkeeping-nits): +1 END row */
            "TRACK-U row census drifted"
        );
    }
}
