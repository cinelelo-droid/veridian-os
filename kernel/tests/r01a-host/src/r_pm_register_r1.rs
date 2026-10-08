//! Lane `corr/pm-register-r1` (r_pm_register_r1): corrective closing
//! `rev/pm-register-1`'s minor finding R-PMREG-1 against the merged
//! `diag/pm-register` evidence lane — `pm/src/pm_loader.rs`'s twin
//! bootstrap-untyped mint stayed `WRITE`-only under a
//! `grant_untyped: false` guard: an armed copy of D-PMREG-1 pinned
//! wrong-way by `pm_loader_minimal_root_narrowed`, so a spec flip
//! would have silently re-wedged a pm-spawned program the same way
//! pm itself was wedged.
//!
//!   * R-PMREG-1 closed: the twin mint is re-derived to `R|W|G` —
//!     the same `created_cap_rights` inheritance-ceiling reasoning as
//!     the init-side fix (the untyped's R/W/G bits intersect into
//!     every retyped child; SYS_RECV needs READ, IPC deposit and
//!     mint/copy sources need GRANT, SYS_RETYPE needs WRITE). The
//!     three wrong-direction pins are re-derived at the repaired
//!     truth (`r_least_privilege`, `r_rev_least_privilege`,
//!     `r_rev_pm_register_1`), all marked `Re-aim (pm-register-r1)`.
//!   * R-PMREG-2 disposed doc-only (accepted widening): G on the
//!     untyped makes the raw memory authority itself delegable
//!     (COPY/MINT source + IPC-transferable) — inherent under
//!     `created_cap_rights` absent a DERIVE bit.
//!   * R-PMREG-3 nits closed doc-only: `spawn_domain` →
//!     `spawn_driver_domain`, the sidecar flood figure now reads
//!     10,290,784, and the `W|X|V` shorthand carries the
//!     unconditional `REVOKE` note.
//!   * R-PMREG-4 disposed doc-only: the excerpt's unattributed
//!     `SYS_CNODE_COPY: invalid source capability pointer` /
//!     `[init-tx] cnode copy failed` lines are attributed to the
//!     bootcheck `init-tx` battery in DIAG-PM-REGISTER.md.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const LOADER: &str = "init/src/loader.rs";
    const PM_LOADER: &str = "pm/src/pm_loader.rs";
    const PM_DOOR: &str = "pm/src/spawn_door.rs";
    const DIAG_DOC: &str = "docs/audits/DIAG-PM-REGISTER.md";
    const REV_DOC: &str = "docs/audits/REV-PM-REGISTER-1.md";
    const DIAG_SIDECAR: &str = "kernel/logs/solo-integration/pm-register.cmd.txt";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/pm-register-r1.cmd.txt";

    /// The repaired mint: the exact `RW.0 | GRANT.0` literal with the
    /// provenance comment at the pm_loader `grant_untyped` arm, and
    /// the armed WRITE-only shape gone. The window spans the comment
    /// (the self-cnode WRITE literal sits 1082 chars back — outside).
    #[test]
    fn pm_loader_twin_mint_is_rwg() {
        let pm = read_anchor(PM_LOADER);
        let ut = pm
            .find("Failed to inject bootstrap Untyped")
            .expect("pm untyped arm gone");
        let w = &pm[ut - 900..ut];
        assert!(
            w.contains(
                "libveridian::types::CapRights::RW.0\n                | libveridian::types::CapRights::GRANT.0,"
            ),
            "pm_loader bootstrap mint drifted off R|W|G"
        );
        assert!(
            !w.contains("libveridian::types::CapRights::WRITE.0,"),
            "pm_loader bootstrap mint regressed to WRITE-only"
        );
        assert!(
            w.contains("Re-aim (pm-register-r1)"),
            "the R-PMREG-1 provenance comment is missing"
        );
        assert!(
            w.contains("SYS_RETYPE is the only verb"),
            "the verb-surface rationale was dropped"
        );
        // The guard and the dead-arm fact still hold: the only program
        // spec still carries grant_untyped: false.
        assert!(
            pm.contains("if spec.grant_untyped"),
            "pm_loader lost the grant_untyped guard"
        );
        let door = read_anchor(PM_DOOR);
        assert!(
            door.contains("grant_untyped: false,"),
            "a pm-spawned program now grants the untyped — re-audit"
        );
    }

    /// The twin is now literally the init-side fix: both bootstrap
    /// untyped mints carry the same R|W|G literal at the same arm.
    #[test]
    fn twin_mint_matches_init_side() {
        for f in [LOADER, PM_LOADER] {
            let src = read_anchor(f);
            let ut = src
                .find("Failed to inject bootstrap Untyped")
                .unwrap_or_else(|| panic!("{f}: untyped arm gone"));
            let w = &src[ut - 900..ut];
            assert!(
                w.contains(
                    "libveridian::types::CapRights::RW.0\n                | libveridian::types::CapRights::GRANT.0,"
                ),
                "{f}: bootstrap mint drifted off R|W|G"
            );
        }
    }

    /// Doc-only dispositions landed in DIAG-PM-REGISTER.md: the
    /// accepted-widening note (R-PMREG-2), the doc-precision fixes
    /// (R-PMREG-3), and the init-tx chatter attribution (R-PMREG-4).
    #[test]
    fn review_dispositions_recorded() {
        let doc = read_anchor(DIAG_DOC);
        for needle in [
            "R-PMREG-1",
            "R-PMREG-2",
            "R-PMREG-3",
            "R-PMREG-4",
            "spawn_driver_domain",
            "delegation",
            "init-tx",
        ] {
            assert!(
                doc.contains(needle),
                "DIAG-PM-REGISTER.md missing {needle:?}"
            );
        }
        assert!(
            !doc.contains("loader.rs` (`spawn_domain`"),
            "R-PMREG-3: site line still names `spawn_domain`"
        );
        // The pre-fix pm_loader claim is superseded — the twin mint
        // no longer "stays `WRITE`".
        assert!(
            !doc.contains("pm/src/pm_loader.rs`, slot 1 for spawned programs) stays `WRITE`"),
            "R-PMREG-1: the armed-WRITE claim stands uncorrected"
        );
        // R-PMREG-3 sidecar precision: the exact figure replaced the
        // rounded one in the pm-register sidecar narrative.
        let s = read_anchor(DIAG_SIDECAR);
        assert!(
            !s.contains("10.2M denied lines"),
            "R-PMREG-3: sidecar still rounds the flood figure"
        );
        // The review doc stands unchanged as the finding's record.
        assert!(
            repo_root().join(REV_DOC).exists(),
            "REV-PM-REGISTER-1.md missing"
        );
    }

    /// Every re-derived pin carries its `Re-aim (pm-register-r1)`
    /// provenance mark.
    #[test]
    fn reaim_marks_present() {
        for (f, needle) in [
            (PM_LOADER, "Re-aim (pm-register-r1)"),
            (
                "kernel/tests/r01a-host/src/r_least_privilege.rs",
                "Re-aim (pm-register-r1)",
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_least_privilege.rs",
                "Re-aim (pm-register-r1)",
            ),
            (
                "kernel/tests/r01a-host/src/r_rev_pm_register_1.rs",
                "Re-aim (pm-register-r1)",
            ),
            (
                "kernel/tests/r01a-host/src/r_audit_door2.rs",
                "Re-aim (pm-register-r1)",
            ),
            ("kernel/tests/r01a-host/src/lib.rs", "r_pm_register_r1"),
        ] {
            let src = read_anchor(f);
            assert!(src.contains(needle), "{f} missing `{needle}`");
        }
    }

    /// Deliverables: ledger row, sidecar, admit-table entries.
    #[test]
    fn deliverables_present() {
        let ledger = read_anchor(TRACK_U);
        assert!(
            ledger.contains("| pm-register-r1 |"),
            "TRACK-U ledger row missing"
        );
        let s = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(s.contains(needle), "sidecar missing `{needle}`");
        }
        assert!(
            successor_admits("pub mod r_pm_register_r1;"),
            "MODS missing"
        );
        assert!(successor_admits("| pm-register-r1 |"), "ROWS missing");
    }
}
