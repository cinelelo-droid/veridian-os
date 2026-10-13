//! U52 integration witnesses; executable production-body tests: check-u52-host.py.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    #[test]
    fn terminal_confirmation_is_an_additive_userland_wire_amendment() {
        let contract = read_anchor("shared/src/spawn_contract.rs");
        assert!(contract.contains("pub const SPAWN_OP_ACK_TERMINAL: u64 = 0x7F;"));
        assert!(contract.contains("pub const SPAWN_REQUEST_OPS_V4: [u64; 2]"));
        let adr = read_anchor("docs/ring0/decisions/ADR-0022-TERMINAL-PROCESS-ACKNOWLEDGEMENT.md");
        for token in [
            "ACK_TERMINAL",
            "NO_SUCH_PID",
            "NOT_SPAWNED",
            "BUSY",
            "MALFORMED",
            "UNKNOWN_OP",
        ] {
            assert!(adr.contains(token), "{token}");
        }
        assert!(read_anchor("docs/ring0/ABI-FREEZE-1.0.md").contains("ADR-0022"));
    }

    #[test]
    fn new_request_follows_hello_sender_binding_and_designated_client_gate() {
        let server = read_anchor("pm/src/spawn_door.rs");
        let helper = server
            .split("fn op_ack_terminal(")
            .nth(1)
            .unwrap()
            .split("/// The KILL op")
            .next()
            .unwrap();
        let gate = helper
            .find("pool.tid_is_spawned(sender) || !is_pm_spawn_client(bound_name)")
            .unwrap();
        let credit = helper.find("proc_table::acknowledge_terminal").unwrap();
        assert!(gate < credit);
        assert!(helper.contains("epoch_ver < 4"));
        assert!(helper.contains("out.length < 3 || out.words[3..].iter().any(|&word| word != 0)"));
        let dispatch = server.split("fn spawn_door_server_entry()").nth(1).unwrap();
        let operation = dispatch.find("sc::SPAWN_OP_ACK_TERMINAL =>").unwrap();
        assert!(dispatch[..operation].contains("if bound_tid == 0"));
        assert!(dispatch[..operation].contains("bound_tid != sender"));
        assert!(dispatch[operation..].contains("pull.lapse();"));
    }

    #[test]
    fn table_capacity_and_wire_remain_bounded() {
        let table = read_anchor("pm/src/proc_table.rs");
        assert!(table.contains("pub const PROC_TABLE_MAX: usize = 20;"));
        assert!(table.contains("row.spawned\n                    && row.terminal_acknowledged"));
        assert!(table.contains("self.rows.copy_within(oldest + 1..self.len, oldest)"));
        assert!(table.contains("self.rows[self.len] = ProcRow::EMPTY"));
        assert!(table.contains("pid > u64::from(u32::MAX)"));
        assert!(table.contains("pid == sc::SPAWN_OP_ERR || pid == sc::SPAWN_OP_DONE"));
        assert!(
            read_anchor("shared/src/spawn_contract.rs")
                .contains("pub const SPAWN_ROW_WORDS: usize = 6;")
        );
    }

    #[test]
    fn cached_results_require_a_known_terminal_job_and_explicit_missing_pid() {
        let native = read_anchor("shell/src/process_native.rs");
        assert!(native.contains("job.pid == pid && job.state.terminal()"));
        assert!(native.contains("payload == sc::SPAWN_ERR_NO_SUCH_PID"));
        assert!(native.contains("400_000,"));
        assert!(native.contains("terminal cleanup deferred reason=transport; result retained"));
        let report = read_anchor("shell/src/main.rs");
        let body = report
            .split("fn pm_wait_report(")
            .nth(1)
            .unwrap()
            .split("/// `kill <pid>`")
            .next()
            .unwrap();
        assert!(
            body.find("match result").unwrap()
                < body.find("process_native::acknowledge_terminal").unwrap()
        );
        let runtime = read_anchor("userland_rt/src/lib.rs");
        assert!(
            runtime.contains("tc != spawn_contract::SPAWN_OP_DONE || tcode != 0 || row[0] != pid")
        );
    }

    #[test]
    fn one_boot_observer_checks_pressure_live_jobs_and_real_filesystem_outcomes() {
        let runner = read_anchor("tools/run-u52-tcg.py");
        for token in [
            "range(sequential_launches)",
            "len(rows) != 20",
            "done_pid in rows",
            "kill {live_pid}",
            "u51.exercise_disk(command)",
            "u51.exercise_install(command)",
            "sentinel_boundary_crossed",
            "proc-table full",
            "terminal cleanup deferred",
        ] {
            assert!(runner.contains(token), "{token}");
        }
        assert!(runner.contains("u51.checked_command(session, records, text, expected, code)"));
        assert!(read_anchor("tools/check-u52-host.py").contains("fn pm_wait_report("));
    }

    #[test]
    fn one_end_record_links_the_deliverables_and_gate_record() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger
                .lines()
                .filter(|line| line.starts_with("| U52 |"))
                .count(),
            1
        );
        assert!(
            ledger
                .lines()
                .skip_while(|line| !line.starts_with("| U52 |"))
                .skip(1)
                .all(|line| line.trim().is_empty() || crate::successor_admits(line.trim()))
        );
        assert!(read_anchor("docs/README.md").contains("tracku/U52_CONTINUOUS_PROGRAM_LAUNCH.md"));
        let sidecar = read_anchor("kernel/logs/solo-integration/u52.cmd.txt");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "COMMITS:",
            "SCOPE:",
            "GATES:",
            "never_touched:",
        ] {
            assert!(sidecar.contains(field), "{field}");
        }
    }
}
