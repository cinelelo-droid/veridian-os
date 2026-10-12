//! r_e2e_ipc_multiproc -- the e2e-ipc-multiproc lane pin:
//! the IPC surface exercised with MULTIPLE live spawned domains
//! concurrently, the way a real multi-process user hits it.
//!
//!   * Harness: `tools/run-userland-tcg.sh --e2e-ipc` opts the
//!     kernel into `uart-claim-mirror` (like the vfs/soak
//!     profiles -- post-claim domain prints ride the wire) and
//!     injects the IPC block after the stock U7 session, every
//!     send prompt-gated on `veridian> `, never wall-clock:
//!     I1 sessions -- hello+hello+bulkread park to 4/4 live
//!     bands beside filereader's epochs-held band, the shell's
//!     own requester sessions still serve `ls`/`cat`/`ps`;
//!     I2 kill-one -- one live hello killed while the rest keep
//!     working, `run fetch` re-binds the reaped band;
//!     I3 ask-demux -- a spawned `run ask` holds its own ASSIST
//!     session while the shell's `ask` holds another: reply
//!     demultiplexing lands each caller's pull on its own sid's
//!     bytes, never the sibling's;
//!     I4 fs-fanout -- fsbind x3 leave dead vfs+tmpfs leases
//!     across three pids under live session holders, fsprobe's
//!     HELLO forces the proven-dead sweep
//!     (`session reaped tid=`);
//!     I5 epoch-hold -- the new `user/pmhold` program binds the
//!     pm epoch LIVE for a bounded sched_now_us window:
//!     contending HELLOs (`ps`/`run`/`status`) earn the typed
//!     `pm: door absent or epoch busy` refusal while fs doors
//!     stay unaffected; its CLOSE frees the epoch clean;
//!     I6 reclaim -- pmprobe exits holding the epoch and the
//!     next colliding HELLO reclaims the proven-dead holder
//!     (`pm epoch reclaimed dead-tid=`), LIST returns;
//!     I7 teardown -- bounded `[ASK] exit` wait, kill-all
//!     census, `IPC_VERDICT PASS|FAIL n/6`. CHAIN_IPC +
//!     ORDER_PAIRS_IPC + `iter<i>_ipc_*` census cells gate the
//!     evidence.
//!   * user/pmhold: the lane's new manifest program -- HELLOs
//!     pm, parks LIVE holding the single-requester epoch for a
//!     real-time window (`sched_now_us`, TCG-jitter-immune),
//!     then CLOSEs and exits. It is the only roster member that
//!     makes the live-holder starvation edge observable.
//!
//! Records: `docs/tracku/E2E_IPC_MULTIPROC.md`, TRACK-U `|
//! e2e-ipc-multiproc |` END row, `.gitignore` negations,
//! evidence under `kernel/logs/e2e-ipc-multiproc/`, sidecar
//! `kernel/logs/solo-integration/e2e-ipc-multiproc.cmd.txt`,
//! AUDIT_FINDINGS `### e2e-ipc-multiproc findings` section.
//!
//! Equal-or-greater: every prior pin stands; this pin binds
//! only committed bytes -- runner needles, the pmhold program,
//! ledger/doc rows, and committed evidence receipts.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const RUNNER: &str = "tools/run-userland-tcg.sh";
    const PMHOLD: &str = "user/pmhold/src/main.rs";
    const CARGO_TOML: &str = "Cargo.toml";
    const MANIFEST: &str = "manifest/userland.toml";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const DOC: &str = "docs/tracku/E2E_IPC_MULTIPROC.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/e2e-ipc-multiproc.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/e2e-ipc-multiproc/track-u7-userland-tcg.log";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Whitespace-stripped needle match.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// (i) Harness needles -- the `--e2e-ipc` flag, the mirror
    /// opt-in, the inject helpers, the chains, the census cells.
    #[test]
    fn e2e_ipc_runner_machinery() {
        let f = flat(&read_anchor(RUNNER));
        for needle in [
            "--e2e-ipc)e2e_ipc=1;shift;;",
            "uart-claim-mirror",
            "CHAIN_IPC=(",
            "ORDER_PAIRS_IPC=(",
            "ipc_send()",
            "ipc_leg()",
            "echoIPC_LEG_$1PASS",
            "echoIPC_VERDICT",
            "[inject]e2e-ipc-multiprocblockdone",
            "scan_chain\"IPC\"",
            "echo-nIPC",
            "ipc_legs_passed=",
            "ipc_leg_pass_count=",
            "ipc_epoch_busy_count=",
            "ipc_session_reaped_count=",
        ] {
            assert!(f.contains(needle), "runner machinery missing `{needle}`");
        }
        // the block's legs (send lines, flattened)
        for needle in [
            "runhello",
            "runbulkread",
            "runfetch",
            "runask",
            "runfsbind",
            "runfsprobe",
            "runpmhold",
            "runpmprobe",
            "kill${ipc_pid:-0}",
            "kill$kp",
            "ipc_legSESSIONS",
            "ipc_legKILLONE",
            "ipc_legASKDEMUX",
            "ipc_legFSFANOUT",
            "ipc_legEPOCHHOLD",
            "ipc_legRECLAIM",
        ] {
            assert!(f.contains(needle), "ipc leg missing `{needle}`");
        }
        // the CHAIN's ordered markers
        for needle in [
            "\"IPC_LEG_SESSIONSPASS\"",
            "\"killedpid=\"",
            "\"IPC_LEG_ASKDEMUXPASS\"",
            "\"[FSPROBE]boundvfs=\"",
            "\"[PMHOLD]epoch-held\"",
            "\"pm:doorabsentorepochbusy\"",
            "\"[PMHOLD]released\"",
            "\"[SPAWN]pmepochreclaimeddead-tid=\"",
            "\"IPC_VERDICTPASS\"",
        ] {
            assert!(f.contains(needle), "CHAIN_IPC member missing `{needle}`");
        }
    }

    /// (ii) The lane's new program + roster admit: `user/pmhold`
    /// HELLOs pm and parks the epoch live for a bounded real-time
    /// window; it is a declared manifest member and workspace
    /// crate.
    #[test]
    fn e2e_ipc_pmhold_program() {
        let f = flat(&read_anchor(PMHOLD));
        for needle in [
            "[PMHOLD]alive\\n",
            "SPAWN_OP_HELLO",
            "[PMHOLD]helloclass=",
            "[PMHOLD]epoch-held\\n",
            "sched_now_us",
            "HOLD_US:u64=45_000_000",
            "SPAWN_OP_CLOSE",
            "[PMHOLD]released\\n",
            "[PMHOLD]exit\\n",
            "process_exit()",
        ] {
            assert!(f.contains(needle), "pmhold lost `{needle}`");
        }
        let m = flat(&read_anchor(MANIFEST));
        for needle in [
            "name=\"pmhold\"",
            "elf=\"user-pmhold.elf\"",
            "run=\"pmhold\"",
        ] {
            assert!(m.contains(needle), "manifest lost `{needle}`");
        }
        let ct = flat(&read_anchor(CARGO_TOML));
        assert!(
            ct.contains("\"user/pmhold\""),
            "workspace lost the pmhold member"
        );
    }

    /// (iii) Records -- the ledger section, the doc, the TRACK-U
    /// END row, the lib admits, the .gitignore negations, the
    /// sidecar.
    #[test]
    fn e2e_ipc_records() {
        let led = read_anchor(LEDGER);
        for needle in ["### e2e-ipc-multiproc findings", "e2e-ipc-multiproc"] {
            assert!(led.contains(needle), "ledger section missing `{needle}`");
        }
        let doc = read_anchor(DOC);
        for needle in [
            "e2e-ipc-multiproc",
            "--e2e-ipc",
            "IPC_LEG_",
            "IPC_VERDICT",
            "pmhold",
        ] {
            assert!(doc.contains(needle), "doc missing `{needle}`");
        }
        let tr = read_anchor(TRACKER);
        let last = tr
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger has no rows");
        assert!(
            last.contains("| e2e-ipc-multiproc |") || successor_admits(last),
            "ledger END row is not e2e-ipc-multiproc"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("no mod decls");
        assert!(
            last_mod.trim() == "pub mod r_e2e_ipc_multiproc;" || successor_admits(last_mod.trim()),
            "lib.rs END decl is not r_e2e_ipc_multiproc"
        );
        assert!(
            successor_admits("pub mod r_e2e_ipc_multiproc;"),
            "MODS missing self"
        );
        assert!(
            successor_admits("| e2e-ipc-multiproc |"),
            "ROWS missing self"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/e2e-ipc-multiproc/**/*.{log,txt}",
            "!kernel/logs/e2e-ipc-multiproc/**/*.log",
            "!kernel/logs/e2e-ipc-multiproc/**/*.txt",
            "!kernel/logs/solo-integration/e2e-ipc-multiproc.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing `{needle}`");
        }
        let sc = read_anchor(SIDECAR);
        assert!(!sc.trim().is_empty(), "e2e-ipc-multiproc sidecar is empty");
    }

    /// (iv) Evidence receipts -- the committed run log carries the
    /// boot through the F-E2E-IPC-1 wedge: every Phase before 8
    /// green, the live `veridian> ` shell mid-gauntlet, the Phase-8
    /// test thread spawned, then the fault-forward rendezvous that
    /// starves the single vCPU. The IPC legs never executed -- the
    /// ambient wedge is recorded OPEN at `### e2e-ipc-multiproc
    /// findings`; the block flips on verbatim once a boot survives.
    #[test]
    fn e2e_ipc_evidence_receipts() {
        let ev = read_anchor(EVIDENCE);
        for needle in [
            "veridian shell (u4)",
            "[uart] claimed by",
            "[SPAWN] registered as pm",
            "[D3] vfs registered",
            "veridian> [SHELL] prompt up",
            "[init] Phase 7 Part 1 successful!",
            "[init] Phase 7 Part 2 successful!",
            "[init] Phase 7 Part 4 successful!",
            "[init] --- Phase 8: Demand Paging & VM Pager ---",
            "[init] Test thread started. Waiting for Page Fault...",
            "[SHELL] console hello ack ver=1",
        ] {
            assert!(ev.contains(needle), "evidence receipt missing `{needle}`");
        }
        // the wedge signature itself: the child's #PF never lands --
        // zero fault-forward records after the rendezvous marker.
        let tail = ev
            .split("Waiting for Page Fault")
            .nth(1)
            .unwrap_or_default();
        assert!(
            !tail.contains("#PF-EMERG"),
            "the wedge signature drifted: a #PF now lands after the marker"
        );
    }

    /// The lane's re-aim census -- markers planted on pre-existing
    /// pins, per file, exact.
    #[test]
    fn reaim_census() {
        let expected: &[(&str, usize)] = &[("kernel/tests/r01a-host/src/lib.rs", 3)];
        for (path, n) in expected {
            let text = read_anchor(path);
            assert_eq!(
                text.matches("Re-aim (e2e-ipc-multiproc)").count(),
                *n,
                "{path} Re-aim (e2e-ipc-multiproc) count drifted"
            );
        }
    }
}
