//! Lane `rev/spawn-runv-1` (r_rev_spawn_runv): the independent hostile
//! REVIEW of the merged spawn-runv feature — Track U Wave B1
//! (`SPAWN_OP_RUNV 0x7B` + `SPAWN_OP_ARG 0x7C` argv/envp transport,
//! DDENV v3 `args` block delivery). `feat/spawn-runv` merged at
//! `a298651b`; merged tree reviewed at `hoplite/parion-f1e092d0` tip
//! `eaded5ce`. Report `docs/audits/REV-SPAWN-RUNV.md`; verdict
//! REVISE — `0c/1M/2m/1n`; commit `spawn-runv-rev-1: ×N`.
//!
//! Verified at mechanism level (pins bind the SOUND shapes so a
//! regression flips them): the stage's CONTENT is strictly
//! epoch-scoped — `op_arg` is reachable only inside the bound-sender
//! branch, `seq`/`argc`/`envc` are arm-time fixed, and a re-RUNV
//! overwrites the stage wholesale, so no cross-requester argv
//! poisoning or stale-stage leak exists; every refusal arm lapses and
//! `revoke_deposits` precedes all dispatch; the commit leg re-enters
//! `spawn_named` (RUN's leg verbatim — same preflight, band acquire,
//! proc_table row, rollback); DDENV delivery is unconditional
//! (`env.args = *a` on every spawn, frame zeroed before the struct
//! write, child mapping read-only) and the child's `ddenv_args`
//! validates both magics before lending the reference; the wire's
//! reserved words, op band, and `epoch_ver < 3` gates all refuse
//! typed; the `run fetch` consumer's argv[1] path override is
//! printable-ASCII-bounded and dies typed at the vfs door's
//! `d3_wire_name_ok` on traversal shapes.
//!
//! Filed (pins bind the DEFECT truth at review HEAD so a corrective
//! flips them):
//! R-RUNV-1 (M): foreign-sender stage lapse — the pre-dispatch
//!      `if op != SPAWN_OP_ARG { stage.lapse(); }` runs BEFORE the
//!      sender-binding checks and the post-dispatch ERR lapse catches
//!      the busy a foreign ARG earns, so every foreign op aborts a
//!      bound holder's armed stage. The Pull is immune (every
//!      `pull.lapse()` sits inside a bound-sender arm) — the
//!      asymmetry pins the placement as the defect. Abort-only:
//!      content is unreachable (busy precedes op_arg) and a lapsed
//!      stage never half-commits, but a spawned program can deny
//!      `run` transactions by send-pinging `pm` without holding an
//!      epoch — cheaper than the documented epoch-hold residual.
//! R-RUNV-2 (m): the doc claims "`argc == envc == 0` commits
//!      immediately at RUNV" — the wire refuses `argc < 1` as
//!      malformed (POSIX argv[0]); no zero-entry commit path exists.
//! R-RUNV-3 (m, pre-existing v1 shape surfaced here): `decode_name`
//!      never checks the post-NUL tail — `fetch\0PAD` silently
//!      truncates to `fetch`; diverges from `d3_wire_name_ok`'s
//!      dirty-tail refusal for an identical 4-word name field. No
//!      authority gain; RUN shares the decoder.
//! R-RUNV-4 (n): `argv[0]` is caller-authored (door never checks
//!      `argv[0] == name`) and empty argv entries are admissible —
//!      execve-latitude, recorded as trust-property limits.

#[cfg(test)]
mod tests {
    use crate::ddenv::{self, Ddenv, DdenvArgs};
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::spawn_contract as sc;
    use crate::successor_admits;

    const DOOR: &str = "init/src/spawn_door.rs";
    const LOADER: &str = "init/src/loader.rs";
    const MAIN: &str = "init/src/main.rs";
    const D3: &str = "shared/src/d3_contract.rs";
    const VFS: &str = "vfs_server/src/main.rs";
    const SHELL: &str = "shell/src/main.rs";
    const FETCH: &str = "user/fetch/src/main.rs";
    const USERLAND_RT: &str = "userland_rt/src/lib.rs";
    const DOC: &str = "docs/tracku/SPAWN-RUNV.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT_MD: &str = "docs/audits/REV-SPAWN-RUNV.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-spawn-runv.cmd.txt";

