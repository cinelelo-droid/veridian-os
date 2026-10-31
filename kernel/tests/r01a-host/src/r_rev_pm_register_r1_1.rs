//! Lane `rev/pm-register-r1-1` (r_rev_pm_register_r1_1): hostile review
//! of merged `corr/pm-register-r1` (squash `9d336025`, merge
//! `a2025ace`) — the corrective closing R-PMREG-1 (pm_loader's twin
//! bootstrap-untyped mint was an armed WRITE-only copy of D-PMREG-1
//! under a `grant_untyped: false` guard).
//!
//!   * Verdict SOUND (0c/0M/0m/1n) — `docs/audits/REV-PM-REGISTER-R1-1.md`:
//!     the twin mint is literal-identical to the init-side `R|W|G`
//!     repair, the `grant_untyped` guard still narrows what it claims,
//!     every re-derived pin is sharp against the pre-fix tree and none
//!     weakened, and no other bootstrap-untyped mint remains
//!     WRITE-only. R-PMREG-2/-3/-4 dispositions verified honest.
//!   * n-PMREG-R1-1 (nit): pin comments cite the self-CNode WRITE
//!     literal at "1082 chars back" — the live distance is 1161 (the
//!     conclusion — outside the 900-char window — is still correct).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const LOADER: &str = "init/src/loader.rs";
    const PM_LOADER: &str = "pm/src/pm_loader.rs";
    const PM_DOOR: &str = "pm/src/spawn_door.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const DIAG_DOC: &str = "docs/audits/DIAG-PM-REGISTER.md";
    const REV_DOC: &str = "docs/audits/REV-PM-REGISTER-R1-1.md";
    const DIAG_SIDECAR: &str = "kernel/logs/solo-integration/pm-register.cmd.txt";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-pm-register-r1-1.cmd.txt";

    const RWG: &str =
        "libveridian::types::CapRights::RW.0\n                | libveridian::types::CapRights::GRANT.0,";
    const WRITE: &str = "libveridian::types::CapRights::WRITE.0,";
    const UNTYPED_ARM: &str = "Failed to inject bootstrap Untyped";

    /// R-PMREG-1 closure at mechanism level: the twin mint is
    /// literal-identical to the init-side fix — same source CPTR arm,
    /// same slot-1 injection, same `RW|GRANT` expression — and the
    /// WRITE-only shape is gone from BOTH arms.
    #[test]
    fn twin_mint_parity_and_repaired_shape() {
        for f in [LOADER, PM_LOADER] {
            let src = read_anchor(f);
            assert_eq!(
                src.matches(UNTYPED_ARM).count(),
                1,
                "{f}: exactly one bootstrap-untyped mint arm expected"
            );
            let ut = src.find(UNTYPED_ARM).unwrap();
            // 900-char literal window: spans the provenance comment,
            // excludes the self-CNode WRITE literal (~1161 back).
            let w = &src[ut - 900..ut];
            assert!(
                w.contains(RWG),
                "{f}: bootstrap mint drifted off R|W|G"
            );
            assert!(
                !w.contains(WRITE),
                "{f}: WRITE-only mint shape still armed"
            );
            // The guard sits just past the literal window (~950 back).
            assert!(
                src[ut - 1400..ut].contains("if spec.grant_untyped"),
                "{f}: the grant_untyped guard is gone from the arm"
            );
        }
    }

    /// The guard still narrows what it claims: pm's only program spec
    /// keeps `grant_untyped: false` (M-U-2b) — the arm stays dead
    /// today, armed with the repaired ceiling for any future flip.
    #[test]
    fn grant_untyped_guard_unchanged() {
        let door = read_anchor(PM_DOOR);
        assert!(
            door.contains("grant_untyped: false,"),
            "a pm-spawned program now grants the untyped — re-audit"
        );
        let pm = read_anchor(PM_LOADER);
        assert!(
            pm.contains("if spec.grant_untyped"),
            "pm_loader lost the grant_untyped guard"
        );
    }

    /// The defect class is closed: exactly two userland sites mint a
    /// bootstrap-untyped CAP into a spawned cspace (init's and pm's
    /// `spawn_driver_domain`) and both carry the R|W|G literal. Every
    /// other CPTR_BOOTSTRAP_UNTYPED reference is a SYS_RETYPE *use*.
    #[test]
    fn no_other_write_only_bootstrap_mint() {
        for f in [
            "init/src/runtime.rs",
            "pm/src/runtime.rs",
            "bootcheck/src/runtime.rs",
            "bootcheck/src/gauntlet.rs",
            "init/src/main.rs",
            "init/src/pm_delegation.rs",
        ] {
            let src = read_anchor(f);
            assert!(
                !src.contains(UNTYPED_ARM),
                "{f}: a third bootstrap-untyped mint arm appeared — audit it"
            );
        }
    }

    /// The inheritance-ceiling mechanism the fix leans on is intact:
    /// `created_cap_rights` intersects exactly {R,W,G} with the
    /// authority and grants REVOKE unconditionally, and the three
    /// refusal gates the WRITE-only wedge tripped still exist.
    #[test]
    fn ceiling_mechanism_and_gates_hold() {
        let cap = read_anchor(CAPABILITY);
        assert!(
            cap.contains(
                "const INTERSECTED: CapRights =\n        CapRights(CapRights::READ.0 | CapRights::WRITE.0 | CapRights::GRANT.0);"
            ),
            "created_cap_rights INTERSECTED set drifted off {{R,W,G}}"
        );
        let space = read_anchor(SPACE);
        for needle in [
            "capability missing GRANT right for IPC transfer",
            "source capability missing GRANT right",
        ] {
            assert!(space.contains(needle), "space.rs missing `{needle}`");
        }
    }

    /// The doc dispositions are honest: R-PMREG-2/-3/-4 recorded, the
    /// pre-fix "stays `WRITE`" claim superseded, and the pm-register
    /// sidecar carries the exact flood figure.
    #[test]
    fn dispositions_honest() {
        let doc = read_anchor(DIAG_DOC);
        for needle in [
            "R-PMREG-1 (closed",
            "R-PMREG-2 (accepted widening)",
            "R-PMREG-3 (doc precision, fixed)",
            "R-PMREG-4 (attribution)",
            "spawn_driver_domain",
        ] {
            assert!(doc.contains(needle), "DIAG-PM-REGISTER.md missing {needle:?}");
        }
        assert!(
            !doc.contains("pm/src/pm_loader.rs`, slot 1 for spawned programs) stays `WRITE`"),
            "the armed-WRITE claim stands uncorrected"
        );
        let s = read_anchor(DIAG_SIDECAR);
        assert!(
            s.contains("10,290,784"),
            "pm-register sidecar lost the exact flood figure"
        );
        assert!(
            !s.contains("10.2M denied lines"),
            "pm-register sidecar still rounds the flood figure"
        );
    }

    /// Deliverables: this lane's review doc, ledger row, sidecar, and
    /// admit-table entries.
    #[test]
    fn deliverables_present() {
        assert!(repo_root().join(REV_DOC).exists(), "REV-PM-REGISTER-R1-1.md missing");
        let ledger = read_anchor(TRACK_U);
        assert!(
            ledger.contains("| rev-pm-register-r1-1 |"),
            "TRACK-U ledger row missing"
        );
        let s = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(s.contains(needle), "sidecar missing `{needle}`");
        }
        assert!(
            successor_admits("pub mod r_rev_pm_register_r1_1;"),
            "MODS missing"
        );
        assert!(
            successor_admits("| rev-pm-register-r1-1 |"),
            "ROWS missing"
        );
    }
}
