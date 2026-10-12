//! Track-U Wave B1 (spawn-runv): `SPAWN_OP_RUNV` + the staged
//! `SPAWN_OP_ARG` push sequence — argv/envp transport for pm-spawned
//! programs.
//!
//! What the pins prove without booting:
//!
//!   * the wire surface is the contract's own staged-word discipline:
//!     RUNV (`0x7B`) is `[op, name_w0..w3, argc, envc]` with `w[7]`
//!     reserved-0; ARG (`0x7C`) is `[op, seq, str_w0..w3]` — one
//!     bounded string field per push, `seq` strictly in order — the
//!     reverse-direction mirror of the NEXT pull (the 8-word request
//!     budget cannot carry an inline argv block, and a deposited
//!     frame would run a second trust path beside `revoke_deposits`);
//!   * the hard caps are named consts and typed: `SPAWN_ARGV_MAX`,
//!     `SPAWN_ENVP_MAX`, `SPAWN_ARG_BYTES`, `SPAWN_ARG_FIELD_WORDS`,
//!     `SPAWN_RUNV_WORDS`, `SPAWN_ARG_WORDS`; `spawn_entry_pack` /
//!     `spawn_entry_decode` pin the entry shape (in-field NUL,
//!     printable ASCII, zero tail) with typed refusal round-trips;
//!   * the door arm refuses before arming — RUNV runs RUN's own
//!     arm-time preflight (name decode → member resolve → ELF demand
//!     bound), bounds-checks `argc ∈ 1..=ARGV_MAX`,
//!     `envc ≤ ENVP_MAX`, the full header present, reserved word
//!     zero — every malformed shape is the typed `malformed` refusal
//!     and the stage lapses: never a partial spawn;
//!   * the commit re-enters RUN's own leg (`spawn_named` → the same
//!     band acquire / spawn / record / `ACK|pid`), delivery extends
//!     the channel the child already reads (DDENV v3 + `DdenvArgs`,
//!     not a parallel transport), and `epoch_ver < 3` refuses
//!     `unsupported-version`;
//!   * the lapse rules mirror the pull's: a non-ARG op abandons the
//!     stage, any ERR reply lapses it, CLOSE/HELLO close it;
//!   * the consumer is real: `shell`'s `run <name> [args...]` rides
//!     `libveridian::syscalls::spawn_runv`, and `user/fetch` reads
//!     `argv[1]` as its path override through
//!     `userland_rt::ddenv_args`.

#[cfg(test)]
mod tests {
    use crate::ddenv::{self, Ddenv, DdenvArgs};
    use crate::source_pins::read_anchor;
    use crate::spawn_contract as sc;

    const DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (pm-domain): init->pm move
    const LOADER: &str = "init/src/loader.rs";
    const MAIN: &str = "init/src/main.rs";
    const SYSCALLS: &str = "libveridian/src/syscalls.rs";
    const USERLAND_RT: &str = "userland_rt/src/lib.rs";
    const SHELL: &str = "shell/src/main.rs";
    const FETCH: &str = "user/fetch/src/main.rs";

    // ── the wire surface ──────────────────────────────────────────

    #[test]
    fn runv_wire_shape_typed() {
        // The v3 pair continues the sequence past BUDGET — the
        // D3_OP_CLOSE precedent, never a reshuffle.
        assert_eq!(sc::SPAWN_OP_RUNV, 0x7B);
        assert_eq!(sc::SPAWN_OP_ARG, 0x7C);
        assert_eq!(
            sc::SPAWN_REQUEST_OPS_V3,
            [sc::SPAWN_OP_RUNV, sc::SPAWN_OP_ARG]
        );
        for op in sc::SPAWN_REQUEST_OPS_V3 {
            assert!(op > *sc::SPAWN_REPLY_OPS_V1.iter().max().unwrap());
            assert!(!sc::SPAWN_REQUEST_OPS_V1.contains(&op));
        }
        // The contract serves v3; the window floor stays 1.
        assert_eq!(sc::SPAWN_VERSION, 4);
        assert_eq!(sc::SPAWN_VERSION_MIN, 1);
        assert_eq!(sc::SPAWN_VERSION_MAX, 4);
        assert_eq!(sc::spawn_negotiate_version(1, 3), Some(3));
        assert_eq!(sc::spawn_negotiate_version(2, 2), Some(2));
        // The hard caps are named and bounded by the wire budget.
        assert_eq!(sc::SPAWN_ARGV_MAX, 8);
        assert_eq!(sc::SPAWN_ENVP_MAX, 8);
        assert_eq!(sc::SPAWN_ARG_BYTES, 32);
        assert_eq!(sc::SPAWN_ARG_FIELD_WORDS, 4);
        assert_eq!(sc::SPAWN_RUNV_WORDS, 7);
        assert_eq!(sc::SPAWN_ARG_WORDS, 6);
        // `[op, name_w0..w3, argc, envc, rsvd]` fills a request word
        // exactly; an ARG push is `[op, seq, str_w0..w3, rsvd×2]`.
        assert_eq!(sc::SPAWN_RUNV_WORDS + 1, 8);
        assert_eq!(sc::SPAWN_ARG_WORDS + 2, 8);
        // A full v3 burst stays inside the epoch's word discipline:
        // 1 RUNV + up to 16 ARGs, each exactly one call.
        assert!(sc::SPAWN_ARGV_MAX + sc::SPAWN_ENVP_MAX <= 16);
    }

