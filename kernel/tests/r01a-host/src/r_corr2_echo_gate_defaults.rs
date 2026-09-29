//! Corrective pins closing rev2/corr-echo-gate-defaults's sole finding
//! n-CEGD-1: r_echo_bounds.rs's two success-asserting verifier calls
//! (`--from-offset` only) still bound the mutable `envp-recover`
//! default — the m-EGC-1 hazard class surviving on the pin surface.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const ECHO_BOUNDS: &str = "kernel/tests/r01a-host/src/r_echo_bounds.rs";
    const SIDECAR: &str =
        "kernel/logs/solo-integration/corr2-echo-gate-defaults.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// n-CEGD-1 closure is load-bearing: both verifier calls now name
    /// `--stage envp-recover` explicitly — a future default drift can
    /// no longer silently weaken the bounds serial's asserted scope.
    #[test]
    fn n_cegd1_closure_is_load_bearing() {
        let src = read_anchor(ECHO_BOUNDS);
        assert!(src.contains("\"envp-recover\") // Re-aim (corr2-echo-gate-defaults)"));
        assert_eq!(
            src.matches(".arg(\"envp-recover\")").count(),
            2,
            "both verifier calls must name --stage envp-recover"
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
            last_row.starts_with("| corr2-echo-gate-defaults |") || successor_admits(last_row)
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr2_echo_gate_defaults\","));
        assert!(lib.contains("\"| corr2-echo-gate-defaults |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr2_echo_gate_defaults;" || successor_admits(last_mod)
        );
        assert!(successor_admits("pub mod r_corr2_echo_gate_defaults;"));
        assert!(successor_admits("| corr2-echo-gate-defaults |"));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr2/echo-gate-defaults-rev2", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(rows, 453 /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (w2-vcpu-sregs-72): +1 END row */ /* Re-aim (merge-w1-vmx-exec-kvm): +3 END rows */ /* Re-aim (merge-w1-reclaim-thread): +3 END rows */ /* Re-aim (merge-w1-linux-guest-kvm): +2 END rows */ /* Re-aim (corr2-echo-gate-defaults): +1 END row */, "TRACK-U row census drifted");
        assert_eq!(rows, 452 /* Re-aim (w2-sharedframe-d1): +1 END row */ /* Re-aim (merge-w1-vmx-exec-kvm): +3 END rows */ /* Re-aim (merge-w1-reclaim-thread): +3 END rows */ /* Re-aim (merge-w1-linux-guest-kvm): +2 END rows */ /* Re-aim (corr2-echo-gate-defaults): +1 END row */, "TRACK-U row census drifted");
    }
}
