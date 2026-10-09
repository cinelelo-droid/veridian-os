//! w25-heal-ambient20 -- mass-heal lane bookkeeping pin.
//!
//! Heals the 20 ambient-red rows in the `## Post-census
//! addendum -- corr-wave-25 merged tip` table of
//! `docs/tracku/AMBIENT_RED.md` at wave1/integration tip
//! `0e07b96d4`: 17 `verbatim-admit-drift` `corr_scope_*`
//! guards re-scoped from the live `merge_base()..HEAD` window
//! to each corr lane's frozen `BASE..LANE_HEAD` window (the
//! `const LANE_HEAD` precedent), 1 `merge-base-drift` record
//! re-anchored to the merged tip, and 2 `ledger-count`
//! pair-adjacency censuses re-derived (impl < rev < corr).
//! Test-file-only heals; every healed pin carries an inline
//! `healed by w25-heal-ambient20` disclosure and per-row
//! outcomes live in `HEAL_AMBIENT20_LOG.md`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const LOG_DOC: &str = "docs/tracku/HEAL_AMBIENT20_LOG.md";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_heal_ambient20.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-heal-ambient20.cmd.txt";

    /// The 20 healed pins, named `module::test` as the addendum
    /// table lists them -- every one is `healed-green` in the
    /// heal log.
    const HEALED: &[&str] = &[
        "r_corr_w25_blk_write_path::tests::corr_scope_zero_production_bytes",
        "r_corr_w25_dns_resolve::tests::corr_scope_records_and_declared_surfaces_only",
        "r_corr_w25_eventfd::tests::corr_scope_record_surfaces_only",
        "r_corr_w25_exit_freeze::tests::corr_scope_zero_production_bytes",
        "r_corr_w25_fifo_pipe::tests::corr_scope_record_surfaces_only",
        "r_corr_w25_fileio_persist::tests::corr_scope_record_surfaces_only",
        "r_corr_w25_futex::tests::corr_scope_declared_surfaces",
        "r_corr_w25_ipv6::tests::corr_scope_declared_surfaces",
        "r_corr_w25_madvise::tests::corr_scope_record_surfaces_only",
        "r_corr_w25_pidfd::tests::corr_scope_declared_surfaces",
        "r_corr_w25_rtc_wallclock::tests::corr_scope_zero_production_bytes",
        "r_corr_w25_sched::tests::corr_scope_zero_production_bytes",
        "r_corr_w25_scm_rights::tests::corr_scope_record_surfaces_only",
        "r_corr_w25_signalfd::tests::corr_scope_record_surfaces_only",
        "r_corr_w25_splice::tests::corr_scope_record_surfaces_only",
        "r_corr_w25_sysv_msq::tests::corr_scope_record_surfaces_only",
        "r_corr_w25_sysv_shm::tests::corr_scope_record_surfaces_only",
        "r_corr_w25_fix_vspace_ucv::tests::corr_window_identity",
        "r_corr_w25_itimer::tests::corr_bookkeeping",
        "r_corr_w25_sendfile::tests::corr_bookkeeping",
    ];

    #[test]
    fn heal_log_covers_the_catalog() {
        let t = read_anchor(LOG_DOC);
        assert!(t.is_ascii(), "heal log not US-ASCII");
        assert_eq!(HEALED.len(), 20);
        for pin in HEALED {
            assert!(t.contains(pin), "healed pin {pin} absent from the heal log");
        }
        // No deferred rows: every frozen window contained only
        // the lane's own bytes.
        assert!(
            !t.contains("| deferred:"),
            "heal log carries a deferred row"
        );
    }

    #[test]
    fn touched_files_are_test_surface_only() {
        // Every healed needle lands inside an r_*.rs file under
        // kernel/tests/r01a-host/src -- zero production bytes.
        let t = read_anchor(LOG_DOC);
        for l in t.lines().filter(|l| l.contains("| healed-green")) {
            let f = l.split('|').nth(2).unwrap().trim();
            assert!(
                f.starts_with("kernel/tests/r01a-host/src/r_") && f.ends_with(".rs"),
                "healed file {f} outside the r_*.rs test surface"
            );
        }
    }

    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        let last = tracker.lines().rfind(|l| l.starts_with("| ")).unwrap();
        assert!(
            last.starts_with("| w25-heal-ambient20 |") || crate::successor_admits(last),
            "END row does not admit this lane"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("pub mod r_w25_heal_ambient20;"),
            "END decl absent"
        );
        assert!(
            lib.contains("\"r_w25_heal_ambient20\""),
            "MODS admit absent"
        );
        assert!(
            lib.contains("\"| w25-heal-ambient20 |\""),
            "ROWS admit absent"
        );
        let gi = read_anchor(".gitignore");
        assert!(
            gi.contains("w25-heal-ambient20"),
            "gitignore negations absent"
        );
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(anchor_path(SELF_RS).is_file());
        assert!(read_anchor(SELF_RS).is_ascii());
    }
}
