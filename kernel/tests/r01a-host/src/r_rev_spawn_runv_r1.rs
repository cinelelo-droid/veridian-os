//! Lane `rev/spawn-runv-r1` (r_rev_spawn_runv_r1): the independent
//! hostile RE-REVIEW of the merged spawn-runv-r1 corrective —
//! `corr/spawn-runv-r1` commit `6c311f5c`, merged at `66e50121`,
//! reviewed at `hoplite/parion-f1e092d0` tip `8a63ead1`. Report of
//! record: `docs/audits/REV-SPAWN-RUNV-R1.md`; verdict REVISE —
//! `1c/0M/1m/2n`; commit `spawn-runv-r1-rev: ×N`.
//!
//! The corrective's semantics verify clean on the tree's text: the
//! ArgStage lifecycle is bound to epoch/sender exactly as claimed
//! (`owned_epoch` snapshot before dispatch, non-ARG + ERR lapses
//! sender-scoped, every epoch end lapses the stage, foreign frames
//! are effect-free typed refusals with deposits revoked ahead of
//! dispatch), and the owner-ERR / commit-leg / preflight ordering is
//! preserved. The defect found is INTEGRATION, not logic:
//!
//!   * REV-RUNV-R1-1 (c) — the merged tree does not compile `init`:
//!     `fn program_preflight` (spawn_door.rs:534) never closes; the
//!     registry-lease merge `807036ff` spliced `notify_registry_exit`,
//!     `sweep_dead_domains`, and a dead duplicated `op_run` body inside
//!     it (a second `fn op_run` at :746 nests under `spawn_named`).
//!     `66e50121` propagated the break; the corr branch's own file was
//!     balanced. Pins below bind the corrupt shape so the repair flips
//!     them.
//!   * REV-RUNV-R1-2 (m) — the `decode_name(` census re-aim
//!     (`901e0bdb`) records "+1 registry-lease notify leg" — false:
//!     `notify_registry_exit` carries no `decode_name` call; the fourth
//!     occurrence is the dead duplicate's (`:606`). The pin locks the
//!     corrupt count in with wrong provenance.
//!   * REV-RUNV-R1-3 (n) — `lapse()` clears `armed` only; residue is
//!     unreachable and wholesale-overwritten on re-arm (Pull parity).
//!   * REV-RUNV-R1-4 (n, pre-existing) — `STATUS`'s `no-such-pid` ERR
//!     arm never lapses an armed pull: the stage got the post-dispatch
//!     ERR lapse the pull never had.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (pm-domain): init->pm move
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_spawn_runv_r1_corr.rs";
    const REPORT_MD: &str = "docs/audits/REV-SPAWN-RUNV-R1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/spawn-runv-r1-rev.cmd.txt";

    /// REV-RUNV-R1-1 (c) — the merged spawn_door.rs is structurally
    /// corrupt: `program_preflight`'s open body swallowed the
    /// registry-lease functions and a stale duplicated `op_run` that
    /// absorbed the preflight body. These pins bind the corrupt truth —
    /// the repair flips them.
    #[test]
    fn defect_door_preflight_unclosed_with_dead_dup() {
        let door = read_anchor(DOOR);
        // Re-aim (merge spawn-runv-r1-rev): R-RL-1/REV-RUNV-R1-1
        // repaired on base — bind the REPAIRED shape: notify/sweep are
        // top-level items before program_preflight, one `fn op_run`.
        // Re-aim (corr-probe-death-siblings): sweep_dead_domains is
        // retired — the R|W|G probe could not prove a foreign tid
        // dead; the ordering shrinks to notify < preflight <
        // spawn_named < op_run.
        let notify = door
            .find("fn notify_registry_exit(tid: u64)")
            .expect("notify_registry_exit gone");
        let preflight = door
            .find("fn program_preflight(name: &[u8], name_len: usize) -> Result<&'static [u8], u64> {")
            .expect("program_preflight gone");
        let spawn_named = door.find("fn spawn_named(").expect("spawn_named gone");
        let op_run = door
            .find("fn op_run(words: &[u64; 8], pool: &mut SpawnPool) -> u64 {")
            .expect("op_run gone");
        assert!(
            notify < preflight && preflight < spawn_named && spawn_named < op_run,
            "repaired ordering drifted — nothing nests inside program_preflight"
        );
        assert!(
            door[preflight..spawn_named].contains("Ok(program)"),
            "program_preflight's own body intact"
        );
        assert_eq!(
            door.matches("fn op_run(words: &[u64; 8], pool: &mut SpawnPool) -> u64 {")
                .count()
                .to_string(),
            crate::current_value("census:spawn_door_op_run_defs"), /* Re-aim (spawn-runv-r1-rev): corrupt-truth census via the central table */
            "op_run definition census drifted — repair or further corruption"
        );
    }

    /// REV-RUNV-R1-2 (m) — the `decode_name(` census's "+1" is NOT a
    /// registry-lease notify-leg call: `notify_registry_exit` has no
    /// `decode_name` invocation; the fourth textual occurrence lives in
    /// the dead `op_run` duplicate. The re-aim's provenance is false.
    #[test]
    fn defect_decode_name_census_provenance_is_false() {
        let door = read_anchor(DOOR);
        // Re-aim (merge spawn-runv-r1-rev): the fourth occurrence was
        // the dead dup — repaired truth is def + RUN + RUNV = 3, and
        // the corr file's misattributed note was corrected in place.
        assert_eq!(
            door.matches("decode_name(").count().to_string(),
            crate::current_value("census:spawn_door_decode_name_refs"), /* Re-aim (spawn-runv-r1-rev): corrupt-truth census via the central table */
            "decode_name census drifted"
        );
        // The notify leg calls no name decoder — it ships a bare tid.
        let notify = door
            .find("fn notify_registry_exit(tid: u64)")
            .expect("notify_registry_exit gone");
        // Re-aim (corr-probe-death-siblings): the sweep leg is
        // retired — the span now runs to program_preflight.
        let span_end = door
            .find("fn program_preflight(")
            .expect("program_preflight gone");
        assert!(
            !door[notify..span_end].contains("decode_name("),
            "notify leg gained a decode_name call"
        );
        // The corrected provenance note stands in the corr pin file.
        let corr = read_anchor(CORR_PINS);
        assert!(
            corr.contains("stray op_run duplicate removed"),
            "corrected re-aim note gone"
        );
    }

    /// Verified sound — the corrective's sender-scope discipline holds
    /// on the merged text: no stage mutation between the loop-top
    /// revoke and dispatch, the non-ARG lapse inside the bound-sender
    /// arm, the `owned_epoch` snapshot before dispatch, the owned-only
    /// ERR lapse, and all three epoch ends lapsing in place. Seven
    /// lapse sites, each named (the corr lane's own census re-verified
    /// by the reviewer).
    #[test]
    fn verified_stage_lifecycle_is_epoch_bound() {
        let door = read_anchor(DOOR);
        let loop_top = door
            .find("revoke_deposits(&out);\n            let op = out.words[0];")
            .expect("loop-top revoke gone");
        let dispatch = door
            .find("let reply: u64 = match op {")
            .expect("dispatch match gone");
        assert_eq!(door[loop_top..dispatch].matches("stage.lapse()").count(), 0);
        // owned_epoch precedes dispatch; ERR lapse is owner-gated.
        let snap = door
            .find("let owned_epoch = bound_tid != 0 && bound_tid == sender;")
            .expect("owned_epoch snapshot gone");
        assert!(loop_top < snap && snap < dispatch);
        assert!(door.contains(
            "if owned_epoch && reply & 0xffff_ffff == sc::SPAWN_OP_ERR {\n                stage.lapse();"
        ));
        // Non-ARG lapse inside the bound-sender else — after busy.
        let busy = door
            .find("} else if bound_tid != sender {\n                        sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_BUSY)")
            .expect("busy arm gone");
        let nonarg = door
            .find("if op != sc::SPAWN_OP_ARG {\n                            stage.lapse();")
            .expect("sender-scoped non-ARG lapse gone");
        assert!(busy < nonarg, "non-ARG lapse escaped the busy gate");
        // Re-aim (corr-probe-death-siblings): the dead-tid reclaim
        // epoch end is retired — its journal and lapse are gone; the
        // HELLO bind + CLOSE ends remain.
        // Re-aim (lane14): F-E2E-SH-1 re-armed the dead-epoch reclaim
        // behind the registry-proven-death oracle (spawn_door.rs:1102,
        // registry_probe_dead); the retired-journal absence pin is
        // superseded by a positive gate pin.
        assert!(
            door.contains("registry_probe_dead(bound_tid)"),
            "dead-epoch reclaim lost its registry-proven-death gate"
        );
        assert_eq!(
            door.matches("pull.lapse();\n                            stage.lapse();")
                .count()
                + door
                    .matches("pull.lapse();\n                        stage.lapse();")
                    .count(),
            3, /* Re-aim (lane14): 2 -> 3, F-E2E-SH-1 reclaim epoch end lapses pull+stage too (spawn_door.rs:1133,1145,1163 pairs) */
            "HELLO bind + reclaim + CLOSE must each lapse the stage"
        );
        // Exact census — the corrective's six sites and no more.
        assert_eq!(door.matches("stage.lapse()").count(), 7); /* Re-aim (lane14): 6 -> 7, reclaim arm lapse site restored with F-E2E-SH-1 re-arm */
        // Owner-ERR and commit-leg preservation.
        assert!(door.contains(
            "stage.lapse();\n        sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED)"
        ));
        assert!(door.contains(
            "spawn_named(&stage.name[..stage.name_len], stage.name_len, Some(&stage.args), pool)"
        ));
    }

    /// Verified sound — decode_name refuses interior-NUL, trailing
    /// garbage, and over-length identically (one `return None` arm);
    /// spawn_entry_decode already carried the same zero-tail rule for
    /// ARG entries — the corrective closed the only divergent field.
    #[test]
    fn verified_decode_name_tail_refusal_total() {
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
        assert!(body.contains("len > sc::SPAWN_MAX_NAME_BYTES"));
        // No second acceptance shape survived — one Some(len) return.
        assert_eq!(body.matches("Some(len)").count(), 1);
    }

    /// REV-RUNV-R1-4 (n, pre-existing) — the STATUS `no-such-pid` ERR
    /// arm never lapses an armed pull; the door comment claims every
    /// non-NEXT op does.
    #[test]
    fn note_status_err_arm_keeps_armed_pull() {
        let door = read_anchor(DOOR);
        let status = door
            .find("sc::SPAWN_OP_STATUS => {")
            .expect("STATUS arm gone");
        let next_arm = door[status..]
            .find("sc::SPAWN_OP_KILL =>")
            .map(|i| status + i)
            .expect("KILL arm gone");
        let arm = &door[status..next_arm];
        assert!(arm.contains("sc::SPAWN_ERR_NO_SUCH_PID"));
        assert!(
            !arm.contains("pull.lapse()"),
            "STATUS arm gained a pull lapse — note resolves"
        );
    }

    /// Deliverables: this report, the ledger END row, the sidecar with
    /// gate tails, and the lib.rs END decl.
    #[test]
    fn deliverables_present() {
        let report = read_anchor(REPORT_MD);
        for k in [
            "REV-RUNV-R1-1",
            "REV-RUNV-R1-2",
            "REV-RUNV-R1-3",
            "REV-RUNV-R1-4",
            "REVISE",
        ] {
            assert!(report.contains(k), "report missing {k}");
        }
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| spawn-runv-r1-rev |") || successor_admits(last),
            "spawn-runv-r1-rev is not the ledger END row"
        );
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        assert!(anchor_path(SIDECAR).exists());
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_rev_spawn_runv_r1;").count(),
            1,
            "r_rev_spawn_runv_r1 declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_spawn_runv_r1;" || successor_admits(last_mod.trim()),
            "r_rev_spawn_runv_r1 is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_rev_spawn_runv_r1"),
            "MODS missing r_rev_spawn_runv_r1"
        );
        assert!(
            successor_admits("| spawn-runv-r1-rev |"),
            "ROWS missing | spawn-runv-r1-rev |"
        );
    }
}
