//! Corrective pins closing rev2/corr-bookkeeping-nits's sole finding
//! n-RBN1-1 — a record-only lane: the repaired
//! corr-echo-verifier-nits.cmd.txt still recorded "host suite pending
//! — see lane PR" in its GATES field while the completed 6852/0/19
//! result existed. Fix: GATES field completion, no code change.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const CORR_SIDECAR: &str =
        "kernel/logs/solo-integration/corr-echo-verifier-nits.cmd.txt";
    const SIDECAR: &str =
        "kernel/logs/solo-integration/corr2-bookkeeping-nits.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// n-RBN1-1 closure is load-bearing: the record now carries the
    /// finished result and no residual pending marker.
    #[test]
    fn n_rbn1_1_closure_is_load_bearing() {
        let corr = read_anchor(CORR_SIDECAR);
        assert!(
            !corr.contains("host suite pending"),
            "corr sidecar GATES still records 'host suite pending — see lane PR'"
        );
        assert!(
            corr.contains("host suite 6852/0/19"),
            "completed result not recorded in the GATES field"
        );
    }

    /// Lane bookkeeping: END ledger row, MODS/ROWS/END lib.rs
    /// admissions, own sidecar fields, TRACK-U census.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| corr2-bookkeeping-nits |") || successor_admits(last_row)
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr2_bookkeeping_nits\","));
        assert!(lib.contains("\"| corr2-bookkeeping-nits |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr2_bookkeeping_nits;" || successor_admits(last_mod)
        );
        assert!(successor_admits("pub mod r_corr2_bookkeeping_nits;"));
        assert!(successor_admits("| corr2-bookkeeping-nits |"));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr2/bookkeeping-nits-rev2", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(rows, 440 /* Re-aim (corr2-bookkeeping-nits): +1 END row */, "TRACK-U row census drifted");
    }
}