    #[test]
    fn entry_field_codec_is_strict() {
        // Round-trip a real entry.
        let mut field = [0u64; sc::SPAWN_ARG_FIELD_WORDS];
        assert!(sc::spawn_entry_pack(b"hello.txt", &mut field));
        let mut out = [0u8; sc::SPAWN_ARG_BYTES];
        let n = sc::spawn_entry_decode(&field, &mut out).unwrap();
        assert_eq!(&out[..n], b"hello.txt");
        // Empty entry is legal (a zeroed field decodes len 0).
        let zfield = [0u64; sc::SPAWN_ARG_FIELD_WORDS];
        assert_eq!(sc::spawn_entry_decode(&zfield, &mut out), Some(0));
        // Refusals: over-cap length, embedded NUL pre-boundary,
        // non-printable byte, dirty tail past the NUL.
        assert!(!sc::spawn_entry_pack(
            &[b'x'; sc::SPAWN_ARG_BYTES],
            &mut field
        ));
        assert!(!sc::spawn_entry_pack(b"a\x01b", &mut field));
        let mut bad = field;
        bad[3] = 1; // byte past the string's NUL — tail must stay 0
        assert_eq!(sc::spawn_entry_decode(&bad, &mut out), None);
        let mut nonascii = [0u64; sc::SPAWN_ARG_FIELD_WORDS];
        nonascii[0] = 0x80 | (b'=' as u64) << 8;
        assert_eq!(sc::spawn_entry_decode(&nonascii, &mut out), None);
        // A 31-byte entry at the boundary packs; 32 refuses.
        assert!(sc::spawn_entry_pack(
            &[b'y'; sc::SPAWN_ARG_BYTES - 1],
            &mut field
        ));
    }

    // ── the door arm ──────────────────────────────────────────────

    #[test]
    fn door_runv_arm_bounds_before_arm() {
        let door = read_anchor(DOOR);
        // RUNV preflight refuses a complete-short header and set
        // reserved words BEFORE any stage state is written.
        assert!(door.contains("out.length as usize) < sc::SPAWN_RUNV_WORDS"));
        assert!(door.contains("out.words[7] != 0"));
        // The count caps are the typed refusal — `argc` carries
        // argv[0], so zero is malformed, never an argv-less spawn.
        assert!(door.contains("argc < 1"));
        assert!(door.contains("argc > sc::SPAWN_ARGV_MAX as u64"));
        assert!(door.contains("envc > sc::SPAWN_ENVP_MAX as u64"));
        // RUN's arm-time preflight runs before the arm — a refused
        // program never stages.
        assert!(door.contains("program_preflight(&name[..name_len], name_len)"));
        // The ARG push validates the stage is armed, the wire is
        // complete, the reserved words are clear, seq is in order,
        // and the field decodes — every failure lapses.
        assert!(door.contains("!stage.armed"));
        assert!(door.contains("out.length as usize) < sc::SPAWN_ARG_WORDS"));
        assert!(door.contains("seq != stage.next_seq"));
        assert!(door.contains("sc::spawn_entry_decode(&field, &mut text)"));
        // envp entries carry `NAME=value` — `=` at position ≥1.
        assert!(door.contains("b'='"));
        assert!(door.contains("p >= 1"));
        // The final push commits through RUN's leg verbatim — the
        // same band acquire, record, and `ACK|pid` reply.
        assert!(door.contains(
            "spawn_named(&stage.name[..stage.name_len], stage.name_len, Some(&stage.args), pool)"
        ));
        // The lapse rules mirror the pull's, in both directions —
        // Re-aim (spawn-runv-r1-corr): sender-scoped post R-RUNV-1.
        assert!(
            door.contains("op != sc::SPAWN_OP_ARG {\n                            stage.lapse();")
        );
        assert!(door.contains("owned_epoch && reply & 0xffff_ffff == sc::SPAWN_OP_ERR {\n                stage.lapse();")); // Re-aim (door9-corr): the non-ARG lapse moved behind the

        // The v3 pair gates under epoch negotiation.
        assert!(door.matches("epoch_ver < 3").count() >= 2);
        assert!(door.contains("sc::SPAWN_ERR_UNSUPPORTED_VERSION"));
        // The caller-class gate covers RUNV/ARG on their own arm —
        // the pinned RUN|KILL|BUDGET line stands verbatim above it.
        assert!(door.contains("sc::SPAWN_OP_RUNV | sc::SPAWN_OP_ARG"));
        assert!(door.contains("SPAWN_ERR_FORBIDDEN"));
    }