    /// R-RUNV-1 — CLOSED by door9-corr: at review HEAD
    /// `stage.lapse()` fired before ANY sender check (a foreign
    /// non-ARG frame dropped the bound owner's armed ArgStage) and
    /// the unscoped post-dispatch ERR lapse made the foreign frame's
    /// own busy reply a second abort vector. The corrective moved
    /// the non-ARG lapse inside the bound-sender dispatch leg and
    /// owner-scoped the ERR lapse (`sender == bound_tid`).
    ///
    /// Re-aim (door9-corr): re-derived at the fixed shape — the
    /// defect's ordering asserts now pin the closed lattice.
    #[test]
    fn defect_foreign_sender_lapses_armed_stage() {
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
        // The asymmetry closed: no pull.lapse() exists before the
        // dispatch match either — foreign ops reach no lapse at all.
        assert_eq!(
            door[..dispatch].matches("pull.lapse()").count(),
            0,
            "pull lapse escaped its bound-sender arms"
        );
        // The owner-scoped non-ARG lapse lives behind the busy arm —
        // a foreign refused frame can never drop a stage the bound
        // owner still owns.
        let busy_arm = door
            .find("} else if bound_tid != sender {\n                        sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_BUSY)")
            .expect("bound busy arm gone");
        let gated_lapse = door
            .find("if op != sc::SPAWN_OP_ARG {\n                            stage.lapse();")
            .expect("owner-scoped non-ARG lapse gone");
        assert!(
            busy_arm < gated_lapse,
            "the non-ARG stage lapse is not behind the busy gate"
        );
        // The ERR lapse is owner-scoped: a foreign `busy`/`no-hello`
        // refusal cannot lapse a stage it never armed.
        assert_eq!(
            sc::spawn_reply(sc::SPAWN_OP_ERR, sc::SPAWN_ERR_BUSY) & 0xffff_ffff,
            sc::SPAWN_OP_ERR,
            "busy is not ERR class — ERR-lapse channel closed"
        );
        assert!(door.contains(
            "reply & 0xffff_ffff == sc::SPAWN_OP_ERR && sender == bound_tid"
        ));
        // Content integrity still holds: op_arg sits inside the
        // bound-sender `_` arm, after the busy check — a foreign ARG
        // is refused busy and touches nothing.
        let arg_arm = door.find("sc::SPAWN_OP_ARG =>").expect("ARG dispatch arm gone");
        assert!(busy_arm < arg_arm, "op_arg is not behind the busy gate");
    }

    /// R-RUNV-2 — the doc's zero-entry commit path does not exist on
    /// the wire: `argc < 1` is the typed malformed refusal.
    #[test]
    fn defect_doc_claims_zero_arg_commit() {
        let doc = read_anchor(DOC);
        assert!(
            doc.contains("argc == envc == 0`\ncommits immediately at RUNV")
                || doc.contains("commits immediately at RUNV"),
            "doc claim changed"
        );
        let door = read_anchor(DOOR);
        assert!(
            door.contains("argc < 1\n        || argc > sc::SPAWN_ARGV_MAX as u64"),
            "argc<1 malformed gate changed — doc may now be true"
        );
    }

    /// R-RUNV-3 — `decode_name` truncates at the first NUL without
    /// checking the tail (`fetch\0PAD` → `fetch`); the identical
    /// 4-word name field at the vfs door refuses exactly this shape.
    #[test]
    fn defect_decode_name_accepts_dirty_tail() {
        let door = read_anchor(DOOR);
        let start = door
            .find("fn decode_name(words: &[u64; 8], out: &mut [u8; 32]) -> Option<usize> {")
            .expect("decode_name gone");
        let end = door[start..]
            .find("\nfn ")
            .map(|i| start + i)
            .expect("decode_name has no following fn");
        let body = &door[start..end];
        assert!(body.contains("position(|&b| b == 0)"));
        // One NUL-position scan and no tail scan — the dirty-tail
        // check `field[len..].iter().all(|&b| b == 0)` does not exist.
        assert_eq!(body.matches("position(|&b| b == 0)").count(), 1);
        assert!(
            !body.contains("field[len..]"),
            "decode_name gained a post-NUL tail check — R-RUNV-3 fixed"
        );
        // The precedent the pm decoder diverges from.
        let d3 = read_anchor(D3);
        let start = d3
            .find("pub const fn d3_wire_name_ok(name: &[u8; 32]) -> bool {")
            .expect("d3_wire_name_ok gone");
        let end = d3[start..].find("\n    let mut k").expect("tail scan gone");
        assert!(d3[start..start + end].contains("if name[j] != 0 {\n            return false;"));
        let vfs = read_anchor(VFS);
        assert!(vfs.contains("d3_wire_name_ok"));
    }

