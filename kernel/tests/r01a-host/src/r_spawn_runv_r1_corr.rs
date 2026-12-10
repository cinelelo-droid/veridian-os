//! Lane `corr/spawn-runv-r1` (r_spawn_runv_r1_corr): the corrective
//! closing REV-SPAWN-RUNV (`docs/audits/REV-SPAWN-RUNV.md`, verdict
//! REVISE — 0c/1M/2m/1n, merged at `ff205c3d`). Report of record for
//! the fix: `docs/tracku/SPAWN-RUNV-R1-CORR.md`.
//!
//!   * R-RUNV-1 (M) — foreign-sender stage lapse: the armed ArgStage
//!     is bound-epoch state, but its lapse lived OUTSIDE the sender
//!     scope — the pre-dispatch `op != SPAWN_OP_ARG → stage.lapse()`
//!     ran before the binding checks and the post-dispatch ERR lapse
//!     caught a foreign ARG's own `busy`, so any tid able to reach
//!     `pm` (a spawned program's lookup-scoped registry SEND is the
//!     weakest reach) aborted a bound holder's in-flight RUNV with an
//!     effect-free refusal. Fix (the Pull discipline applied to the
//!     push direction): the non-ARG lapse moved inside the
//!     bound-sender `else` arm, the post-dispatch ERR lapse is gated
//!     on an `owned_epoch` snapshot taken before dispatch, and every
//!     epoch end (dead-tid reclaim, HELLO bind, CLOSE) lapses the
//!     stage itself. Preserved verbatim: the owner's own bad frame
//!     still lapses, `revoke_deposits` still precedes dispatch, and
//!     the commit still re-enters RUN's leg.
//!   * R-RUNV-2 (m) — doc/wire drift: the wire's `argc < 1` →
//!     `malformed` ruling stands (POSIX argv[0]); the doc's
//!     zero-entry commit claim is removed.
//!   * R-RUNV-3 (m) — `decode_name` now enforces the post-NUL
//!     zero tail (`d3_wire_name_ok` parity): an interior-NUL name
//!     refuses instead of truncating. Shared decoder → RUN inherits.
//!   * R-RUNV-4 (n) — recorded deliberate: `argv[0]` is
//!     caller-authored execve-latitude (the door never corroborates
//!     it against the spawn name — a child must not self-identify
//!     from argv[0]) and an all-zero entry field decoding `Some(0)`
//!     is admissible (envp's `=`≥1 rule has no argv analog because
//!     argv carries free text, not `NAME=value`).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::spawn_contract as sc;
    use crate::successor_admits;

    const DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (pm-domain): init->pm move
    const DOC: &str = "docs/tracku/SPAWN-RUNV.md";
    const CORR_MD: &str = "docs/tracku/SPAWN-RUNV-R1-CORR.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/spawn-runv-r1-corr.cmd.txt";

    /// R-RUNV-1 — every `stage.lapse()` site is sender-scoped or an
    /// epoch end; none sits ahead of the binding checks. The lapse
    /// census is exact: seven sites, each named.
    #[test]
    fn stage_lapse_sites_all_sender_scoped() {
        let door = read_anchor(DOOR);
        // Zero stage mutations between the deposit revoke and the
        // dispatch match — a foreign frame is effect-free.
        let loop_top = door
            .find("revoke_deposits(&out);\n            let op = out.words[0];")
            .expect("loop-top revoke gone");
        let dispatch = door
            .find("let reply: u64 = match op {")
            .expect("dispatch match gone");
        assert_eq!(
            door[loop_top..dispatch].matches("stage.lapse()").count(),
            0,
            "stage.lapse() reachable before the sender check"
        );
        // The op_arg-internal pair (bound-sender arm only).
        assert!(door
            .contains("let malformed = |stage: &mut ArgStage| -> u64 {\n        stage.lapse();"));
        assert!(door.contains("stage.lapse(); // the stage is consumed — committed or refused"));
        // Re-aim (corr-probe-death-siblings): the dead-tid reclaim
        // epoch end is retired — the R|W|G probe could not prove a
        // foreign tid dead; its journal and lapse are gone. The
        // HELLO bind + CLOSE ends remain.
        assert!(
            door.contains("registry_probe_dead(bound_tid)"), /* Re-aim (lane14): F-E2E-SH-1 re-armed reclaim behind registry-proven-death oracle (spawn_door.rs:1102); absence pin superseded by positive gate pin */
            "dead-epoch reclaim lost its registry-proven-death gate"
        );
        assert_eq!(
            door.matches("pull.lapse();\n                            stage.lapse();")
                .count()
                + door
                    .matches("pull.lapse();\n                        stage.lapse();")
                    .count(),
            3, /* Re-aim (lane14): 2 -> 3, F-E2E-SH-1 reclaim epoch end lapses pull+stage too (spawn_door.rs:1133,1145,1163 pairs) */
            "HELLO bind + reclaim + CLOSE epoch ends must each lapse the stage"
        );
        // The mid-stage abandon lives inside the bound-sender arm.
        assert!(door.contains(
            "if op != sc::SPAWN_OP_ARG {\n                            stage.lapse();\n                        }"
        ));
        // The ERR lapse is owner-gated.
        assert!(door.contains("let owned_epoch = bound_tid != 0 && bound_tid == sender;"));
        assert!(door.contains(
            "if owned_epoch && reply & 0xffff_ffff == sc::SPAWN_OP_ERR {\n                stage.lapse();"
        ));
        // Exact census: the six sites named above and no more.
        // Re-aim (corr-probe-death-siblings): -1 — the dead-tid
        // reclaim epoch end (and its lapse) retired.
        assert_eq!(
            door.matches("stage.lapse()").count(),
            7, /* Re-aim (corr-probe-death-siblings): -1 — dead-tid reclaim lapse retired */ /* Re-aim (merge door-9): r1-corr's 8 lapse sites minus the duplicated non-ARG leg = 7 */ /* Re-aim (lane14): 6 -> 7, reclaim lapse restored by F-E2E-SH-1 re-arm (spawn_door.rs stage.lapse x7) */
            "stage.lapse() census drifted — audit every new site for sender scope"
        );
    }

    /// R-RUNV-1 preserved semantics: the OWNER's own refused frame
    /// still lapses the stage (ERR-on-owned-epoch), the bounds check
    /// still precedes arm-state writes, and the commit leg still
    /// re-enters RUN's `spawn_named`.
    #[test]
    fn owner_lapse_and_commit_leg_preserved() {
        let door = read_anchor(DOOR);
        // op_arg's malformed closure still lapses for the bound holder.
        assert!(door.contains(
            "stage.lapse();\n        sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED)"
        ));
        // Sender-binding refusal lattice precedes the op dispatch —
        // no-hello and busy arms still stand ahead of the bound else.
        let no_hello = door
            .find("sc::SPAWN_ERR_NO_HELLO")
            .expect("no-hello arm gone");
        let bound_ops = door
            .find("if op != sc::SPAWN_OP_ARG {")
            .expect("sender-scoped lapse gone");
        assert!(no_hello < bound_ops);
        // Commit re-enters RUN's leg verbatim.
        assert!(door.contains(
            "spawn_named(&stage.name[..stage.name_len], stage.name_len, Some(&stage.args), pool)"
        ));
        // Deposits still die before any dispatch.
        let revoke = door.find("revoke_deposits(&out);").expect("revoke gone");
        let dispatch = door
            .find("let reply: u64 = match op {")
            .expect("dispatch gone");
        assert!(revoke < dispatch);
    }

    /// R-RUNV-2 — doc and wire agree: `argc ≥ 1` is the ruling, the
    /// zero-entry commit claim is gone from the doc.
    #[test]
    fn doc_wire_agree_argc_floor() {
        let doc = read_anchor(DOC);
        assert!(!doc.contains("commits immediately at RUNV"));
        assert!(doc.contains("argc < 1") && doc.contains("malformed"));
        let door = read_anchor(DOOR);
        assert!(door.contains("argc < 1\n        || argc > sc::SPAWN_ARGV_MAX as u64"));
    }

    /// R-RUNV-3 — `decode_name` refuses an interior-NUL name (the
    /// `d3_wire_name_ok` dirty-tail rule on the identical 4-word
    /// field): shared by RUN and RUNV since both call it.
    #[test]
    fn decode_name_refuses_dirty_tail() {
        let door = read_anchor(DOOR);
        let start = door
            .find("fn decode_name(words: &[u64; 8], out: &mut [u8; 32]) -> Option<usize> {")
            .expect("decode_name gone");
        let end = door[start..]
            .find("\nfn ")
            .map(|i| start + i)
            .expect("decode_name has no following fn");
        let body = &door[start..end];
        assert!(body.contains("field[len..].iter().any(|&b| b != 0)"));
        // Both spawn legs run the same decoder — one fix, no fork.
        assert_eq!(door.matches("decode_name(").count(), 3); // def + RUN + RUNV // Re-aim (merge fix): stray op_run duplicate removed — 4 was the stray
    }

    /// R-RUNV-4 — recorded deliberate, not tightened: argv[0] is
    /// caller-authored (execve-latitude; a child must not
    /// self-identify from argv[0]) and an all-zero field still
    /// decodes `Some(0)` — envp's `=`≥1 rule has no argv analog.
    #[test]
    fn argv0_and_empty_entry_ruling_is_deliberate() {
        let door = read_anchor(DOOR);
        // argv[0] stays uncorroborated — comments only, never a check.
        assert_eq!(door.matches("argv[0]").count(), 2);
        let mut out = [0u8; sc::SPAWN_ARG_BYTES];
        assert_eq!(
            sc::spawn_entry_decode(&[0u64; sc::SPAWN_ARG_FIELD_WORDS], &mut out),
            Some(0)
        );
        // The ruling is written down.
        let corr = read_anchor(CORR_MD);
        assert!(corr.contains("argv[0]") && corr.contains("deliberate"));
    }

    /// Deliverables: the corr doc, the ledger END row, the sidecar
    /// with gate tails, and the lib.rs END decl.
    #[test]
    fn deliverables_present() {
        let corr = read_anchor(CORR_MD);
        for k in ["R-RUNV-1", "R-RUNV-2", "R-RUNV-3", "R-RUNV-4"] {
            assert!(corr.contains(k), "corr doc missing {k}");
        }
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| spawn-runv-r1-corr |") || successor_admits(last),
            "spawn-runv-r1-corr is not the ledger END row"
        );
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        assert!(anchor_path(SIDECAR).exists());
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_spawn_runv_r1_corr;").count(),
            1,
            "r_spawn_runv_r1_corr declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_spawn_runv_r1_corr;" || successor_admits(last_mod.trim()),
            "r_spawn_runv_r1_corr is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_spawn_runv_r1_corr"),
            "MODS missing r_spawn_runv_r1_corr"
        );
        assert!(
            successor_admits("| spawn-runv-r1-corr |"),
            "ROWS missing | spawn-runv-r1-corr |"
        );
    }
}
