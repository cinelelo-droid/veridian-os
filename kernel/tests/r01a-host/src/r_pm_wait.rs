//! Track-U Wave B3 (pm-wait): the pm `wait` readback — the
//! exit-code story's user-facing half
//! (docs/plans/PLAN-TRACKU-NEXT.md).
//!
//! What the pins prove without booting:
//!
//!   * the wire is UNCHANGED — no `SPAWN_OP_WAIT`, `SPAWN_VERSION`
//!     stays 3, the request band still ends at ARG `0x7C`: STATUS
//!     already serves `ACK|1` + the one-row pull whose word 1 packs
//!     `state | exit_code<<32` (ADR-0013), and STATUS is itself a
//!     sweep entry point, so polling it IS the fabric's honest wait
//!     — no blocking primitive exists that the reply-bound door
//!     could honor;
//!   * `userland_rt::spawn_wait` is the shared client leg — a
//!     `SPAWN_WAIT_POLLS`-bounded loop of deadline-armed STATUS +
//!     `SPAWN_ROW_WORDS` NEXT drains under `spawn_pull_word` /
//!     `pull_bounded`, `yield_now` between polls, verdicts
//!     `Exited(code)`/`Killed(code)`/`Faulted(code)`/`Running`/
//!     `Refused(err)`/`Lapsed`;
//!   * the shell's `run` waits on the same bound epoch and prints
//!     `wait pid=N <class> [code=C]` in one write — a nonzero,
//!     faulted, or killed exit marks `fail()` so `$?`/`&&`/`||`
//!     read a failure exit as a failure; `pm_row_print` splits the
//!     packed word so `status`/`ps` rows carry `code=` too;
//!   * `user/bye` takes `argv[1]` as an exit-code override —
//!     `run bye 7` exercises the nonzero leg end-to-end;
//!   * pm's door doc names STATUS the wait surface's server leg;
//!     STATUS stays outside the pm-designated caller-class gate so
//!     any bound holder may wait.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::spawn_contract as sc;

    const URT: &str = "userland_rt/src/lib.rs";
    const SHELL: &str = "shell/src/main.rs";
    const DOOR: &str = "pm/src/spawn_door.rs";
    const BYE: &str = "user/bye/src/main.rs";
    const CONTRACT: &str = "shared/src/spawn_contract.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/pm-wait.cmd.txt";
    const DESIGN_DOC: &str = "docs/tracku/PM-WAIT.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// The wire is unchanged — wait rides the existing STATUS pull;
    /// no new op, no version bump, no manifest row.
    #[test]
    fn wire_unchanged_status_is_the_wait_surface() {
        let contract = read_anchor(CONTRACT);
        assert!(
            !contract.contains("SPAWN_OP_WAIT"),
            "a WAIT op appeared on the spawn wire — the lane reuses STATUS"
        );
        let door = read_anchor(DOOR);
        assert!(
            !door.contains("SPAWN_OP_WAIT"),
            "the door grew a WAIT arm — the lane reuses STATUS"
        );
        // Band + version at B1 truth.
        assert_eq!(sc::SPAWN_OP_STATUS, 0x73);
        assert_eq!(sc::SPAWN_OP_NEXT, 0x74);
        assert_eq!(sc::SPAWN_OP_DONE, 0x78);
        assert_eq!(sc::SPAWN_OP_ARG, 0x7C);
        assert_eq!(sc::SPAWN_VERSION, 3);
        assert_eq!(sc::SPAWN_ROW_WORDS, 6);
        // Row word 1 packs `state | code<<32` — the readback field.
        assert_eq!(sc::SPAWN_STATE_LIVE, 1);
        assert_eq!(sc::SPAWN_STATE_EXITED, 2);
        assert_eq!(sc::SPAWN_STATE_KILLED, 3);
        assert_eq!(sc::SPAWN_STATE_FAULTED, 4);
        let pt = read_anchor("pm/src/proc_table.rs");
        assert!(
            pt.contains("row.state | (row.exit_status << 32)"),
            "proc row word 1 lost the `state | code<<32` packing"
        );
    }

    /// `userland_rt::spawn_wait` is the bounded STATUS readback.
    #[test]
    fn spawn_wait_is_bounded_status_poll() {
        let urt = read_anchor(URT);
        let f = flat(&urt);
        for needle in [
            "pubenumSpawnWait{",
            "Exited(u64),",
            "Killed(u64),",
            "Faulted(u64),",
            "Running,",
            "Refused(u64),",
            "Lapsed,",
            "pubconstSPAWN_WAIT_POLLS:u32=256;",
            "pubfnspawn_wait(ep:u64,pid:u64)->SpawnWait",
        ] {
            assert!(f.contains(needle), "userland_rt missing `{needle}`");
        }
        // The poll body: deadline-armed STATUS, the NEXT drain under
        // the spawn alphabet's bounded pull, the word-1 split, a
        // yield between polls, the honest bound-out verdict.
        for needle in [
            "spawn_contract::SPAWN_OP_STATUS",
            "spawn_contract::SPAWN_OP_NEXT",
            "spawn_contract::SPAWN_ROW_WORDS",
            "spawn_pull_word",
            "pull_bounded(",
            "row[1]&0xFFFF_FFFF",
            "row[1]>>32",
            "SpawnWait::Exited(code)",
            "SpawnWait::Killed(code)",
            "SpawnWait::Faulted(code)",
            "SpawnWait::Refused(tcode)",
            "SpawnWait::Running",
            "yield_now();",
            "is_lapse_word(reply)",
        ] {
            assert!(f.contains(needle), "spawn_wait body missing `{needle}`");
        }
    }

    /// The shell's `run` waits on the bound epoch and reports the
    /// terminal class + code; `status`/`ps` rows split the packed
    /// word so a failure exit is distinguishable everywhere.
    #[test]
    fn run_waits_and_reports_the_exit_code() {
        let shell = read_anchor(SHELL);
        let f = flat(&shell);
        for needle in [
            "pm_wait_report(con,ep,payload)",
            "fnpm_wait_report(con:u64,ep:u64,pid:u64)",
            "spawn_wait(ep,pid)",
            "spawn_wait,",
            "SpawnWait",
            "\"waitpid=\"",
            "b\"exitedcode=\"",
            "b\"faultedcode=\"",
            "b\"killedcode=\"",
            "b\"running\\r\\n\"",
            "b\"refused\"",
            "b\"lapsed\\r\\n\"",
        ] {
            assert!(f.contains(needle), "shell missing `{needle}`");
        }
        // The failure arms mark CMD_FAILED — `$?` reads a failure.
        let body_start = shell
            .find("fn pm_wait_report")
            .expect("pm_wait_report gone");
        let body = &shell[body_start..body_start + 2600];
        for needle in [
            "SpawnWait::Exited(code)",
            "if code != 0",
            "fail();",
            "SpawnWait::Faulted(code)",
            "SpawnWait::Killed(code)",
            "SpawnWait::Running",
            "SpawnWait::Refused(code)",
            "SpawnWait::Lapsed",
        ] {
            assert!(body.contains(needle), "pm_wait_report missing `{needle}`");
        }
        // A nonzero `exited` code marks fail; `running` does not.
        let ex = body.find("SpawnWait::Exited").unwrap();
        let ex_arm = &body[ex..ex + 700];
        assert!(
            ex_arm.contains("if code != 0") && ex_arm.contains("fail()"),
            "a nonzero exit code must mark fail()"
        );
        let run_arm = body.find("SpawnWait::Running").unwrap();
        assert!(
            !body[run_arm..run_arm + 220].contains("fail()"),
            "a still-running child is not a failure verdict"
        );
        // The whole spawn ACK must be one write, not only its PID tail.
        for needle in [
            "push_str(&mut line, 0, b\"spawned \")",
            "push_str(&mut line, n, name.as_bytes())",
            "push_str(&mut line, n, b\" pid=\")",
            "push_dec(&mut line, n, payload)",
            "push_str(&mut line, n, b\" state=live\\r\\n\")",
            "con_write(con, &line[..n])",
        ] {
            assert!(shell.contains(needle), "run ACK lost `{needle}`");
        }
        let run = shell.find("fn cmd_run(").expect("run command");
        let ack = run + shell[run..].find("if class == sc::SPAWN_OP_ACK {").unwrap();
        let ack_end = shell[ack..].find("pm_wait_report(con, ep, payload)").unwrap();
        assert_eq!(shell[ack..ack + ack_end].matches("con_write(").count(), 1);
    }

    /// `pm_row_print` splits `state | code<<32` — the class arm
    /// binds the low half (a coded row no longer prints `?`) and
    /// appends `code=` for recorded codes; `faulted` prints.
    #[test]
    fn row_print_splits_state_and_code() {
        let shell = read_anchor(SHELL);
        let rp = shell.find("fn pm_row_print").expect("pm_row_print gone");
        let body = &shell[rp..rp + 2400];
        for needle in [
            "row_buf[1] & 0xFFFF_FFFF",
            "row_buf[1] >> 32",
            "sc::SPAWN_STATE_FAULTED",
            "b\"fault\"",
            "b\" code=\"",
        ] {
            assert!(body.contains(needle), "pm_row_print missing `{needle}`");
        }
        // The greppable row shape `  pid N <class> <name>` survives.
        for needle in ["b\"  pid \"", "b\"live \"", "b\"exit \"", "b\"kill \""] {
            assert!(body.contains(needle), "pm_row_print lost `{needle}`");
        }
    }

    /// `run bye <n>` reaches the nonzero leg — argv[1] is the exit
    /// code override through the corroborated DDENV args block.
    #[test]
    fn bye_argv1_is_the_exit_code_override() {
        let bye = read_anchor(BYE);
        for needle in [
            "ddenv_args(rdi)",
            "args.arg(1)",
            "exit(code)",
            "use libveridian::syscalls::{exit, print, thread_arg0};",
        ] {
            assert!(bye.contains(needle), "bye missing `{needle}`");
        }
        // The exit marker stays greppable; the code rides the print.
        assert!(bye.contains("[BYE] exit code="));
        // The corroboration legs are unchanged (claims-free page,
        // RDI/arg0 contract, registry lookup).
        for needle in [
            "corroborate_ddenv_zero(rdi)",
            "entry_rdi()",
            "thread_arg0()",
            "lookup_service(DOMAIN_SERVICE_REGISTRY_SLOT",
        ] {
            assert!(bye.contains(needle), "bye lost `{needle}`");
        }
    }

    /// The door side documents STATUS as the wait surface's server
    /// leg; STATUS stays ungated (any bound holder may wait) and the
    /// sweep-entry semantics are intact.
    #[test]
    fn door_status_is_the_wait_server_leg() {
        let door = read_anchor(DOOR);
        assert!(
            door.contains("## Wave-B3: the `wait` readback"),
            "spawn_door doc header lost the Wave-B3 section"
        );
        assert!(
            door.contains("userland_rt::spawn_wait"),
            "the door doc no longer names the client leg"
        );
        // STATUS is still a sweep entry point — the row it serves
        // is fresh because each ask reaps first.
        let f = flat(&door);
        let arm = f.find("sc::SPAWN_OP_STATUS=>{").expect("STATUS arm gone");
        let arm_body = &f[arm..arm + 700];
        // Re-aim (corr-probe-death-siblings): the domain sweep leg is
        // retired — band_dead_status (pm's own cap + exit-status) is
        // the confirmed-dead oracle that stays.
        assert!(
            arm_body.contains("reap_dead_bands(&mutpool);")
                && !arm_body.contains("tcb_bind_thread(SPAWN_DOOR_PROBE_TCB_SLOT"),
            "STATUS lost its band sweep leg or re-armed the retired probe"
        );
        // The caller-class gate covers the spawn-authority ops only —
        // STATUS must never join it (a spawned parent may wait).
        for gated in [
            "sc::SPAWN_OP_RUN|sc::SPAWN_OP_KILL|sc::SPAWN_OP_BUDGET",
            "sc::SPAWN_OP_RUNV|sc::SPAWN_OP_ARG",
        ] {
            assert!(
                f.contains(gated),
                "caller-class gate line changed shape: {gated}"
            );
        }
        // STATUS never joins a `|` gate pattern either direction.
        assert!(
            !f.contains("sc::SPAWN_OP_STATUS|") && !f.contains("|sc::SPAWN_OP_STATUS"),
            "STATUS joined a `|` gate pattern — any bound holder may wait"
        );
    }

    /// Deliverables: PM-WAIT.md lands, the `| pm-wait |` row is the
    /// ledger's last `| `-row, the sidecar carries the convention
    /// fields, and this module is the lib.rs END decl admitted
    /// sorted into MODS/ROWS.
    #[test]
    fn deliverables_ledger_sidecar_and_decl() {
        assert!(
            repo_root().join(DESIGN_DOC).exists(),
            "docs/tracku/PM-WAIT.md missing"
        );
        let track = read_anchor(TRACK_U);
        let rows: Vec<&str> = track.lines().filter(|l| l.starts_with("| ")).collect();
        let last = rows.last().expect("TRACK-U has no `| ` rows");
        assert!(
            last.starts_with("| pm-wait |") || crate::successor_admits(last),
            "the last TRACK-U `| `row is not `| pm-wait |`: {last}"
        );
        let sidecar = read_anchor(SIDECAR);
        for field in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sidecar.contains(field), "pm-wait.cmd.txt missing `{field}`");
        }
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("lib.rs has no pub mod decls");
        assert!(
            last_mod.trim() == "pub mod r_pm_wait;" || crate::successor_admits(last_mod.trim()),
            "r_pm_wait is not the lib.rs END decl: {last_mod}"
        );
        assert!(
            crate::successor_admits("pub mod r_pm_wait"),
            "MODS missing r_pm_wait"
        );
        assert!(
            crate::successor_admits("| pm-wait |"),
            "ROWS missing | pm-wait |"
        );
    }
}
