//! Lane `rev/pm-register-1` (r_rev_pm_register_1): hostile review of
//! the merged `diag/pm-register` evidence lane (squash `b28e4132`,
//! merge `d975be2b`, dedupe `0a38d615` on `hoplite/parion-f1e092d0`),
//! which closed the tcg-gate-r1 residual as TWO product defects —
//! D-PMREG-1: `spawn_driver_domain`'s grant_untyped bootstrap Untyped
//! minted WRITE-only while its R/W/G bits are the `created_cap_rights`
//! inheritance ceiling (pm's door EP landed W|X|V — SYS_RECV refused,
//! all 64 OP_REGISTER transfers denied); D-PMREG-2: pm's `retype_tcb`
//! passed `size_bits=0` where the kernel requires 11.
//!
//! Verdict SOUND — 0c/0M/1m/3n (`docs/audits/REV-PM-REGISTER-1.md`).
//! These pins bind the reviewed truth: the post-fix R|W|G mint with
//! the pre-fix WRITE-only shape absent; the three gate literals that
//! make each of R/W/G load-bearing (no tighter mint exists under the
//! current rights algebra); pm's named `TCB_SIZE_BITS` against BOTH
//! kernel-side constants at 11; the evidence file's wedge signature;
//! and this lane's open finding R-PMREG-1 — `pm_loader`'s twin mint
//! — re-derived at the repaired truth by `corr/pm-register-r1`
//! (Re-aim (pm-register-r1): the twin is now `R|W|G` under the same
//! `grant_untyped: false` guard — a spec flip can no longer re-wedge
//! a pm-spawned program the way pm itself was wedged).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const LOADER: &str = "init/src/loader.rs";
    const PM_LOADER: &str = "pm/src/pm_loader.rs";
    const PM_RT: &str = "pm/src/runtime.rs";
    const PM_DOOR: &str = "pm/src/spawn_door.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const SYSCALL_ABI: &str = "shared/src/syscall_abi.rs";
    const EVIDENCE: &str = "kernel/logs/solo-integration/pm-register.evidence.txt";
    const REV_DOC: &str = "docs/audits/REV-PM-REGISTER-1.md";
    const DIAG_DOC: &str = "docs/audits/DIAG-PM-REGISTER.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-pm-register-1.cmd.txt";

    /// Post-fix truth at the grant_untyped arm: the R|W|G literal is
    /// present AND the pre-fix WRITE-only mint shape is gone. Both
    /// needles flip on the pre-fix tree — WRITE.0 there, R|W|G absent.
    #[test]
    fn grant_untyped_mint_is_rwg_and_write_only_shape_absent() {
        let loader = read_anchor(LOADER);
        let ut = loader
            .find("Failed to inject bootstrap Untyped")
            .expect("domain untyped arm gone");
        let w = &loader[ut - 900..ut];
        assert!(
            w.contains(
                "libveridian::types::CapRights::RW.0\n                | libveridian::types::CapRights::GRANT.0,"
            ),
            "grant_untyped bootstrap mint drifted off R|W|G"
        );
        assert!(
            !w.contains("libveridian::types::CapRights::WRITE.0,"),
            "grant_untyped bootstrap mint regressed to WRITE-only"
        );
    }

    /// The minimality claim, bound at mechanism level: each of R/W/G on
    /// the bootstrap untyped is load-bearing — W gates SYS_RETYPE (the
    /// untyped's own verb), R gates SYS_RECV on retyped endpoints, G
    /// gates IPC cap transfer AND mint/copy sources. `created_cap_rights`
    /// intersects exactly {R,W,G} with the authority — REVOKE is
    /// unconditional, EXECUTE comes from the family mask. Any bit dropped
    /// re-breaks a different leg; there is no tighter correct mint.
    #[test]
    fn rwg_is_minimal_under_the_rights_algebra() {
        let caps = read_anchor(CAPABILITY);
        let f = caps
            .find("fn created_cap_rights")
            .expect("created_cap_rights gone");
        let w = &caps[f..f + 1200];
        // The intersected set is exactly {R,W,G} — nothing else follows
        // the authority.
        assert!(
            w.contains("CapRights::READ.0 | CapRights::WRITE.0 | CapRights::GRANT.0"),
            "created_cap_rights INTERSECTED set changed"
        );
        assert!(
            w.contains("CapRights::REVOKE"),
            "created_cap_rights lost the unconditional-REVOKE arm"
        );
        let sc = read_anchor(SYSCALL);
        // W: the untyped's only verb.
        assert!(
            sc.contains("lookup_typed_cptr(frame.rdi, CapType::Untyped, CapRights::WRITE)"),
            "SYS_RETYPE Untyped+WRITE gate gone"
        );
        // R: a retyped door EP can't serve SYS_RECV without it.
        assert!(
            sc.contains("lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::READ)"),
            "SYS_RECV Endpoint+READ gate gone"
        );
        let space = read_anchor(CAP_SPACE);
        // G: the transferred cap itself must carry GRANT — the door EP
        // IS the transferred object in OP_REGISTER, so a G-less ceiling
        // denies all 64 retries.
        assert!(
            space.contains("capability missing GRANT right for IPC transfer"),
            "IPC-deposit GRANT refusal gone"
        );
        // G: a retyped cnode can't be a mint/copy source without it.
        assert!(
            space.contains("source capability missing GRANT right"),
            "mint/copy source GRANT refusal gone"
        );
    }

    /// D-PMREG-2 stays fixed and non-magic: pm passes the shared
    /// `TCB_SIZE_BITS` (not a literal), and BOTH size constants — the
    /// kernel's private `TCB_OBJECT_SIZE_BITS` and the ABI's
    /// `TCB_SIZE_BITS` — sit at 11 so they can't silently drift apart.
    #[test]
    fn tcb_size_bits_is_named_and_dual_pinned() {
        let rt = read_anchor(PM_RT);
        let f = rt.find("fn retype_tcb").expect("pm retype_tcb gone");
        let w = &rt[f..f + 500];
        assert!(
            w.contains("TCB_SIZE_BITS as u64") && !w.contains("CAP_TYPE_TCB,\n            0,"),
            "pm retype_tcb regressed to a literal size_bits"
        );
        let space = read_anchor(CAP_SPACE);
        assert!(
            space.contains("const TCB_OBJECT_SIZE_BITS: u8 = 11"),
            "kernel TCB_OBJECT_SIZE_BITS drifted off 11"
        );
        let abi = read_anchor(SYSCALL_ABI);
        assert!(
            abi.contains("pub const TCB_SIZE_BITS: u8 = 11"),
            "shared TCB_SIZE_BITS drifted off 11"
        );
    }

    /// R-PMREG-1 — CLOSED by `corr/pm-register-r1` (Re-aim
    /// (pm-register-r1): defect pin re-derived at the repaired truth).
    /// pm_loader's twin bootstrap-untyped mint now carries `R|W|G` —
    /// the same `created_cap_rights` inheritance-ceiling fix D-PMREG-1
    /// landed in loader.rs — so a program spec flipping
    /// `grant_untyped: true` can no longer silently re-introduce the
    /// wedge. The pin asserts BOTH halves: the repaired `R|W|G` mint
    /// (WRITE-only shape gone) AND the `grant_untyped: false` guard
    /// still on the only program spec.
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
            "R-PMREG-1 shifted: pm_loader bootstrap mint drifted off R|W|G"
        );
        assert!(
            !w.contains("libveridian::types::CapRights::WRITE.0,"),
            "R-PMREG-1 regressed: pm_loader bootstrap mint is WRITE-only again"
        );
        assert!(
            pm.contains("if spec.grant_untyped"),
            "pm_loader lost the grant_untyped guard entirely"
        );
        let door = read_anchor(PM_DOOR);
        assert!(
            door.contains("grant_untyped: false,"),
            "R-PMREG-1 live: a pm-spawned program now grants the untyped"
        );
    }

    /// The committed pre-fix excerpt carries the wedge signature the
    /// diagnosis claims: GRANT-refusal spam cut at an explicit
    /// interleave marker, `serving unregistered`, the size_bits=11
    /// refusal, and the SYS_RECV flood tail — in that order.
    #[test]
    fn serial_evidence_carries_wedge_signature() {
        let ev = read_anchor(EVIDENCE);
        let mut pos = 0usize;
        for needle in [
            "[SYSCALL] SYS_CALL: capability missing GRANT right for IPC transfer",
            "----GRANT-REFUSAL-INTERLEAVE----",
            "[SPAWN] registry register failed; serving unregistered",
            "[SYSCALL] SYS_RETYPE: TCB retype expects size_bits=11",
            "[SYSCALL] SYS_RECV: capability rights check failed",
        ] {
            let at = ev[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("evidence lost {needle:?}"));
            pos += at + needle.len();
        }
    }

    /// Deliverables: review doc, diag doc, ledger row, sidecar, admits.
    #[test]
    fn deliverables_present() {
        let doc = read_anchor(REV_DOC);
        for needle in ["SOUND", "D-PMREG-1", "D-PMREG-2", "R-PMREG-1"] {
            assert!(
                doc.contains(needle),
                "REV-PM-REGISTER-1.md missing {needle:?}"
            );
        }
        assert!(
            repo_root().join(DIAG_DOC).exists(),
            "DIAG-PM-REGISTER.md missing"
        );
        let ledger = read_anchor(TRACK_U);
        assert!(
            ledger.contains("| rev-pm-register-1 |"),
            "TRACK-U row missing"
        );
        let s = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(s.contains(needle), "sidecar missing {needle}");
        }
        assert!(
            successor_admits("pub mod r_rev_pm_register_1;"),
            "MODS missing"
        );
        assert!(successor_admits("| rev-pm-register-1 |"), "ROWS missing");
    }
}
