//! r_rev_user_elf_args — lane `rev/user-elf-args`: hostile review of
//! the merged `feat/user-elf-args` lane (merge `938fc074` on
//! `hoplite/parion-f1e092d0`, lane commit `c40166ee` — first Track-U
//! argv/envp consumer: `user/echo` reads the pack-delivered
//! `DdenvArgs` off the entry-RDI page, prints `argv[0]=… argc=…
//! envc=…` + every argv/envp entry through SYS_PRINT, and exits
//! `argc` as the wire readback). Sidecar of record:
//! `kernel/logs/solo-integration/rev-user-elf-args.cmd.txt`. Merge
//! fidelity verified: `git diff c40166ee 938fc074` on every
//! lane-touched file is empty.
//!
//! Verdict SOUND — `0c/0M/1m/2n`. The attack surface re-derived:
//!
//!   * RUNV pack encoding VERIFIED — the door's `op_runv` gates the
//!     header shape (`SPAWN_RUNV_WORDS`, `w[7]` reserved-0), the
//!     counts (`argc` ∈ 1..=8, `envc` ∈ 0..=8), the sentinel-name
//!     funnel (`decode_name` refuses DONE/ERR/lapse words), and the
//!     arm-time preflight; `op_arg` enforces in-order `seq`,
//!     `spawn_entry_decode`'s strict shape (in-field NUL, printable
//!     prefix, zero tail — interior-NUL unrepresentable), the envp
//!     `=` at ≥1 rule, and the owner-scoped lapse discipline (any
//!     non-ARG owner op, ERR, CLOSE, re-RUNV, epoch end). Commit
//!     re-runs `program_preflight` inside `spawn_named` — no
//!     arm-to-commit TOCTOU. Client `spawn_runv` pre-validates the
//!     same bounds and checks each flow-control ACK's `next_seq`.
//!   * exit-code readback VERIFIED — `exit(argc.min(SPAWN_ARGV_MAX))`
//!     reaches the wire as `wait pid=N exited code=3` / `code=1` in
//!     the committed TCG log; pid numbering is internally consistent
//!     (8/9 behind the seven seed rows) and `[uart] claimed by 17`
//!     plus the absence of `[ECHO]` lines corroborate the held-ring
//!     claim exactly as the doc describes.
//!   * spawn_pool/sentinel interaction VERIFIED — RUNV names ride
//!     the same `decode_name` mint refusal and the
//!     `proc_table::record` `name_field_pull_safe` funnel; no new
//!     pull-sentinel surface.
//!
//! Findings:
//!
//!   m-UEA-REV-1 (m) — overstated wire observability: the runner
//!            header claims `run echo a b` attests
//!            `[ECHO] argv[0]=echo argc=3` + `[ECHO] env[0]=ECHO_V=lit`
//!            "on the wire under this unclaimed-COM1 profile", and
//!            track_u10's echo token binding repeats "blk-conf-profile
//!            leaves COM1 unclaimed — SYS_PRINT is wire-direct". Both
//!            are false at this base — the lane's own committed logs
//!            carry `[uart] claimed by 17` and its doc pins the held
//!            ring. CHAIN_Q gates the right wire-visible half, so the
//!            gate is sound; the overstatement is comment text plus
//!            two never-matching `[ECHO]` detail greps.
//!   n-UEA-REV-1 (n) — the committed `track-u-corr2-tcg.log` +
//!            `.cmd.txt` pair records a run that starved at the UART
//!            claim (the `[CONSOLE] irq4 armed` injection trigger is
//!            held-ring): zero of the scripted session executed, yet
//!            the cmd.txt `script=` inventory narrates the full
//!            choreography as a run record. The doc discloses the
//!            drift honestly, but the artifact pair misleads.
//!   n-UEA-REV-2 (n) — on a bare-RUN spawn echo exits 0 quietly: a v3
//!            page's zeroed `DdenvArgs` (argc=0) passes `ddenv_args`,
//!            so `argv[0]=? argc=0` + `exited code=0` reads as a clean
//!            run rather than the doc's fail-loud arms. echo is only
//!            reachable through `run`/RUNV today — recorded so the
//!            quiet-success path stays visible.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const ECHO: &str = "user/echo/src/main.rs";
    const SPAWN_DOOR: &str = "pm/src/spawn_door.rs";
    const SPAWN_POOL: &str = "pm/src/spawn_pool.rs";
    const PROC_TABLE: &str = "pm/src/proc_table.rs";
    const PM_LOADER: &str = "pm/src/pm_loader.rs";
    const SPAWN_CONTRACT: &str = "shared/src/spawn_contract.rs";
    const DDENV: &str = "shared/src/ddenv.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const LIBV: &str = "libveridian/src/syscalls.rs";
    const SHELL: &str = "shell/src/main.rs";
    const RUNNER: &str = "tools/run-u-corr2-tcg.sh";
    const TU10: &str = "kernel/tests/r01a-host/src/track_u10.rs";
    const VFS: &str = "vfs_server/src/main.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const SERIAL: &str = "kernel/logs/track-u-elf-args/logs/track-u-echo.serial.log";
    const CORR2_LOG: &str = "kernel/logs/track-u-elf-args/logs/track-u-corr2-tcg.log";
    const CORR2_CMD: &str = "kernel/logs/track-u-elf-args/logs/track-u-corr2-tcg.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-user-elf-args.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// VERIFIED: the RUNV arm's header gates and the ARG push's strict
    /// seq/decode/envp discipline — bounds, interior-NUL (a dirty tail
    /// refuses), and the count-vs-pushes desync all fail typed.
    #[test]
    fn sound_runv_arg_wire_gates() {
        let sc = flat(&read_anchor(SPAWN_CONTRACT));
        for token in [
            "SPAWN_OP_RUNV:u64=0x7B",
            "SPAWN_OP_ARG:u64=0x7C",
            "SPAWN_ARGV_MAX:usize=8",
            "SPAWN_ENVP_MAX:usize=8",
            "SPAWN_ARG_BYTES:usize=32",
        ] {
            assert!(sc.contains(token), "spawn_contract missing {token}");
        }
        // spawn_entry_decode: in-field NUL sets the length, printable
        // prefix, zero tail — an interior-NUL entry is malformed.
        for token in [
            "letlen=bytes.iter().position(|&b|b==0)?;",
            "for&bin&bytes[..len]{if!(0x20..=0x7e).contains(&b){returnNone;}}",
            "ifbytes[len..].iter().any(|&b|b!=0){returnNone;}",
        ] {
            assert!(sc.contains(token), "spawn_entry_decode weakened: {token}");
        }
        let door = flat(&read_anchor(SPAWN_DOOR));
        // op_runv: header shape (length + reserved w7), count caps,
        // arm-time preflight, fresh stage.
        for token in [
            "fnop_runv(out:&RecvOutput",
            "(out.lengthasusize)<sc::SPAWN_RUNV_WORDS||out.words[7]!=0",
            "argc<1||argc>sc::SPAWN_ARGV_MAXasu64||envc>sc::SPAWN_ENVP_MAXasu64",
            "stage.next_seq=0;",
            "stage.armed=true;",
            "sc::spawn_reply(sc::SPAWN_OP_ACK,argc+envc)",
        ] {
            assert!(door.contains(token), "op_runv gate missing {token}");
        }
        // op_arg: armed+shape, strict seq, decode, envp `=` at >=1,
        // slot writes bounded by the armed counts, flow-control ACK,
        // commit through RUN's own leg, stage consumed.
        for token in [
            "fnop_arg(out:&RecvOutput",
            "seq!=stage.next_seq||seq>=stage.total()",
            "sc::spawn_entry_decode(&field,&muttext)",
            "!eq.is_some_and(|p|p>=1)",
            "stage.args.argv[seq][..len].copy_from_slice(&text[..len]);",
            "stage.args.envp[seq-argc][..len].copy_from_slice(&text[..len]);",
            "sc::spawn_reply(sc::SPAWN_OP_ACK,stage.next_seqasu64)",
            "spawn_named(&stage.name[..stage.name_len],stage.name_len,Some(&stage.args),pool)",
        ] {
            assert!(door.contains(token), "op_arg gate missing {token}");
        }
        // Owner-scoped lapse: a bound owner's non-ARG op abandons the
        // stage; HELLO/CLOSE lapse it; ArgStage::total is the armed
        // counts' sum.
        for token in [
            "ifop!=sc::SPAWN_OP_ARG{stage.lapse();}",
            "fntotal(&self)->usize{self.args.argcasusize+self.args.envcasusize}",
        ] {
            assert!(door.contains(token), "stage discipline missing {token}");
        }
        // The commit leg re-runs preflight at commit time — no
        // arm-to-commit TOCTOU on the member resolve/demand bound.
        let spawn_named_at = door.find("fnspawn_named(").expect("spawn_named missing");
        let commit = &door[spawn_named_at..];
        assert!(
            commit.contains("letprogram=matchprogram_preflight(name,name_len)"),
            "commit leg no longer re-runs preflight — arm/commit desync"
        );
    }

    /// VERIFIED: the sentinel-name funnel is total for RUNV names too —
    /// the RUN/RUNV `decode_name` mint refusal plus the
    /// `proc_table::record` pull-safe funnel (seed replays included)
    /// keep a sentinel-shaped name word off the LIST/STATUS pull.
    #[test]
    fn sound_sentinel_name_funnel() {
        let door = flat(&read_anchor(SPAWN_DOOR));
        assert!(
            door.contains(
                "for&win&words[1..5]{ifw==sc::SPAWN_OP_DONE||w==sc::SPAWN_OP_ERR||is_lapse_word(w){returnNone;}}"
            ),
            "decode_name lost the sentinel-name refusal"
        );
        let pt = flat(&read_anchor(PROC_TABLE));
        assert!(
            pt.contains("if!name_field_pull_safe(&field){return0;}"),
            "proc_table::record lost the pull-safe funnel"
        );
        let pool = read_anchor(SPAWN_POOL);
        // The compile-time pull-safety sweep over every stageable
        // budget word is still in place.
        assert!(
            pool.contains("budget_word_pull_safe") && pool.contains("const _: ()"),
            "spawn_pool pull-safety const proof missing"
        );
    }

    /// VERIFIED: the exit-code readback is correct and the live TCG
    /// evidence is real and honestly scoped — the committed serial log
    /// carries the wire verdicts (argc=3 and argc=1), `[uart] claimed
    /// by` corroborates the held-ring claim, and no `[ECHO]` line is
    /// on the wire (they ride the held ring exactly as documented).
    #[test]
    fn sound_exit_readback_and_evidence() {
        let echo = flat(&read_anchor(ECHO));
        for token in [
            "letcode=args.argc.min(SPAWN_ARGV_MAXasu32)asi32;",
            "exit(code)",
            "corroborate_ddenv_zero(rdi)",
            "ddenv_args(rdi)",
        ] {
            assert!(echo.contains(token), "echo readback shape missing {token}");
        }
        let log = read_anchor(SERIAL);
        for needle in [
            "[uart] claimed by",
            "export ECHO_V=lit",
            "run echo a b",
            "spawned echo pid=",
            "exited code=3",
            "exited code=1",
        ] {
            assert!(log.contains(needle), "serial evidence missing {needle:?}");
        }
        // argv readback is wire-bound: each `spawned` ACK precedes its
        // `exited` verdict, pid-matched.
        let spawn_at = log.find("spawned echo pid=").expect("no spawn ACK");
        let exit_at = log.find("exited code=3").expect("no exit readback");
        assert!(spawn_at < exit_at, "readback precedes spawn ACK");
        // The held-ring claim is real: no SYS_PRINT [ECHO] marker is
        // on this wire — the profile claimed COM1.
        assert!(
            !log.contains("[ECHO]"),
            "serial log carries [ECHO] — the held-ring claim is false"
        );
    }

    /// VERIFIED: the delivery half — `ddenv_args` gates the page header
    /// AND the args block's own magic/version, `arg`/`env` are
    /// count-bounded `None`-returning reads (never a panic), the
    /// loader stamps the staged block for RUNV and the zeroed honest
    /// record for RUN, and the client-side `spawn_runv` pre-validates
    /// every bound before the first wire word.
    #[test]
    fn sound_ddenv_delivery_and_client() {
        let urt = flat(&read_anchor(URT));
        assert!(
            urt.contains(
                "ddenv.magic==DDENV_MAGIC&&ddenv.version==DDENV_VERSION&&ddenv.args.magic==DDENV_ARGS_MAGIC&&ddenv.args.version==DDENV_ARGS_VERSION"
            ),
            "ddenv_args lost a magic/version gate"
        );
        let dd = flat(&read_anchor(DDENV));
        for token in [
            "ifi>=self.argc{returnNone;}",
            "ifi>=self.envc{returnNone;}",
            "field.iter().position(|&b|b==0)",
            "core::str::from_utf8(&field[..len])",
        ] {
            assert!(dd.contains(token), "DdenvArgs read weakened: {token}");
        }
        let loader = flat(&read_anchor(PM_LOADER));
        for token in ["letmutenv=Ddenv::new();", "ifletSome(a)=args{env.args=*a;}"] {
            assert!(loader.contains(token), "loader stamp weakened: {token}");
        }
        let libv = flat(&read_anchor(LIBV));
        for token in [
            "ifargv.is_empty()||argv.len()>sc::SPAWN_ARGV_MAX||envp.len()>sc::SPAWN_ENVP_MAX||name.len()>sc::SPAWN_MAX_NAME_BYTES",
            "total!=(argv.len()+envp.len())asu64",
            "ifpayload!=seq{returnout.words[0];}",
        ] {
            assert!(libv.contains(token), "spawn_runv client gate missing {token}");
        }
        let shell = flat(&read_anchor(SHELL));
        for token in [
            "argv[0]=name.as_bytes()",
            "spawn_runv(ep,name,&argv[..argc],&envp[..envc])",
        ] {
            assert!(shell.contains(token), "shell run staging missing {token}");
        }
    }

    /// The current runner and Track U binding make no claim that
    /// post-claim `[ECHO]` SYS_PRINT output reaches COM1.
    #[test]
    fn defect_m_uea_rev1_unclaimed_com1_overclaim() {
        let runner = read_anchor(RUNNER);
        assert!(
            !runner.contains("unclaimed-COM1 profile"),
            "runner header still claims wire attestation on an unclaimed profile"
        );
        let tu10 = read_anchor(TU10);
        assert!(
            !tu10.contains("unclaimed"),
            "u10 binding comment still claims COM1 unclaimed on this profile"
        );
    }

    /// The old corr2 log has no scripted session, and its command
    /// record explicitly labels the unexecuted choreography.
    #[test]
    fn defect_n_uea_rev1_dead_corr2_run_record() {
        let log = read_anchor(CORR2_LOG);
        assert!(
            !log.contains("veridian>"),
            "corr2 log shows a shell session — reassess this finding"
        );
        let cmd = read_anchor(CORR2_CMD);
        assert!(
            cmd.contains("starved") || cmd.contains("no scripted session"),
            "corr2 .cmd.txt does not disclose the starved run"
        );
    }

    /// Echo distinguishes a no-argv RUN spawn from the one-argument
    /// RUNV echo command before reporting the argc readback.
    #[test]
    fn defect_n_uea_rev2_run_spawn_quiet_success() {
        let f = flat(&read_anchor(ECHO));
        assert!(
            f.contains("reason=no-argv") || f.contains("argc==0"),
            "echo still exits 0 quietly on a no-argv (RUN) spawn"
        );
    }

    #[test]
    fn defect_post_wavec_corr2_trigger_is_wire_invisible() {
        let log = read_anchor(CORR2_LOG);
        assert!(log.contains("[uart] claimed by"));
        assert!(!log.contains("[CONSOLE] irq4 armed"));
        let runner = read_anchor(RUNNER);
        assert!(
            !runner.contains("wait_marker \"$iter_log\" \"[CONSOLE] irq4 armed\""),
            "the LF feed waits for a held-ring SYS_PRINT marker absent from COM1"
        );
        let live = read_anchor("tools/check-boot-smoke.sh");
        assert!(live.contains("wire_has \"U3WIRE\""));
        assert!(live.contains("printf '\\n' >&8"));
        assert!(runner.contains("exit 2"), "retired lane must fail closed");
    }

    #[test]
    fn defect_post_wavec_corr2_chains_require_retired_reap_events() {
        assert!(!read_anchor(SPAWN_DOOR).contains("pm epoch reclaimed dead-tid"));
        assert!(!read_anchor(VFS).contains("d3 session reaped"));
        assert!(!read_anchor(TMPFS).contains("d3 session reaped"));
        let runner = read_anchor(RUNNER);
        for marker in [
            "\"[SPAWN] pm epoch reclaimed dead-tid\"",
            "\"[VFS] d3 session reaped\"",
            "\"[TMPFS] d3 session reaped\"",
        ] {
            assert!(
                !runner.contains(marker),
                "corr2 still requires an event removed from the current guest: {marker}"
            );
        }
    }

    /// Post-review census truth: the reviewed template's central-table
    /// key stands, and this pin file joins the `users` census (99) with
    /// the lane's TRACK-U row (468).
    #[test]
    fn census_cells_at_post_review_truth() {
        assert_eq!(
            crate::expected_count("user/echo/src/main.rs"),
            149, /* Re-aim (echo-envp-argc0): +32 — `--envp` scan + argc0 code-9 arms */
            // Re-aim (corr-user-elf-args-r1): -> 117. (absorbed: 112)
            "user/echo LoC census drifted"
        ); /* Re-aim (rev-user-elf-args): this pin file joins the census */
        let track = read_anchor(TRACKER);
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* heal (w25-heal-derived, r_rev_user_elf_args::census_cells_at_post_review_truth): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }

    /// Deliverables per lane convention: MODS/ROWS sorted admits,
    /// lib.rs END decl, TRACK-U END row, sidecar shape.
    #[test]
    fn lane_bookkeeping() {
        assert!(
            successor_admits("pub mod r_rev_user_elf_args;"),
            "MODS missing"
        );
        assert!(successor_admits("| rev-user-elf-args |"), "ROWS missing");
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_user_elf_args;"
                || crate::successor_admits(last_mod.trim()),
            "r_rev_user_elf_args must be the lib.rs END decl or a successor"
        );
        let tracker = read_anchor(TRACKER);
        let last_row = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no table rows in TRACK-U");
        assert!(
            last_row.starts_with("| rev-user-elf-args |")
                || crate::successor_admits(last_row.trim()),
            "rev-user-elf-args row must close the ledger or a successor (found: {last_row})"
        );
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(
            sc.contains("rev/user-elf-args"),
            "sidecar missing branch name"
        );
    }
}
