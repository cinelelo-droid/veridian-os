//! r_door9_corr — lane door-9-corr (corr/door-9), Track U:
//! the last two open audit-door-1 findings on the spawn door
//! (docs/tracku/DOOR-9-CORR.md).
//!
//!   * F-DOOR-9: HELLO tolerated garbage in reserved `w[3..8]` —
//!     the arm now folds them into `reserved` and refuses
//!     `SPAWN_ERR_MALFORMED`, mirroring the assist door's strict
//!     `w[4..8]` shape. Bounded fields are explicit, never silently
//!     tolerated.
//!   * Claim-then-revoke: the inbound stage lapse ran BEFORE the
//!     no-hello/busy gate and the post-dispatch ERR lapse was
//!     unscoped — a foreign refused frame dropped the bound owner's
//!     armed ArgStage that a subsequent in-order ARG still owned.
//!     Both lapses are owner-scoped now; cap deposits stay
//!     frame-scoped (claimed by no arm, revoked once pre-dispatch).
//!   * Merge repair: the registry-lease × spawn-runv resolution left
//!     `program_preflight` unclosed (a duplicated `op_run` nested
//!     inside it, `notify_registry_exit`/`sweep_dead_domains` out of
//!     scope) — base did not compile. Restored at the ff205c3d
//!     shape; pinned as structural singletons.
//!   * `| door-9-corr |` is the TRACK-U END row;
//!     `kernel/logs/solo-integration/door-9-corr.cmd.txt` holds the
//!     verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (pm-domain): init->pm move
    const CONTRACT: &str = "shared/src/spawn_contract.rs";
    const ASSIST: &str = "assistant/src/main.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/tracku/DOOR-9-CORR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/door-9-corr.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// F-DOOR-9: HELLO folds `w[3..8]` into the malformed gate, and
    /// the refusal is the typed `ERR|MALFORMED` reply — inside the
    /// HELLO arm, never a panic.
    #[test]
    fn hello_reserved_words_refused() {
        let door = read_anchor(DOOR);
        let hello = door
            .find("sc::SPAWN_OP_HELLO => {")
            .expect("HELLO arm gone");
        let fold = door
            .find("let reserved = out.words[3]")
            .expect("reserved fold gone — F-DOOR-9 regressed");
        assert!(hello < fold, "reserved fold escaped the HELLO arm");
        for w in [
            "| out.words[4]",
            "| out.words[5]",
            "| out.words[6]",
            "| out.words[7];",
        ] {
            assert!(door.contains(w), "reserved fold missing {w}");
        }
        let gate = door
            .find("out.words[2] != 0 || out.length < 3 || reserved != 0")
            .expect("reserved gate gone");
        assert!(fold < gate, "gate runs ahead of its fold");
        let malformed = door[gate..]
            .find("sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_MALFORMED)")
            .expect("HELLO reserved refusal is not the typed malformed reply");
        assert!(
            malformed < 4096,
            "malformed reply drifted out of the HELLO gate"
        );
        // No panic path: the reserved leg is a value check + reply.
        assert_eq!(
            door[hello..hello + 2048].matches("panic!").count()
                + door[hello..hello + 2048].matches("unwrap()").count(),
            0,
            "HELLO arm panics on wire input"
        );
        // The wire doc names the refusal and the assist reference.
        let contract = read_anchor(CONTRACT);
        assert!(
            contract.contains("door9-corr/F-DOOR-9: `w[3..8]` are reserved-zero"),
            "contract HELLO doc drifted"
        );
        let assist = read_anchor(ASSIST);
        assert!(
            assist.contains("if w[4] | w[5] | w[6] | w[7] != 0 {"),
            "assist reference shape gone"
        );
    }

    /// Deposit-census parity: cap deposits are frame-scoped —
    /// `revoke_deposits(&out)` runs once per frame ahead of dispatch,
    /// and no op arm reads `cap_slots` (claim is word-staged state,
    /// never a cap).
    #[test]
    fn deposit_census_parity() {
        let door = read_anchor(DOOR);
        assert_eq!(
            door.matches("cap_slots").count(),
            1,
            "an op arm reads cap_slots — deposits must stay frame-scoped"
        );
        assert_eq!(door.matches("fn revoke_deposits").count(), 1);
        // Two callsites: the serve loop's per-frame revoke and the
        // registry-notify reply frame. No arm revokes selectively.
        assert_eq!(
            door.matches("revoke_deposits(&out)").count(),
            2,
            "deposit revoke callsites drifted"
        );
        // In the serve loop the revoke precedes the op decode —
        // deposits die with their frame before any arm runs.
        let loop_revoke = door
            .rfind("revoke_deposits(&out);")
            .expect("serve-loop revoke gone");
        let op_decode = door.find("let op = out.words[0];").expect("op decode gone");
        assert!(loop_revoke < op_decode, "revoke must precede dispatch");
        let dispatch = door
            .find("let reply: u64 = match op {")
            .expect("dispatch match gone");
        assert!(op_decode < dispatch);
    }

    /// Claim-then-revoke per arm: the stage is claimed (used) by the
    /// bound owner before it is revoked (lapsed), and a refusal
    /// revokes only what arrived in THIS frame — never a stage a
    /// subsequent in-order ARG still owns.
    #[test]
    fn stage_lapse_owner_scoped() {
        let door = read_anchor(DOOR);
        // The pre-gate lapse is gone: between the sender-tid read and
        // the dispatch match, nothing touches the stage.
        let sender_line = door
            .find("let sender = out.sender_tid;")
            .expect("sender-tid read gone");
        let dispatch = door
            .find("let reply: u64 = match op {")
            .expect("dispatch match gone");
        assert_eq!(
            door[sender_line..dispatch].matches("stage.lapse()").count(),
            0,
            "a stage lapse escaped ahead of the sender-binding gate"
        );
        // The non-ARG lapse lives behind the no-hello/busy gate, in
        // the bound-owner dispatch leg.
        let busy_arm = door
            .find("} else if bound_tid != sender {\n                        sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_BUSY)")
            .expect("bound busy arm gone");
        let gated_lapse = door
            .find("if op != sc::SPAWN_OP_ARG {\n                            stage.lapse();")
            .expect("owner-scoped non-ARG lapse gone");
        assert!(
            busy_arm < gated_lapse,
            "non-ARG lapse precedes the busy gate"
        );
        // The ERR lapse is owner-scoped — a foreign refusal cannot
        // lapse a stage it never armed.
        // Re-aim (merge door-9): the merged tree keeps r1-corr's
        // `owned_epoch` snapshot gate — strictly stronger (the arms
        // may rebind mid-dispatch).
        assert!(
            door.contains("owned_epoch && reply & 0xffff_ffff == sc::SPAWN_OP_ERR"),
            "ERR lapse lost its owner scope"
        );
        // op_arg itself already claims before it revokes: the frame's
        // words are copied into the stage, `spawn_named` consumes the
        // staged set, and the lapse is the LAST touch.
        let op_arg = door.find("fn op_arg(").expect("op_arg gone");
        let claim = door[op_arg..]
            .find("field.copy_from_slice(&out.words[2..6])")
            .expect("ARG claim gone")
            + op_arg;
        let commit = door[op_arg..]
            .find("spawn_named(&stage.name[..stage.name_len], stage.name_len, Some(&stage.args), pool)")
            .expect("op_arg commit gone")
            + op_arg;
        let consume = door[commit..]
            .find("stage.lapse(); // the stage is consumed")
            .expect("op_arg commit lapse gone")
            + commit;
        assert!(
            claim < commit && commit < consume,
            "op_arg ordering drifted"
        );
        // Re-aim (corr-probe-death-siblings): six stage lapses —
        // the HELLO dead-epoch reclaim (and its stage.lapse) is
        // retired: 2 in op_arg, then HELLO bind, CLOSE, the gated
        // non-ARG leg, the owner ERR leg.
        assert_eq!(
            door.matches("stage.lapse();").count(),
            6,
            "stage.lapse() census drifted"
        );
        // Every door9-corr decision point is marked in source.
        // Re-aim (merge door-9): the union kept r1-corr's wording at
        // the shared sites — 3 door9 markers survive (the rest carry
        // the equivalent r1-corr prose).
        assert_eq!(
            door.matches("door9-corr").count(),
            3,
            "door9-corr source markers drifted"
        );
    }

    /// The mangled registry-lease × spawn-runv merge resolution is
    /// repaired: one `program_preflight`, one `op_run`, the
    /// registry-lease items back at file scope.
    #[test]
    fn merge_mangle_repaired() {
        let door = read_anchor(DOOR);
        for (needle, why) in [
            (
                "fn program_preflight",
                "preflight must exist once at file scope",
            ),
            ("fn op_run(", "the duplicated nested op_run is gone"),
            ("fn op_runv(", "RUNV arm helper singleton"),
            ("fn op_arg(", "ARG arm helper singleton"),
            ("fn op_kill(", "KILL arm helper singleton"),
            (
                "fn notify_registry_exit",
                "registry-lease notify helper singleton",
            ),
            // Re-aim (corr-probe-death-siblings): the domain sweep
            // is retired — its R|W|G probe could not prove a foreign
            // tid dead. The name survives only in the retirement note.
        ] {
            assert_eq!(door.matches(needle).count(), 1, "{why}");
        }
        // The preflight's real body is back: member resolve → tar
        // find → ELF demand bound, before the band acquire.
        for needle in [
            "member[..5].copy_from_slice(b\"user-\");",
            "copy_from_slice(b\".elf\")",
            "elf_demand_pages",
            "demand + 5 > spawn_pool::SPAWNED_STAGE_SLOTS",
        ] {
            assert!(door.contains(needle), "preflight body missing {needle}");
        }
    }

    /// Lane bookkeeping: own mod at lib.rs END, MODS/ROWS members
    /// admitted sorted, ledger row at END, doc + sidecar present.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_door9_corr;" || crate::successor_admits(last_mod.trim()), /* Re-aim (merge registry-lease-rev-1): later lanes append at END */
            "r_door9_corr must be the lib.rs END decl"
        );
        assert!(
            crate::successor_admits("pub mod r_door9_corr"),
            "MODS missing"
        );
        assert!(crate::successor_admits("| door-9-corr |"), "ROWS missing");
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| door-9-corr |") || crate::successor_admits(last), /* Re-aim (merge registry-lease-rev-1): later lanes append at END */
            "door-9-corr must be the ledger END row"
        );
        assert!(repo_root().join(DOC).exists(), "doc missing");
        let sc = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH:", "VERDICT:", "GATES:", "test result"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
    }

    /// This lane's own sorted inserts in lib.rs carry the
    /// `Re-aim (door9-corr)` marker: MODS + ROWS + END decl header.
    #[test]
    fn reaim_marker_census() {
        let lib = read_anchor(LIB);
        assert!(
            lib.matches("Re-aim (door9-corr)").count() >= 3,
            "lib.rs Re-aim markers missing"
        );
        // The re-aimed cells upstream pins assert carry the marker too.
        for (file, min) in [
            ("kernel/tests/r01a-host/src/r_audit_door1.rs", 3usize),
            ("kernel/tests/r01a-host/src/r_rev_spawn_runv.rs", 1usize),
            ("kernel/tests/r01a-host/src/r_spawn_runv.rs", 1usize),
            ("kernel/tests/r01a-host/src/r_urt_audit1.rs", 1usize),
        ] {
            let f = read_anchor(file);
            assert!(
                f.matches("Re-aim (door9-corr)").count() >= min,
                "{file} missing Re-aim (door9-corr) markers"
            );
        }
    }
}