    /// R-RUNV-4 — argv[0] is caller-authored and empty entries are
    /// admissible: no `argv[0] == name` check exists anywhere on the
    /// door leg, and an all-zero field decodes `Some(0)`.
    #[test]
    fn note_argv0_uncorroborated_and_empty_entries_admitted() {
        let door = read_anchor(DOOR);
        // `argv[0]` appears only in comments — the door never
        // corroborates the staged argv[0] against the spawn name.
        assert_eq!(
            door.matches("argv[0]").count(),
            2,
            "argv[0] corroboration added — note resolves"
        );
        let mut out = [0u8; sc::SPAWN_ARG_BYTES];
        assert_eq!(
            sc::spawn_entry_decode(&[0u64; sc::SPAWN_ARG_FIELD_WORDS], &mut out),
            Some(0),
            "empty entry stopped decoding"
        );
        // envp has its shape rule (`=` at ≥1); argv has none.
        assert!(door.contains("text[..len].iter().position(|&b| b == b'=')"));
    }

    /// Verified sound — stage content is epoch-scoped: arm-time fixed
    /// counts, strict seq order, wholesale re-arm, commit through
    /// RUN's own leg, consumed-on-commit.
    #[test]
    fn verified_stage_content_and_commit_leg() {
        let door = read_anchor(DOOR);
        // Arm: preflight before any stage write; wholesale overwrite.
        let runv = door.find("fn op_runv(").expect("op_runv gone");
        let arm = door.find("stage.armed = true;").expect("arm write gone");
        let preflight = door
            .find("program_preflight(&name[..name_len], name_len)")
            .expect("arm-time preflight gone");
        assert!(runv < preflight && preflight < arm);
        for k in [
            "stage.args = args;",
            "stage.name = name;",
            "stage.next_seq = 0;",
            "stage.armed = true;",
        ] {
            assert!(door[runv..].contains(k), "op_runv arm missing {k}");
        }
        // Strict order + arm-time argv/envp split + commit leg.
        for k in [
            "seq != stage.next_seq || seq >= stage.total()",
            "if seq < argc {",
            "stage.args.envp[seq - argc]",
            "stage.next_seq += 1;",
            "spawn_named(&stage.name[..stage.name_len], stage.name_len, Some(&stage.args), pool)",
            "stage.lapse(); // the stage is consumed — committed or refused",
        ] {
            assert!(door.contains(k), "op_arg missing {k}");
        }
        // Deposits die on every message before any dispatch arm.
        let revoke = door.find("revoke_deposits(&out);").expect("revoke gone");
        let dispatch = door.find("let reply: u64 = match op {").expect("dispatch gone");
        assert!(revoke < dispatch);
    }

