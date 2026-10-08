//! `r_door_contract` — lane `feat/door-contract` (door-contract): Track
//! U Wave C, C1 of `docs/plans/PLAN-TRACKU-NEXT.md` — the service-door
//! discipline as one named contract. `shared/src/door_contract.rs`
//! carries the common shape the `d3`, `console`, `spawn`, and `assist`
//! doors each re-implemented (HELLO-bound epoch, deadline-armed
//! reply-bound transport, staged NEXT pull, closed typed ERR alphabet,
//! `*_PROBE_TCB_SLOT` liveness reclaim, loop-top deposit revoke);
//! `userland_rt` gains the server-side legs (`door_request`,
//! `door_revoke_deposits`, `door_probe_armed`, `door_tid_dead`,
//! `DoorEpoch`, `DoorPull`); `docs/tracku/DOOR-CONTRACT.md` is the doc
//! page. Factoring + docs only — the four doors keep their code (no
//! door source imports or calls the new surface yet), no wire change,
//! no ABI drift.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SHARED_LIB: &str = "shared/src/lib.rs";
    const CONTRACT_RS: &str = "shared/src/door_contract.rs";
    const URT_LIB: &str = "userland_rt/src/lib.rs";
    const DOC: &str = "docs/tracku/DOOR-CONTRACT.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/door-contract.cmd.txt";
    const VFS: &str = "vfs_server/src/main.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const CONSOLE: &str = "console/src/main.rs";
    const SPAWN_DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (merge pm-domain): door moved init→pm
    const ASSISTANT: &str = "assistant/src/main.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const SLOT_LAYOUT: &str = "shared/src/slot_layout.rs";
    const SPAWN_POOL: &str = "pm/src/spawn_pool.rs"; // Re-aim (merge pm-domain): pool moved init→pm

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// The named contract module exists, is declared in shared/src/lib.rs
    /// at its sorted position (between `ddenv` and `g3_contract`), and
    /// carries the zero-`unsafe` discipline the shared audit pins.
    #[test]
    fn contract_module_exists_sorted_and_clean() {
        let lib = read_anchor(SHARED_LIB);
        let pos_ddenv = lib.find("pub mod ddenv;").expect("ddenv decl gone");
        let pos_door = lib
            .find("pub mod door_contract;")
            .expect("door_contract decl missing from shared/src/lib.rs");
        let pos_g3 = lib.find("pub mod g3_contract;").expect("g3 decl gone");
        assert!(
            pos_ddenv < pos_door && pos_door < pos_g3,
            "door_contract decl out of sorted position"
        );
        let src = read_anchor(CONTRACT_RS);
        assert!(
            !src.contains("unsafe"),
            "door_contract.rs carries an `unsafe` token"
        );
    }

    /// The contract surface: wire-geometry constants, the envelope
    /// offsets, the `class | payload<<32` codec, the canonical ERR
    /// roles, the VB1 negotiation, and the pattern docs (probe slot,
    /// deposit bound, reply-bound transport, pull lapse set).
    #[test]
    fn contract_surface_pinned() {
        let f = flat(&read_anchor(CONTRACT_RS));
        for needle in [
            // Wire geometry.
            "DOOR_REQUEST_WORDS:usize=8",
            "DOOR_REPLY_WORDS:usize=1",
            // Envelope offsets (the kernel's 16-word receive image).
            "DOOR_ENV_SENDER_TID:usize=0",
            "DOOR_ENV_DECLARED:usize=2",
            "DOOR_ENV_WORDS:usize=4",
            "DOOR_ENV_CAPS_COUNT:usize=12",
            "DOOR_ENV_CAP_SLOTS:usize=13",
            "DOOR_DEPOSIT_MAX:usize=3",
            // The one-word reply codec.
            "pubconstfndoor_reply(class:u64,payload:u64)->u64",
            "pubconstfndoor_reply_split(word:u64)->(u64,u64)",
            "pubconstfndoor_err(err_class:u64,code:u64)->u64",
            "pubconstfndoor_err_code(word:u64)->u64",
            "pubconstfndoor_is_err(err_class:u64,word:u64)->bool",
            "pubconstfndoor_err_exact(err_class:u64,word:u64)->bool",
            // The canonical ERR roles 1..=5 + door-local base.
            "DOOR_ERR_MALFORMED:u64=1",
            "DOOR_ERR_UNSUPPORTED_VERSION:u64=2",
            "DOOR_ERR_UNKNOWN_OP:u64=3",
            "DOOR_ERR_NO_EPOCH:u64=4",
            "DOOR_ERR_BUSY:u64=5",
            "DOOR_ERR_LOCAL_BASE:u64=6",
            // VB1 max-of-intersection.
            "pubconstfndoor_negotiate_version(",
        ] {
            assert!(f.contains(needle), "door_contract lost `{needle}`");
        }
        // The named pattern docs — epoch, pull, probe slot, deposits.
        let src = read_anchor(CONTRACT_RS);
        for needle in [
            "*_PROBE_TCB_SLOT",
            "DOMAIN_SERVICE_PROBE_TCB_SLOT",
            "SPAWN_DOOR_PROBE_TCB_SLOT",
            "REGISTRY_PROBE_TCB_SLOT",
            "SYS_TCB_BIND_THREAD",
            "reply-bound",
            "HELLO",
            "CLOSE",
            "NEXT",
            "lapse",
            "no-epoch",
            "busy",
            "deposit",
        ] {
            assert!(src.contains(needle), "door_contract doc lost `{needle}`");
        }
    }

    /// The canonical ERR ordinals equal the real alphabets — executed
    /// against the mounted production contracts, not text.
    #[test]
    fn err_roles_match_the_real_alphabets() {
        use crate::door_contract as dc;
        // console + spawn + assist carry the canonical roles at 1..=5
        // (the no-epoch role's NAME varies; the ordinal is shared).
        assert_eq!(
            dc::DOOR_ERR_MALFORMED,
            crate::console_contract::CONSOLE_ERR_MALFORMED as u64
        );
        assert_eq!(
            dc::DOOR_ERR_UNSUPPORTED_VERSION,
            crate::console_contract::CONSOLE_ERR_UNSUPPORTED_VERSION as u64
        );
        assert_eq!(
            dc::DOOR_ERR_UNKNOWN_OP,
            crate::console_contract::CONSOLE_ERR_UNKNOWN_OP as u64
        );
        assert_eq!(
            dc::DOOR_ERR_NO_EPOCH,
            crate::console_contract::CONSOLE_ERR_NO_HELLO as u64
        );
        assert_eq!(
            dc::DOOR_ERR_BUSY,
            crate::console_contract::CONSOLE_ERR_BUSY as u64
        );
        assert_eq!(
            dc::DOOR_ERR_MALFORMED,
            crate::spawn_contract::SPAWN_ERR_MALFORMED
        );
        assert_eq!(
            dc::DOOR_ERR_UNSUPPORTED_VERSION,
            crate::spawn_contract::SPAWN_ERR_UNSUPPORTED_VERSION
        );
        assert_eq!(
            dc::DOOR_ERR_UNKNOWN_OP,
            crate::spawn_contract::SPAWN_ERR_UNKNOWN_OP
        );
        assert_eq!(
            dc::DOOR_ERR_NO_EPOCH,
            crate::spawn_contract::SPAWN_ERR_NO_HELLO
        );
        assert_eq!(dc::DOOR_ERR_BUSY, crate::spawn_contract::SPAWN_ERR_BUSY);
        assert_eq!(
            dc::DOOR_ERR_MALFORMED,
            crate::assist_contract::ASSIST_ERR_MALFORMED as u64
        );
        assert_eq!(
            dc::DOOR_ERR_UNSUPPORTED_VERSION,
            crate::assist_contract::ASSIST_ERR_UNSUPPORTED_VERSION as u64
        );
        assert_eq!(
            dc::DOOR_ERR_UNKNOWN_OP,
            crate::assist_contract::ASSIST_ERR_UNKNOWN_OP as u64
        );
        assert_eq!(
            dc::DOOR_ERR_NO_EPOCH,
            crate::assist_contract::ASSIST_ERR_BAD_SID as u64
        );
        assert_eq!(
            dc::DOOR_ERR_BUSY,
            crate::assist_contract::ASSIST_ERR_BUSY as u64
        );
        // d3 is the pre-versioning member: `malformed` shares ordinal
        // 1; the rest of its closed set is the older ordinals
        // (unknown-op 2, no-session 3 — the no-epoch role —,
        // sessions-full 4) pinned by value, not by canonical
        // position.
        assert_eq!(
            dc::DOOR_ERR_MALFORMED,
            crate::d3_contract::D3_VFS_ERR_MALFORMED
        );
        assert_eq!(crate::d3_contract::D3_VFS_ERR_UNKNOWN_OP, 2);
        assert_eq!(crate::d3_contract::D3_VFS_ERR_NO_SESSION, 3);
        assert_eq!(crate::d3_contract::D3_VFS_ERR_SESSIONS_FULL, 4);
        // Door-local codes append at 6 in the convention members.
        assert!(crate::console_contract::CONSOLE_ERR_OVERSIZE as u64 >= dc::DOOR_ERR_LOCAL_BASE);
        assert!(crate::spawn_contract::SPAWN_ERR_NO_SUCH_PROGRAM >= dc::DOOR_ERR_LOCAL_BASE);
        assert!(crate::assist_contract::ASSIST_ERR_SESSION_LIMIT as u64 >= dc::DOOR_ERR_LOCAL_BASE);
    }

    /// The four doors bind the epoch exactly as the contract describes:
    /// HELLO binds the kernel-stamped `sender_tid`, a gated op without
    /// a binding takes the alphabet's no-epoch refusal, and a foreign
    /// tid on a live epoch is refused.
    #[test]
    fn four_doors_bind_epoch() {
        // d3 — both servers run the same serve shape.
        for (f, name) in [
            (read_anchor(VFS), "vfs_server"),
            (read_anchor(TMPFS), "tmpfs"),
        ] {
            for needle in [
                "sess.bind(tid)",
                "D3_VFS_ERR_NO_SESSION",
                "D3_VFS_HELLO",
                "D3_OP_CLOSE",
            ] {
                assert!(f.contains(needle), "{name} lost epoch needle `{needle}`");
            }
        }
        let console = read_anchor(CONSOLE);
        for needle in [
            "session_open",
            "session_tid",
            "CONSOLE_OP_HELLO",
            "CONSOLE_OP_CLOSE",
            "CONSOLE_ERR_NO_HELLO",
            "CONSOLE_ERR_BUSY",
        ] {
            assert!(
                console.contains(needle),
                "console lost epoch needle `{needle}`"
            );
        }
        let spawn = read_anchor(SPAWN_DOOR);
        for needle in [
            "bound_tid",
            "SPAWN_OP_HELLO",
            "SPAWN_OP_CLOSE",
            "SPAWN_ERR_NO_HELLO",
            "SPAWN_ERR_BUSY",
            "bound_tid != 0 && bound_tid == sender",
        ] {
            assert!(
                spawn.contains(needle),
                "spawn_door lost epoch needle `{needle}`"
            );
        }
        let assist = read_anchor(ASSISTANT);
        for needle in [
            "owner: tid",
            "find_owner(tid)",
            "ASSIST_OP_HELLO",
            "ASSIST_ERR_BAD_SID",
        ] {
            assert!(
                assist.contains(needle),
                "assistant lost epoch needle `{needle}`"
            );
        }
    }

    /// The pull leg: the streaming doors arm a staged cursor and serve
    /// NEXT → DONE; console is the documented non-streaming member.
    /// The ERR leg: every door's refusal is one typed word.
    #[test]
    fn doors_carry_pull_and_typed_err() {
        // vfs imports D3_OP_ERR literally (its own local reply_one
        // leg); tmpfs rides `d3_vfs_err(` alone — both serve the
        // typed one-word refusal the contract names.
        for needle in ["D3_OP_NEXT", "D3_OP_DONE", "D3_OP_ERR", "d3_vfs_err("] {
            let f = read_anchor(VFS);
            assert!(
                f.contains(needle),
                "vfs_server lost pull/err needle `{needle}`"
            );
        }
        for needle in ["D3_OP_NEXT", "D3_OP_DONE", "d3_vfs_err("] {
            let f = read_anchor(TMPFS);
            assert!(f.contains(needle), "tmpfs lost pull/err needle `{needle}`");
        }
        let spawn = read_anchor(SPAWN_DOOR);
        for needle in [
            "SPAWN_OP_NEXT",
            "SPAWN_OP_DONE",
            "SPAWN_OP_ERR",
            "pull.lapse()",
            "pull.armed",
            "sc::spawn_reply(sc::SPAWN_OP_ERR",
        ] {
            assert!(
                spawn.contains(needle),
                "spawn_door lost pull/err needle `{needle}`"
            );
        }
        let assist = read_anchor(ASSISTANT);
        for needle in [
            "ASSIST_OP_NEXT",
            "ASSIST_OP_DONE",
            "ASSIST_OP_ERR",
            "err_reply(op, ASSIST_ERR_BAD_STATE)",
            "assist_reply(ASSIST_OP_DONE, 0)",
            "fn err_reply(op: u64, code: u32)",
        ] {
            assert!(
                assist.contains(needle),
                "assistant lost pull/err needle `{needle}`"
            );
        }
        let console = read_anchor(CONSOLE);
        for needle in [
            "CONSOLE_OP_READ",
            "CONSOLE_OP_BYTE",
            "CONSOLE_OP_NONE",
            "console_reply(cc::CONSOLE_OP_ERR",
        ] {
            assert!(console.contains(needle), "console lost needle `{needle}`");
        }
        // The reply codec every door rides is the contract's packing.
        for (contract, packer) in [
            (
                "shared/src/console_contract.rs",
                "class | ((payload as u64) << 32)",
            ),
            ("shared/src/spawn_contract.rs", "class | (payload << 32)"),
            (
                "shared/src/assist_contract.rs",
                "class | ((payload as u64) << 32)",
            ),
            ("shared/src/d3_contract.rs", "class | (payload << 32)"),
        ] {
            assert!(
                read_anchor(contract).contains(packer),
                "{contract} no longer packs `class | payload<<32`"
            );
        }
    }

    /// The `*_PROBE_TCB_SLOT` liveness pattern: scratch TCB, bind fails
    /// iff the probed tid is gone, proven-dead holders reclaimed —
    /// in d3 (domain band), spawn (pm door), and the registry.
    #[test]
    fn probe_liveness_pattern_pinned() {
        assert!(read_anchor(SLOT_LAYOUT).contains("DOMAIN_SERVICE_PROBE_TCB_SLOT"));
        assert!(read_anchor(SPAWN_POOL).contains("SPAWN_DOOR_PROBE_TCB_SLOT"));
        // Re-aim (corr-vfs-reap): F-AVS-1 retired vfs_server's probe
        // — a scratch TCB minted R|W|G can never carry the REVOKE a
        // cross-root bind needs, so the probe answered "dead" for
        // live sessions and no confirmed-dead oracle exists on this
        // wire. Re-aim (corr-probe-death-siblings): the A-AVS-14
        // sibling idiom is now retired in tmpfs AND pm/spawn_door —
        // both carried the same R|W|G-scratch conflation. The slot
        // constants stay reserved in the layouts; the probes are gone.
        {
            let f = read_anchor(TMPFS);
            for needle in ["DOMAIN_SERVICE_PROBE_TCB_SLOT", "tcb_bind_thread("] {
                assert!(
                    !f.contains(needle),
                    "tmpfs probe needle `{needle}` returned"
                );
            }
            let v = read_anchor(VFS);
            assert!(
                !v.contains("tcb_bind_thread("),
                "vfs_server's probe-is-death oracle returned"
            );
        }
        let spawn = read_anchor(SPAWN_DOOR);
        for needle in [
            "tcb_bind_thread(SPAWN_DOOR_PROBE_TCB_SLOT, bound_tid)",
            "probe_tcb_armed",
        ] {
            assert!(
                !spawn.contains(needle),
                "spawn_door's probe-is-death idiom returned: {needle}"
            );
        }
        let registry = read_anchor(REGISTRY);
        for needle in [
            "REGISTRY_PROBE_TCB_SLOT",
            "tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT",
        ] {
            assert!(
                registry.contains(needle),
                "registry lost probe needle `{needle}`"
            );
        }
        // assist's declared-lapse variant: capacity eviction under the
        // sid|epoch mint, and console's no-reclaim operator epoch —
        // both documented members of the contract.
        let assist = read_anchor(ASSISTANT);
        assert!(
            assist.contains("[ASSIST] evict sid=") && assist.contains("ASSIST_SID_EPOCH_SHIFT"),
            "assistant lost the eviction/epoch-mint variant"
        );
    }

    /// Loop-top deposit revoke on every door — ≤3 caps freed before
    /// dispatch (m-U-1).
    #[test]
    fn deposit_revoke_loop_top() {
        for (f, name) in [
            (read_anchor(VFS), "vfs_server"),
            (read_anchor(TMPFS), "tmpfs"),
            (read_anchor(CONSOLE), "console"),
        ] {
            assert!(
                f.contains("out[12] > 0") && f.contains("cnode_revoke(out[13"),
                "{name} lost the loop-top deposit revoke"
            );
        }
        // Re-aim (userland-rt-r1): assistant's loop-top revoke runs
        // through the shared helper — the same contract leg by
        // construction (A-AURT-12).
        assert!(
            read_anchor(ASSISTANT).contains("userland_rt::door_revoke_deposits(&out)"),
            "assistant lost the loop-top deposit revoke"
        );
        let spawn = read_anchor(SPAWN_DOOR);
        for needle in [
            "fn revoke_deposits(out: &RecvOutput)",
            "revoke_deposits(&out)",
        ] {
            assert!(spawn.contains(needle), "spawn_door lost `{needle}`");
        }
        // The reply-bound serve loop on every door.
        for (f, name) in [
            (read_anchor(VFS), "vfs_server"),
            (read_anchor(TMPFS), "tmpfs"),
            (read_anchor(CONSOLE), "console"),
            (read_anchor(ASSISTANT), "assistant"),
        ] {
            assert!(
                f.contains("recv_out(door, &mut out, 0)")
                    && f.contains("reply_one(door, reply, &mut out)"),
                "{name} lost the reply-bound serve loop"
            );
        }
    }

    /// The server-side helper surface in userland_rt: present, riding
    /// the contract's constants, and NOT yet adopted by the four doors
    /// (this lane names + factors; a later lane adopts).
    #[test]
    fn server_helpers_present_not_adopted() {
        let urt = flat(&read_anchor(URT_LIB));
        for needle in [
            "pubfndoor_request(w0:u64,out:&[u64;16])",
            "pubfndoor_revoke_deposits(out:&[u64;16])",
            "pubfndoor_tid_dead(probe_slot:u64,tid:u64)->bool",
            "pubfndoor_probe_armed(probe_slot:u64,self_tid:u64)->bool",
            "pubstructDoorEpoch{",
            "pubenumDoorGate{",
            "pubenumDoorHello{",
            "pubenumDoorClose{",
            "pubstructDoorPull{",
            "veridian_shared::door_contract",
            "cnode_revoke",
            "tcb_bind_thread",
        ] {
            assert!(urt.contains(needle), "userland_rt lost `{needle}`");
        }
        // The helpers ride the contract's envelope constants rather
        // than re-derived offsets.
        for needle in [
            "DOOR_ENV_WORDS",
            "DOOR_ENV_CAPS_COUNT",
            "DOOR_ENV_CAP_SLOTS",
            "DOOR_DEPOSIT_MAX",
        ] {
            assert!(
                urt.contains(needle),
                "userland_rt helper bypasses `{needle}`"
            );
        }
        // Adoption is a later lane: no door source touches the new
        // surface yet. Re-aim (userland-rt-r1): assistant adopted
        // `door_revoke_deposits`/`door_request` — out of the
        // un-adopted census (A-AURT-12).
        for (f, name) in [
            (read_anchor(VFS), "vfs_server"),
            (read_anchor(TMPFS), "tmpfs"),
            (read_anchor(CONSOLE), "console"),
            (read_anchor(SPAWN_DOOR), "spawn_door"),
        ] {
            for banned in [
                "door_contract",
                "door_request(",
                "door_revoke_deposits(",
                "door_tid_dead(",
                "door_probe_armed(",
                "DoorEpoch",
                "DoorPull",
            ] {
                assert!(
                    !f.contains(banned),
                    "{name} already adopted `{banned}` — this lane names, not refactors"
                );
            }
        }
    }

    /// The doc page names the contract and pins cite one surface.
    #[test]
    fn doc_page_named() {
        let doc = read_anchor(DOC);
        for needle in [
            "DOOR-CONTRACT",
            "door_contract.rs",
            "door_request",
            "door_revoke_deposits",
            "door_tid_dead",
            "DoorEpoch",
            "DoorPull",
            "PROBE_TCB_SLOT",
            "no wire change",
        ] {
            assert!(doc.contains(needle), "DOOR-CONTRACT.md missing `{needle}`");
        }
    }

    /// The lane's own bookkeeping: doc, sidecar, ledger END row,
    /// lib.rs END decl, successor_admits MODS/ROWS.
    #[test]
    fn bookkeeping_and_ledger() {
        let sidecar = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        let tracker = read_anchor(TRACKER);
        let last = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger has no rows");
        assert!(
            last.contains("| door-contract |") || successor_admits(last),
            "ledger END row is not door-contract"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("no mod decls");
        assert!(
            last_mod.trim() == "pub mod r_door_contract;" || successor_admits(last_mod.trim()),
            "lib.rs END decl is not r_door_contract"
        );
        assert!(
            successor_admits("pub mod r_door_contract;"),
            "MODS missing self"
        );
        assert!(
            successor_admits("pub mod door_contract;"),
            "MODS missing the contract mount"
        );
        assert!(successor_admits("| door-contract |"), "ROWS missing self");
    }
}
