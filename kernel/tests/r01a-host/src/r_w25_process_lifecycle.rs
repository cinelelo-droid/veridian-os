//! Lane `w25-process-lifecycle`: host pins for the userland
//! process lifecycle proven end to end for the first time as a
//! dedicated persona path. Evidence carried verbatim in
//! `kernel/logs/w25-process-lifecycle/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved staged /bin/sh commands execute post-exec
//! (w24-post-exec-io) and the SYS_PROCESS_EXIT teardown path; the
//! lifecycle itself -- fork a child, execve a DISTINCT binary in
//! it, parent waits, child exits a nontrivial status, parent
//! reads the code -- was never proven as a path. This lane's
//! persona (three static binaries packed as a standalone
//! initramfs) runs `fork() -> execve("/bin/w25exit") ->
//! _exit(42) -> waitpid` with WIFEXITED + WEXITSTATUS==42
//! verified in-process, prints the whole chain on COM1, and
//! parks. The wait-blocking proof is wire order: the child's
//! `w25pc exit` marker is emitted immediately before _exit, so
//! the parent's `w25pl wait` return can only land after it; a
//! WNOHANG probe (`w25pl wait0 rc=0`) runs first as the honest
//! no-status-yet control. PID/parentage is honest --
//! getpid/getppid print on every side (init `pid=1 ppid=0`, both
//! children `ppid=1`) -- and a second exec'd child (`w25hold`)
//! stays parked so the leg's task census walks it as a live
//! task_struct (`comm=w25hold`, kernel-verified fork+exec
//! persistence the reaped child's absence corroborates). The
//! leg's new `w25p done` census counts the chain markers per
//! emitting side.
//!
//! Scope: persona + pack + leg census arms + evidence + pins +
//! docs + bookkeeping. ZERO kernel/src bytes; vmm_smoke is
//! declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-proc-init.c";
    const EXIT_C: &str = "tools/linux-guest/src/w25-proc-exit.c";
    const HOLD_C: &str = "tools/linux-guest/src/w25-proc-hold.c";
    const UART_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-proc-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_PROCESS_LIFECYCLE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-process-lifecycle.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str =
        "kernel/logs/w25-process-lifecycle/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the three per-side marker scans in the
    /// THR-line arm and the tail-flush mirror, and the `w25p
    /// done` census print naming every counter.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25p_pl",
            "let mut w25p_pc",
            "let mut w25p_ph",
            "let mut w25p_cx",
            "contains(\"w25pl \")",
            "contains(\"w25pc \")",
            "contains(\"w25pc exit\")",
            "contains(\"w25ph \")",
            "w25p done: pl=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
    }

    /// The persona carries the lifecycle chain the evidence flows
    /// through: fork -> execve of a DISTINCT binary -> _exit(42)
    /// -> blocking waitpid -> WIFEXITED/WEXITSTATUS verify ->
    /// chain print -> held second child -> park.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_fork()",
            "w25_execve(\"/bin/w25exit\"",
            "w25_execve(\"/bin/w25hold\"",
            "w25_wait4(c, &st, WNOHANG)",
            "w25_wait4(c, &st, 0)",
            "st & 0x7f",
            "(st >> 8) & 0xff",
            "w25pl init pid=",
            "w25pl fork rc=",
            "w25pl wait0 rc=",
            "w25pl wait rc=",
            "w25pl fork2 rc=",
            "w25pl done fork=",
            "xst=42 ok=",
        ] {
            assert!(init.contains(needle), "w25-proc-init.c missing {needle}");
        }
        // The raw-syscall door must carry the lifecycle syscalls
        // verbatim: fork, execve, wait4 and the exit path.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_fork       57",
            "W25_SYS_execve     59",
            "W25_SYS_wait4      61",
            "W25_SYS_exit_group 231",
        ] {
            assert!(uart.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let exit = read_anchor(EXIT_C);
        for needle in ["w25pc exec pid=", "w25pc exit 42", "w25_exit_group(42)"] {
            assert!(exit.contains(needle), "w25-proc-exit.c missing {needle}");
        }
        let hold = read_anchor(HOLD_C);
        for needle in ["w25ph hold pid=", "w25_pause()"] {
            assert!(hold.contains(needle), "w25-proc-hold.c missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["bin/w25exit", "bin/w25hold", "-nostdlib"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: fork rc + child pid, child-side exec + marker +
    /// exit(42), parent waitpid rc + status=42, census line --
    /// verbatim markers, with the wait-blocking wire order
    /// asserted (child exit marker strictly before parent wait
    /// return).
    #[test]
    fn carrier_log_lifecycle_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25pl init pid=1 ppid=0",
            "w25pl fork rc=",
            "w25pc exec pid=",
            "ppid=1",
            "w25pl wait0 rc=0",
            "w25pc exit 42",
            "w25pl wait rc=",
            "st=00002a00",
            "exited=1",
            "xst=42",
            "w25pl fork2 rc=",
            "w25ph hold pid=",
            "w25pl done fork=",
            " ok=1",
            "w25p done: pl=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The wait-blocking proof as wire order: every step's
        // marker precedes what it enables -- child's exit marker
        // strictly before the parent's wait-return (a wait that
        // returned early would print first), and the whole chain
        // before the done census.
        let init = log.find("w25pl init pid=").unwrap();
        let fork = log.find("w25pl fork rc=").unwrap();
        let pc_exec = log.find("w25pc exec pid=").unwrap();
        let wait0 = log.find("w25pl wait0 rc=0").unwrap();
        let pc_exit = log.find("w25pc exit 42").unwrap();
        let wait = log.find("w25pl wait rc=").unwrap();
        let fork2 = log.find("w25pl fork2 rc=").unwrap();
        let hold = log.find("w25ph hold pid=").unwrap();
        let done = log.find("w25pl done fork=").unwrap();
        let cen = log.find("w25p done: pl=").unwrap();
        assert!(
            init < fork
                && fork < wait0
                && wait0 < pc_exit
                && pc_exec < pc_exit
                && pc_exit < wait
                && wait < fork2
                && fork2 < done
                && hold < done
                && done < cen,
            "lifecycle wire order wrong"
        );
        // The status word is the decoded _exit(42): st=0x2a00 =
        // WIFEXITED (low 7 bits zero) with WEXITSTATUS 42 in the
        // next byte up -- asserted verbatim.
        let wline = log
            .lines()
            .find(|l| l.contains("w25pl wait rc="))
            .unwrap_or("");
        assert!(wline.contains("st=00002a00 exited=1 xst=42"));
        // Parentage honesty: the reaped child's wait-rc equals
        // the fork's child pid -- both sides print the same pid.
        let fline = log
            .lines()
            .find(|l| l.contains("w25pl fork rc="))
            .unwrap_or("");
        let cline = log
            .lines()
            .find(|l| l.contains("w25pc exec pid="))
            .unwrap_or("");
        let cpid = field(cline, "pid=");
        assert!(cpid > 1, "child pid must exceed init's 1");
        assert!(
            fline.contains(&format!("rc={cpid} ")),
            "fork rc does not name the exec'd child's pid"
        );
        assert!(
            wline.contains(&format!("rc={cpid} ")),
            "wait rc does not name the reaped child's pid"
        );
        // The held child the census walks: kernel-side task
        // enumeration names comm=w25hold -- the fork+exec product
        // persisting as a real task_struct, printed by the model,
        // not the guest.
        let census = log
            .lines()
            .filter(|l| l.contains("w16 task pid=") && l.contains("comm=0x646c6f68353277"))
            .count();
        assert!(census >= 1, "w16 task census missing comm=w25hold");
    }

    /// The `w25p done` census fields parse to the measured
    /// values -- the honest per-side tally, no claimed-unearned
    /// numbers: 6 counted parent lines (init/fork/wait0/wait/
    /// fork2/done -- the hush marks emit under the uncounted
    /// `w25pz` prefix since they can race residual kernel
    /// bytes before the mute lands), 2 exit-child lines
    /// (exec/exit), 1 held-child line (hold), 1 child-exit
    /// marker.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25p done: pl="))
            .unwrap_or("");
        assert_eq!(field(line, "pl="), 6);
        assert_eq!(field(line, "pc="), 2);
        assert_eq!(field(line, "ph="), 1);
        assert_eq!(field(line, "cx="), 1);
        // The child's own accounting agrees: one exec marker,
        // one exit marker, one hold marker in the raw log.
        assert_eq!(find(&log, "w25pc exec pid="), 1);
        assert_eq!(find(&log, "w25pc exit 42"), 1);
        assert_eq!(find(&log, "w25ph hold pid="), 1);
    }

    /// The stage_span re-aim the loader's own denial line
    /// demanded: the lane's census arms + census print grew the
    /// union ELF three PT_LOAD pages -- 116 total, demand 133 =
    /// +16 stack +1 DDENV, band 3888..4021 inside the fence.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-process-lifecycle)",
            "demand 133",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1692): limit: 4021->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-process-lifecycle",
            "fork",
            "execve",
            "waitpid",
            "WIFEXITED",
            "WEXITSTATUS",
            "w25pc exit 42",
            "st=00002a00",
            "w25hold",
            "FIXED",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-process-lifecycle",
            "RUNNER",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-process-lifecycle |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_process_lifecycle\"",
            "\"| w25-process-lifecycle |\"",
            "pub mod r_w25_process_lifecycle;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-process-lifecycle/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_process_lifecycle.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_process_lifecycle;"));
        assert!(successor_admits("| w25-process-lifecycle |"));
    }
}