    /// Verified sound — DDENV delivery is unconditional and sealed:
    /// `env.args` stamped on the unconditional leg, the frame zeroed
    /// before the struct write, the child mapping read-only, the
    /// boot/RUN path passing `None`, and the child's typed reader
    /// corroborating both magics before lending `&'static DdenvArgs`.
    #[test]
    fn verified_ddenv_delivery_is_unconditional_and_sealed() {
        let loader = read_anchor(LOADER);
        // Scope to the DDENV leg — `write_bytes` is used on other
        // staged frames earlier in the file.
        let env_new = loader
            .find("let mut env = Ddenv::new();")
            .expect("Ddenv::new gone");
        let leg = &loader[env_new..];
        let stamp = leg.find("env.args = *a;").expect("args stamp gone");
        let zero = leg
            .find("core::ptr::write_bytes(SCRATCH as *mut u8, 0, 4096);")
            .expect("frame zero gone");
        let write = leg
            .find("core::ptr::write(SCRATCH as *mut Ddenv, env);")
            .expect("struct write gone");
        let map = leg
            .find("vspace_map_frame(stage, vspace_phys, DDENV_MAP_VADDR, 0)")
            .expect("read-only child map gone");
        assert!(
            stamp < zero && zero < write && write < map,
            "DDENV ordering: stamp → zeroed frame → write → RO map"
        );
        let main = read_anchor(MAIN);
        assert!(main.contains("spawn_driver_domain(") && main.contains("None,"));
        let rt = read_anchor(USERLAND_RT);
        for k in [
            "pub fn ddenv_args(ddenv_addr: u64) -> Option<&'static DdenvArgs>",
            "ddenv.args.magic == DDENV_ARGS_MAGIC",
            "ddenv.args.version == DDENV_ARGS_VERSION",
        ] {
            assert!(rt.contains(k), "ddenv_args missing {k}");
        }
        // Layout is the pinned v3 truth, not doc prose.
        use core::mem::offset_of;
        assert_eq!(ddenv::DDENV_VERSION, 3);
        assert_eq!(offset_of!(Ddenv, args), 1104);
        assert_eq!(core::mem::size_of::<Ddenv>(), 1632);
        assert_eq!(DdenvArgs::new().argc, 0);
    }

    /// Verified sound — wire closure and the `run fetch` consumer:
    /// reserved words refuse, ops past 0x7C hit unknown-op, both v3
    /// gates exist ahead of the version check, and argv[1]'s override
    /// is printable-bounded at mint and refused at the vfs door.
    #[test]
    fn verified_wire_closure_and_consumer_bounds() {
        let door = read_anchor(DOOR);
        for k in [
            "out.length as usize) < sc::SPAWN_RUNV_WORDS || out.words[7] != 0",
            "out.words[6] != 0\n        || out.words[7] != 0",
            "sc::SPAWN_OP_RUNV | sc::SPAWN_OP_ARG",
            "sc::SPAWN_ERR_UNSUPPORTED_VERSION",
        ] {
            assert!(door.contains(k), "wire gate missing {k}");
        }
        assert!(door.matches("epoch_ver < 3").count() >= 2);
        // The consumer: shell caps the burst; fetch's override dies
        // typed at the vfs door on traversal/interior-NUL shapes.
        let shell = read_anchor(SHELL);
        assert!(shell.contains("libveridian::syscalls::spawn_runv(ep, name, &argv[..argc], &[])"));
        let fetch = read_anchor(FETCH);
        assert!(fetch.contains("args.arg(1)") && fetch.contains("[FETCH] argv1="));
        // The wire codec keeps control bytes out of argv — nothing
        // unprintable reaches the console line.
        let mut field = [0u64; sc::SPAWN_ARG_FIELD_WORDS];
        assert!(!sc::spawn_entry_pack(b"a\x1bb", &mut field));
        // `../x` is legal printable wire text — traversal is refused
        // one door down, not here; pin the refusal site instead.
        let d3 = read_anchor(D3);
        assert!(d3.contains("if len == 2 && name[0] == b'.' && name[1] == b'.'"));
    }

    /// Deliverables: the review report, the ledger row at END, the
    /// sidecar with gate tails, the END decl, and successor_admits
    /// membership.
    #[test]
    fn deliverables_present() {
        let rep = read_anchor(REPORT_MD);
        for k in [
            "R-RUNV-1",
            "R-RUNV-2",
            "R-RUNV-3",
            "R-RUNV-4",
            "REVISE",
            "SPAWN-RUNV",
        ] {
            assert!(rep.contains(k), "review report missing {k}");
        }
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| spawn-runv-rev-1 |") || successor_admits(last),
            "spawn-runv-rev-1 is not the ledger END row"
        );
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        assert!(anchor_path(SIDECAR).exists());
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_rev_spawn_runv;").count(),
            1,
            "r_rev_spawn_runv declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_spawn_runv;"
                || successor_admits(last_mod.trim()),
            "r_rev_spawn_runv is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_rev_spawn_runv"),
            "MODS missing r_rev_spawn_runv"
        );
        assert!(
            successor_admits("| spawn-runv-rev-1 |"),
            "ROWS missing | spawn-runv-rev-1 |"
        );
    }
}
