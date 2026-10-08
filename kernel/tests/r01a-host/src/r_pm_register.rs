//! Lane `diag/pm-register` (r_pm_register): evidence lane closing the
//! tcg-gate-r1 residual — pm (+spawn) never registered within a 900s
//! TCG probe window while vfs/blk/console registered in ~2min, and the
//! wire could not separate TCG-depth slowness from a post-claim wedge
//! because pm's prints divert to the UART held ring once console
//! claims COM1. Diagnostic build (`uart_claim_poll` early `return`,
//! never committed) recovered pm's masked prints:
//!
//! ```text
//! [SPAWN] door thread armed
//! [SYSCALL] SYS_CALL: capability missing GRANT right for IPC transfer  ×64
//! [SPAWN] registry register failed; serving unregistered
//! [SYSCALL] SYS_RETYPE: TCB retype expects size_bits=11
//! [SYSCALL] SYS_RECV: capability rights check failed                   ×10M
//! ```
//!
//! Verdict: wedge, not slowness — TWO product defects, both fixed.
//!   D-PMREG-1 (critical): `spawn_domain`'s grant_untyped bootstrap
//!     Untyped was minted WRITE-only (least-privilege narrowing —
//!     "SYS_RETYPE is the only verb"), but the untyped's R/W/G bits
//!     are the `created_cap_rights` INHERITANCE CEILING for every
//!     object the domain retypes from it: pm's door Endpoint landed
//!     W|X|V — SYS_RECV refused (no READ) in the tight serve loop and
//!     the OP_REGISTER cap transfer refused (no GRANT) all 64 tries.
//!     The same ceiling silently denied bootcheck's self-retyped
//!     gauntlet EPs/notifs (sys_wait READ, ipc_receive READ, transfer
//!     GRANT). Re-derived to R|W|G — the untyped's own verb surface is
//!     still only SYS_RETYPE (WRITE-gated); X|V stay dropped.
//!   D-PMREG-2 (minor): pm's `retype_tcb` passed `size_bits=0`
//!     (kernel requires TCB_SIZE_BITS=11) — the door's tid-liveness
//!     probe TCB never armed.
//! Post-fix unclaimed TCG run: `[SPAWN] registered as pm`, `ps` probe
//! answered, no pm-attributable refusal lines. Doc:
//! `docs/audits/DIAG-PM-REGISTER.md`; re-aims marked
//! `Re-aim (pm-register)` (r_least_privilege mint pin, lib.rs cells).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const LOADER: &str = "init/src/loader.rs";
    const PM_RT: &str = "pm/src/runtime.rs";
    const PM_DOOR: &str = "pm/src/spawn_door.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const DOC: &str = "docs/audits/DIAG-PM-REGISTER.md";
    const GATE_DOC: &str = "docs/tracku/TCG-GATE.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/pm-register.cmd.txt";

    /// D-PMREG-1 fix pinned at the site: the grant_untyped bootstrap
    /// Untyped mint carries R|W|G — READ so self-retyped IPC objects
    /// can receive/wait, GRANT so they can transfer and source mints,
    /// WRITE for the untyped's own SYS_RETYPE verb. Fails on the
    /// pre-fix `CapRights::WRITE.0` literal.
    #[test]
    fn bootstrap_untyped_mint_is_rwg() {
        let loader = read_anchor(LOADER);
        let ut = loader
            .find("Failed to inject bootstrap Untyped")
            .expect("domain untyped arm gone");
        let w = &loader[ut - 900..ut];
        assert!(
            w.contains(
                "libveridian::types::CapRights::RW.0\n                | libveridian::types::CapRights::GRANT.0,"
            ),
            "grant_untyped bootstrap-untyped mint drifted off R|W|G"
        );
        assert!(
            w.contains("Re-aim (pm-register)"),
            "the inheritance-ceiling provenance comment is missing"
        );
        // The narrowing's premise stayed true and stays stated: the
        // untyped's own verb is still SYS_RETYPE (WRITE-gated) — the
        // R/G bits exist for created_cap_rights inheritance only.
        assert!(
            w.contains("SYS_RETYPE is the only verb"),
            "the verb-surface rationale was dropped"
        );
    }

    /// D-PMREG-1 mechanism pinned at the kernel: `created_cap_rights`
    /// intersects the authority's R/W/G into every retyped child —
    /// the untyped rights are an inheritance ceiling, not just the
    /// untyped's own verb mask. REVOKE follows the family mask alone;
    /// EXECUTE follows the family mask alone.
    #[test]
    fn created_cap_rights_inheritance_ceiling() {
        let caps = read_anchor(CAPABILITY);
        let f = caps
            .find("fn created_cap_rights")
            .expect("created_cap_rights gone");
        let w = &caps[f..f + 1200];
        for needle in [
            "CapRights::READ",
            "CapRights::WRITE",
            "CapRights::GRANT",
            "REVOKE",
        ] {
            assert!(w.contains(needle), "created_cap_rights lost {needle}");
        }
        // The verb gates that fired on the wire all exist and still
        // bind: SYS_RECV wants Endpoint READ; IPC cap transfer wants
        // GRANT on the resident cap; CNODE mint/copy sources want
        // GRANT.
        let sc = read_anchor(SYSCALL);
        assert!(
            sc.contains("lookup_typed_cptr(frame.rdi, CapType::Endpoint, CapRights::READ)"),
            "SYS_RECV Endpoint+READ gate gone"
        );
        let space = read_anchor(CAP_SPACE);
        assert!(
            space.contains("capability missing GRANT right for IPC transfer"),
            "IPC-deposit GRANT refusal string gone"
        );
        assert!(
            space.contains("TCB retype expects size_bits=11"),
            "TCB size_bits refusal string gone"
        );
    }

    /// D-PMREG-2 fix pinned: pm's retype_tcb passes the kernel's
    /// required object size (TCB_SIZE_BITS=11), same as init's twin.
    #[test]
    fn pm_retype_tcb_size_bits() {
        let rt = read_anchor(PM_RT);
        let f = rt.find("fn retype_tcb").expect("pm retype_tcb gone");
        let w = &rt[f..f + 500];
        assert!(
            w.contains("CAP_TYPE_TCB") && w.contains("TCB_SIZE_BITS as u64"),
            "pm retype_tcb no longer passes TCB_SIZE_BITS"
        );
        assert!(
            rt.contains("use veridian_shared::syscall_abi::*;"),
            "pm runtime lost the syscall_abi glob (TCB_SIZE_BITS home)"
        );
    }

    /// pm's registration path is intact end-to-end: door EP retype,
    /// armed marker, OP_REGISTER retry loop on the registry endpoint,
    /// both verdict prints, the probe-TCB arm, and the serve loop.
    /// These are the markers the unclaimed diagnostic run showed.
    #[test]
    fn pm_register_path_markers() {
        let door = read_anchor(PM_DOOR);
        for needle in [
            "SPAWN_DOOR_EP_SLOT",
            "[SPAWN] door thread armed",
            "registered as pm",
            "serving unregistered",
            // Re-aim (corr-probe-death-siblings): the probe retype is
            // retired — SPAWN_DOOR_PROBE_TCB_SLOT stays reserved in
            // spawn_pool; the door no longer arms it.
            "PM_REGISTRY_ENDPOINT_SLOT",
        ] {
            assert!(door.contains(needle), "pm door lost {needle:?}");
        }
    }

    /// TCG-GATE.md's residual flag is resolved by this lane: the doc
    /// names the wedge mechanism and points at this audit. Asserts the
    /// resolution text exists (appended; the original residual wording
    /// stays pinned by r_tcg_gate_r1).
    #[test]
    fn tcg_gate_residual_resolved() {
        let doc = read_anchor(GATE_DOC);
        assert!(
            doc.contains("pm-register") && doc.contains("DIAG-PM-REGISTER.md"),
            "TCG-GATE.md does not carry the pm-register resolution"
        );
    }

    /// Deliverables present: doc + ledger row + sidecar + admit-table.
    #[test]
    fn deliverables_present() {
        assert!(
            repo_root().join(DOC).exists(),
            "DIAG-PM-REGISTER.md missing"
        );
        let doc = read_anchor(DOC);
        for needle in [
            "D-PMREG-1",
            "D-PMREG-2",
            "created_cap_rights",
            "held ring",
            "TCB_SIZE_BITS",
        ] {
            assert!(
                doc.contains(needle),
                "DIAG-PM-REGISTER.md missing {needle:?}"
            );
        }
        let ledger = read_anchor(TRACK_U);
        assert!(ledger.contains("| pm-register |"), "TRACK-U row missing");
        let s = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(s.contains(needle), "sidecar missing {needle}");
        }
        assert!(successor_admits("pub mod r_pm_register;"), "MODS missing");
        assert!(successor_admits("| pm-register |"), "ROWS missing");
    }
}