    // ── delivery: DDENV v3, the child's own channel ───────────────

    #[test]
    fn ddenv_v3_args_block_typed() {
        use core::mem::offset_of;
        assert_eq!(ddenv::DDENV_VERSION, 3);
        assert_eq!(ddenv::DDENV_ARGS_MAGIC, u32::from_le_bytes(*b"ARGV"));
        assert_eq!(ddenv::DDENV_ARGS_VERSION, 1);
        assert_eq!(offset_of!(Ddenv, args), 1104);
        assert_eq!(core::mem::size_of::<DdenvArgs>(), 16 + 512);
        assert_eq!(core::mem::size_of::<Ddenv>(), 1632);
        assert!(core::mem::size_of::<Ddenv>() <= 4096);
        // The stamped-empty block reads honestly: argc 0 means
        // spawned-without-argv, and `arg`/`env` refuse out of count.
        let a = DdenvArgs::new();
        assert_eq!(a.magic, ddenv::DDENV_ARGS_MAGIC);
        assert_eq!(a.argc, 0);
        assert_eq!(a.arg(0), None);
        assert_eq!(a.env(0), None);
        // A populated block decodes — the same fields the wire
        // carried are the fields the child reads.
        let mut b = DdenvArgs::new();
        b.argc = 2;
        b.argv[0][..5].copy_from_slice(b"fetch");
        b.argv[1][..9].copy_from_slice(b"hello.txt");
        b.envc = 1;
        b.envp[0][..5].copy_from_slice(b"K=V12");
        assert_eq!(b.arg(0), Some("fetch"));
        assert_eq!(b.arg(1), Some("hello.txt"));
        assert_eq!(b.arg(2), None);
        assert_eq!(b.env(0), Some("K=V12"));
    }

    #[test]
    fn delivery_path_stamps_the_block() {
        let loader = read_anchor(LOADER);
        // The 4th param carries the staged block; the DDENV leg
        // stamps it into `env.args` ahead of the page write.
        assert!(loader.contains("args: Option<&DdenvArgs>"));
        assert!(loader.contains("env.args = *a;"));
        // The boot-arm call site passes `None` — RUN/boot/claim
        // spawns keep the stamped-empty block.
        let main = read_anchor(MAIN);
        assert!(main.contains("spawn_driver_domain(") && main.contains("None,"));
        // The typed reader corroborates page + block before lending
        // the reference out.
        let rt = read_anchor(USERLAND_RT);
        assert!(rt.contains("pub fn ddenv_args(ddenv_addr: u64) -> Option<&'static DdenvArgs>"));
        assert!(rt.contains("ddenv.args.magic == DDENV_ARGS_MAGIC"));
        assert!(rt.contains("ddenv.args.version == DDENV_ARGS_VERSION"));
    }

    // ── the client builder and the real consumer ──────────────────

    #[test]
    fn spawn_runv_builder_and_consumers() {
        let lib = read_anchor(SYSCALLS);
        assert!(lib.contains("pub fn spawn_runv("));
        // The builder walks the contract's own sequence: RUNV header,
        // then one ARG per staged entry in seq order, replies checked.
        assert!(lib.contains("msg.words[0] = sc::SPAWN_OP_RUNV;"));
        assert!(lib.contains("amsg.words[0] = sc::SPAWN_OP_ARG;"));
        assert!(lib.contains("amsg.words[1] = seq;"));
        assert!(lib.contains("sc::spawn_entry_pack(entry, &mut afield)"));
        // The shell's `run` is the RUNV transport's real consumer.
        let shell = read_anchor(SHELL);
        assert!(shell.contains("program_launch::run(\n        &mut ProgramLaunchNative, ep, wire_name, tmp_name.is_some(), bare,\n        &argv[..argc], &envp[..envc], outer_end," /* Re-aim (shell-envp): run stages the envp table */));
        assert!(shell.contains("tail.split(' ').filter(|t| !t.is_empty())"));
        // user/fetch reads argv[1] over the DDENV args block.
        let fetch = read_anchor(FETCH);
        assert!(fetch.contains("ddenv_args(rdi)"));
        assert!(fetch.contains("args.arg(1)"));
    }
}
