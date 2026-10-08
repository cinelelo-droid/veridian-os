//! Lane `w25-signal-delivery`: host pins for the guest POSIX
//! signal path proven end to end for the first time as a
//! dedicated persona path. Evidence carried verbatim in
//! `kernel/logs/w25-signal-delivery/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved userland process lifecycle (fork/execve/
//! waitpid/exit, w25-process-lifecycle) and interactive shell
//! I/O; the signal path -- rt_sigaction install, a second
//! process's kill(2), the kernel building an rt_sigframe on the
//! live user stack, handler entry, rt_sigreturn restoring the
//! interrupted context, and the no-handler default action
//! terminating a faulting child -- was never exercised. This
//! lane's persona (one static binary packed as a standalone
//! initramfs; both children are fork-only off /init) runs
//! `rt_sigaction(SIGUSR1, SA_SIGINFO|SA_RESTORER) ->
//! rt_sigprocmask(SIG_BLOCK, usr1) -> fork -> child kill(ppid,
//! SIGUSR1) -> reap -> rt_sigprocmask(SIG_UNBLOCK)` so the send
//! lands while delivery is masked and the wire itself proves
//! pending-signal semantics: `snd` precedes `dlv`/`hdl`, which
//! precede `ret`. The SA_SIGINFO handler verifies the delivery
//! payload in-context (sig==10, si_signo==10, si_code==SI_USER
//! naming kill origin), the restorer trampoline issues
//! rt_sigreturn, and the resumed parent reads the handler's
//! globals (`hit=1 hok=1`). The fatal half forks a child that
//! stores through NULL; wait4 observes WIFSIGNALED +
//! WTERMSIG==SIGSEGV. The leg's new `w25sig done` census counts
//! the six stage markers.
//!
//! Scope: persona + pack + leg census arms + evidence + pins +
//! docs + bookkeeping + the loader band re-aim the tip drift
//! demanded. ZERO kernel/src bytes; vmm_smoke is declared test
//! domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-sig-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-sig-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-sig-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SIGNAL_DELIVERY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-signal-delivery.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-signal-delivery/carrier-release.host-smp1-m768.log";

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
    /// present at tip: the six per-stage marker scans in the
    /// THR-line arm and the tail-flush mirror, and the `w25sig
    /// done` census print naming every counter.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25sg_ins",
            "let mut w25sg_snd",
            "let mut w25sg_dlv",
            "let mut w25sg_hdl",
            "let mut w25sg_ret",
            "let mut w25sg_seg",
            "contains(\"w25sg ins \")",
            "contains(\"w25sg snd \")",
            "contains(\"w25sg dlv \")",
            "contains(\"w25sg hdl \")",
            "contains(\"w25sg ret \")",
            "contains(\"w25sg seg \")",
            "w25sig done: ins=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same six scans -- the
        // THR-line arm and the tail-flush mirror.
        assert_eq!(
            leg.matches("w25sg_ins += 1").count(),
            2,
            "ins arm missing a site"
        );
    }

    /// The persona carries the signal chain the evidence flows
    /// through: SA_SIGINFO|SA_RESTORER install -> SIG_BLOCK mask
    /// -> fork -> child kill -> reap -> SIG_UNBLOCK deliver ->
    /// sigreturn resume -> SIGSEGV fatal fork -> wait decode ->
    /// park.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_rt_sigaction(W25_SIGUSR1",
            "W25_SA_SIGINFO | W25_SA_RESTORER",
            "w25sig_restorer",
            "w25_rt_sigprocmask(W25_SIG_BLOCK",
            "w25_rt_sigprocmask(W25_SIG_UNBLOCK",
            "w25_kill(w25_getppid(), W25_SIGUSR1)",
            "w25_fork()",
            "w25_wait4(c, &st, 0)",
            "w25_wait4(h, &st, 0)",
            "st & 0x7f",
            "w25sg ins rc=",
            "w25sg snd pid=",
            "w25sg dlv sig=",
            "w25sg hdl ok=",
            "w25sg ret rc=",
            "w25sg seg rc=",
            "w25sg all ins=",
        ] {
            assert!(init.contains(needle), "w25-sig-init.c missing {needle}");
        }
        // The signal door carries the rt_* syscalls verbatim:
        // sigaction/procmask/sigreturn numbers, the kill nr, the
        // 8-byte sigset the rt ABI requires, and the flags that
        // make the kernel enter a three-argument handler through
        // a user-supplied restorer.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_rt_sigaction   13",
            "W25_SYS_rt_sigprocmask 14",
            "W25_SYS_rt_sigreturn   15",
            "W25_SYS_kill           62",
            "W25_SA_SIGINFO   0x00000004ul",
            "W25_SA_RESTORER  0x04000000ul",
            "W25_SIG_BLOCK   0",
            "W25_SIG_UNBLOCK 1",
            "W25_SIGUSR1 10",
            "W25_SIGSEGV 11",
        ] {
            assert!(uart.contains(needle), "w25-sig-uart.h missing {needle}");
        }
        // The shared door the lane-local header layers on must
        // still carry the lifecycle syscalls the persona reuses.
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["w25-sig-init.c", "-nostdlib"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: handler install + mask, second-process kill,
    /// pending delivery into the SA_SIGINFO handler (payload
    /// verified), rt_sigreturn resume, SIGSEGV default-action
    /// terminate with WIFSIGNALED decode, census line -- verbatim
    /// markers, with the pending-delivery wire order asserted
    /// (the send strictly precedes the unblock-side marks, the
    /// armed marker strictly precedes the wait-return decode).
    #[test]
    fn carrier_log_signal_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25sg init pid=1 ppid=0",
            "w25sg ins rc=0 blk=0",
            "w25sg fork rc=",
            "w25sg snd pid=",
            "ppid=1",
            "w25sg reap rc=46 st=00000000",
            "w25sg dlv sig=10",
            "sno=10",
            "code=0",
            "w25sg hdl ok=1",
            "w25sg ret rc=0 hit=1 hok=1",
            "w25sg arm pid=",
            "w25sg seg rc=",
            "sig=11",
            "w25sg all ins=1 snd=1 dlv=1 hdl=1 ret=1 seg=1 ok=1",
            "w25sig done: ins=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The pending-delivery proof as wire order: the sender's
        // kill lands while SIGUSR1 is masked, so the delivery
        // marks can only follow the unblock -- snd strictly
        // before dlv/hdl strictly before ret. The fatal child's
        // armed mark strictly precedes the seg decode, and the
        // whole chain precedes the done census.
        let ins = log.find("w25sg ins rc=").unwrap();
        let snd = log.find("w25sg snd pid=").unwrap();
        let reap = log.find("w25sg reap rc=").unwrap();
        let dlv = log.find("w25sg dlv sig=").unwrap();
        let hdl = log.find("w25sg hdl ok=").unwrap();
        let ret = log.find("w25sg ret rc=").unwrap();
        let arm = log.find("w25sg arm pid=").unwrap();
        let seg = log.find("w25sg seg rc=").unwrap();
        let all = log.find("w25sg all ins=").unwrap();
        let cen = log.find("w25sig done: ins=").unwrap();
        assert!(
            ins < snd
                && snd < reap
                && reap < dlv
                && dlv < hdl
                && hdl < ret
                && ret < arm
                && arm < seg
                && seg < all
                && all < cen,
            "signal chain wire order wrong"
        );
        // Parentage honesty: the sender's kill target IS init --
        // the child's ppid and the killed pid both read 1, and
        // the seg decode's rc names the crasher child's pid,
        // matching its fork line.
        let sline = log
            .lines()
            .find(|l| l.contains("w25sg snd pid="))
            .unwrap_or("");
        let spid = field(sline, "pid=");
        assert!(spid > 1, "sender pid must exceed init's 1");
        assert!(sline.contains("ppid=1"), "sender's ppid must name init");
        let f2line = log
            .lines()
            .find(|l| l.contains("w25sg fork2 rc="))
            .unwrap_or("");
        let hpid = field(f2line, "rc=");
        let segline = log
            .lines()
            .find(|l| l.contains("w25sg seg rc="))
            .unwrap_or("");
        assert!(hpid > 1, "crasher pid must exceed init's 1");
        assert!(
            segline.contains(&format!("rc={hpid} ")),
            "seg rc does not name the crasher child's pid"
        );
        // The seg status word decodes a SIGSEGV signal death:
        // st low 7 bits = 11 (WTERMSIG), with the core bit set if
        // the kernel dumped -- sig=11 asserted verbatim either
        // way.
        assert!(segline.contains(" sig=11 "), "WTERMSIG must be 11");
    }

    /// The `w25sig done` census fields parse to the measured
    /// values -- the honest per-stage tally: one install mark,
    /// one send mark, one delivery mark, one handler-verdict
    /// mark, one resume mark, one fatal-decode mark, with the
    /// raw log's own marker counts agreeing.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25sig done: ins="))
            .unwrap_or("");
        assert_eq!(field(line, "ins="), 1);
        assert_eq!(field(line, "snd="), 1);
        assert_eq!(field(line, "dlv="), 1);
        assert_eq!(field(line, "hdl="), 1);
        assert_eq!(field(line, "ret="), 1);
        assert_eq!(field(line, "seg="), 1);
        // The persona's own accounting agrees: one line per stage
        // in the raw stream.
        assert_eq!(find(&log, "w25sg ins rc="), 1);
        assert_eq!(find(&log, "w25sg snd pid="), 1);
        assert_eq!(find(&log, "w25sg dlv sig="), 1);
        assert_eq!(find(&log, "w25sg hdl ok="), 1);
        assert_eq!(find(&log, "w25sg ret rc="), 1);
        assert_eq!(find(&log, "w25sg seg rc="), 1);
    }

    /// The stage_span re-aim the tip's own drift demanded (118
    /// PT_LOAD solo, demand 135, band 4023) superseded at the
    /// w25-tcp-listen merge: the fused union ELF re-measured
    /// 119 PT_LOAD pages (96 + 12 + 11) -- this lane's census
    /// arms add zero -- demand 136, band re-aimed 3888..4024
    /// inside the fence, both provenance blocks carried.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-signal-delivery)",
            "Re-aim (merge w25-signal-delivery onto",
            "demand = 135",
            "= 119 + 16 + 1 = 136",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1705): limit: 4024->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-signal-delivery",
            "rt_sigaction",
            "SIGUSR1",
            "rt_sigprocmask",
            "rt_sigreturn",
            "SIGSEGV",
            "WIFSIGNALED",
            "w25sg all",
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
            "w25-signal-delivery",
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
            tracker.contains("| w25-signal-delivery |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_signal_delivery\"",
            "\"| w25-signal-delivery |\"",
            "pub mod r_w25_signal_delivery;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-signal-delivery/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_signal_delivery.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_signal_delivery;"));
        assert!(successor_admits("| w25-signal-delivery |"));
    }
}
