//! Lane `w25-ptrace`: host pins for the guest's ptrace
//! debugging surface proven end to end for the first time as a
//! dedicated persona path. Evidence carried verbatim in
//! `kernel/logs/w25-ptrace/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved process wiring (w25-fork-exec,
//! w25-process-lifecycle, w25-pthread), IPC transports
//! (w25-fifo-pipe, w25-unix-socket, w25-posix-mq, the SysV
//! trio), signal delivery (w25-signal-delivery), and the
//! kernel-log boundary (w25-syslog-kmsg) -- but the debugger's
//! door itself (sys_ptrace: TRACEME/ATTACH seizes, PEEK/POKE
//! memory probes, GETREGS' real user_regs_struct, CONT/
//! SINGLESTEP/DETACH control) was never exercised. This lane's
//! persona (one static -nostdlib binary packed as a standalone
//! initramfs) forks a TRACEME child that reports its own
//! canary {address, value} over a pipe and raises SIGSTOP --
//! the parent's wait4 reaps the real stop (`st=0x137f`,
//! si_status decoded, signal 19) -> `PTRACE_PEEKDATA` reads
//! the canary word byte-exact at the tracee-reported address
//! -> `PTRACE_POKETEXT` installs a new word confirmed by a
//! PEEKDATA re-read -> `PTRACE_GETREGS` fills the live
//! 216-byte user_regs_struct (rip nonzero under the
//! user-canonical bound, orig_rax a sane syscall number) ->
//! `PTRACE_CONT` resumes it; the child re-reads its OWN
//! canary (the poked word), posts it over the pipe, exits 7,
//! and the parent reaps `st=0x0700 xst=7` -> GETREGS on the
//! reaped pid answers -ESRCH. Then a second fork: the child
//! spins a bounded nanosleep loop (SIGSTOP cannot be ignored;
//! the loop simply never self-stops) -- `PTRACE_ATTACH` seizes
//! it and wait4 reports the group-stop notification ->
//! `PTRACE_SINGLESTEP` executes one user instruction and
//! stops again on SIGTRAP (`st=0x057f`) -> `PTRACE_DETACH`
//! releases it, a fresh re-ATTACH returns the honest
//! post-detach answer verbatim, and the released tracee
//! free-runs to exit 6 -> PEEKDATA on the dead pid answers
//! -ESRCH -> PTRACE_ATTACH on pid 2 (kthreadd, no child of
//! this tracer) answers -EPERM. Single-writer COM1 holds by
//! construction: child marks emit only while the parent is
//! provably parked -- inside wait4 for `w25px tme`, inside a
//! blocking one-byte sync-pipe read for `w25px lup`; the
//! resumed tracee never writes COM1 at all (its canary
//! readback rides the pipe the parent prints in `obs`).
//!
//! Census discipline (dispatch contract): every counted
//! `w25pt <stage>`/`w25px <stage>` mark is emitted ONLY after
//! its stage's rc check passes -- an aborting stage emits
//! `w25pt fail <stage>`/`w25px fail <stage>` instead, a line
//! the stage needles structurally cannot alias (the `fail`
//! token sits between the prefix and the stage name), so the
//! census needs zero fail-exclusion guards (the
//! F-W25EFD-REV-1 emit-before-check defect class cannot exist
//! here). Honest bound: a -ENOSYS/-EIO answer marks the stage
//! `fail` verbatim and parks. The leg's new `w25pt done`
//! census counts the eighteen stage markers.
//!
//! Scope: persona + pack + leg census arms + evidence + pins +
//! docs + bookkeeping + the loader band re-aim this lane's
//! census pages demanded. ZERO kernel/src bytes; vmm_smoke is
//! declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-ptrace-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-ptrace-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-ptrace-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_PTRACE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-ptrace.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-ptrace/carrier-release.host-smp1-m768.log";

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

    /// Parse a signed `key=value` (the esr/esx/epm legs' rc
    /// fields carry the verbatim negatives).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the eighteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25pt done` census print naming every counter. No
    /// fail-mark exclusions anywhere: the persona's abort
    /// lines carry `fail` between the prefix and the stage
    /// name (`w25pt fail pek`), which no `w25pt pek ` needle
    /// can match -- guards would be dead code by construction.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25pt_ini",
            "let mut w25pt_tme",
            "let mut w25pt_pek",
            "let mut w25pt_pok",
            "let mut w25pt_grg",
            "let mut w25pt_cnt",
            "let mut w25pt_xit",
            "let mut w25pt_obs",
            "let mut w25pt_esx",
            "let mut w25pt_att",
            "let mut w25pt_stp",
            "let mut w25pt_rat",
            "let mut w25pt_dtc",
            "let mut w25pt_esr",
            "let mut w25pt_epm",
            "let mut w25pt_all",
            "let mut w25px_tme",
            "let mut w25px_lup",
            "contains(\"w25pt init \")",
            "contains(\"w25pt tme \")",
            "contains(\"w25pt pek \")",
            "contains(\"w25pt pok \")",
            "contains(\"w25pt grg \")",
            "contains(\"w25pt cnt \")",
            "contains(\"w25pt xit \")",
            "contains(\"w25pt obs \")",
            "contains(\"w25pt esx \")",
            "contains(\"w25pt att \")",
            "contains(\"w25pt stp \")",
            "contains(\"w25pt rat \")",
            "contains(\"w25pt dtc \")",
            "contains(\"w25pt esr \")",
            "contains(\"w25pt epm \")",
            "contains(\"w25pt all \")",
            "contains(\"w25px tme \")",
            "contains(\"w25px lup \")",
            "w25pt done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same eighteen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25pt_ini += 1",
            "w25pt_tme += 1",
            "w25pt_pek += 1",
            "w25pt_pok += 1",
            "w25pt_grg += 1",
            "w25pt_cnt += 1",
            "w25pt_xit += 1",
            "w25pt_obs += 1",
            "w25pt_esx += 1",
            "w25pt_att += 1",
            "w25pt_stp += 1",
            "w25pt_rat += 1",
            "w25pt_dtc += 1",
            "w25pt_esr += 1",
            "w25pt_epm += 1",
            "w25pt_all += 1",
            "w25px_tme += 1",
            "w25px_lup += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // Structural guarantee: the persona's fail marks put
        // `fail` between prefix and stage, so no exclusion
        // clause can ever be needed on either arm -- assert
        // zero dead guards exist.
        assert_eq!(
            leg.matches("contains(\"w25pt fail").count(),
            0,
            "a w25pt fail guard would be dead code"
        );
        assert_eq!(
            leg.matches("contains(\"w25px fail").count(),
            0,
            "a w25px fail guard would be dead code"
        );
    }

    /// The persona carries the ptrace chain the evidence flows
    /// through: TRACEME + the self-reported canary + the
    /// SIGSTOP raise + wait4 WIFSTOPPED decode + PEEKDATA
    /// byte-exact via the tracer-side out-pointer (data is a
    /// VA in the tracer, not a return value -- the raw
    /// syscall put_user()s the word; data=0 is -EFAULT) +
    /// POKETEXT with re-peek readback + GETREGS
    /// into the real 27-field user_regs_struct + CONT resume +
    /// the exit-7 reap + the child's own observed-word report
    /// + post-exit GETREGS -ESRCH + the second fork's live
    /// nanosleep loop + ATTACH + the wait4 stop notification +
    /// SINGLESTEP's SIGTRAP + the post-DETACH re-attach probe
    /// + free-run exit 6 + dead-pid PEEKDATA -ESRCH +
    /// non-child ATTACH -EPERM.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25-ptrace-uart.h",
            "w25_ptrace(W25_PTRACE_TRACEME, 0, 0, 0)",
            "w25_kill(w25_getpid(), W25_SIGSTOP)",
            "w25_ptrace(W25_PTRACE_PEEKDATA, c, (unsigned long)addr,",
            "(unsigned long)&wbuf)",
            "w25_ptrace(W25_PTRACE_POKETEXT, c, (unsigned long)addr,",
            "w25_ptrace(W25_PTRACE_GETREGS, c, 0,",
            "w25_ptrace(W25_PTRACE_CONT, c, 0, 0)",
            "w25_ptrace(W25_PTRACE_ATTACH, c2, 0, 0)",
            "w25_ptrace(W25_PTRACE_SINGLESTEP, c2, 0, 0)",
            "w25_ptrace(W25_PTRACE_DETACH, c2, 0, 0)",
            "w25_ptrace(W25_PTRACE_ATTACH, 2, 0, 0)",
            "w25_ptrace(W25_PTRACE_DETACH, 2, 0, 0)",
            "w25_wait4(c, &st, 0)",
            "w25_wait4(c2, &st, 0)",
            "(st & 0xff) == 0x7f",
            "(st >> 8) & 0xff",
            "(st & 0x7f) == 0",
            "W25_CANARY",
            "W25_POKE_V",
            "regs.rip != 0",
            "regs.orig_rax <= 1024",
            "rc == -W25_ESRCH",
            "rc == -W25_EPERM",
            "sig == W25_SIGTRAP",
            "w25_exit_group(7)",
            "w25_exit_group(6)",
            "w25_exit_group(3)",
            "w25_pipe(ctl)",
            "w25_pipe(syn)",
            "veridian-ldd guest: w25pt init pid=",
            "veridian-ldd guest: w25pt tme",
            "veridian-ldd guest: w25pt fail tme",
            "veridian-ldd guest: w25pt pek",
            "veridian-ldd guest: w25pt fail pek",
            "veridian-ldd guest: w25pt pok",
            "veridian-ldd guest: w25pt fail pok",
            "veridian-ldd guest: w25pt grg",
            "veridian-ldd guest: w25pt fail grg",
            "veridian-ldd guest: w25pt cnt",
            "veridian-ldd guest: w25pt fail cnt",
            "veridian-ldd guest: w25pt xit",
            "veridian-ldd guest: w25pt fail xit",
            "veridian-ldd guest: w25pt obs",
            "veridian-ldd guest: w25pt fail obs",
            "veridian-ldd guest: w25pt esx",
            "veridian-ldd guest: w25pt fail esx",
            "veridian-ldd guest: w25pt att",
            "veridian-ldd guest: w25pt fail att",
            "veridian-ldd guest: w25pt stp",
            "veridian-ldd guest: w25pt fail stp",
            "veridian-ldd guest: w25pt rat",
            "veridian-ldd guest: w25pt fail rat",
            "veridian-ldd guest: w25pt dtc",
            "veridian-ldd guest: w25pt fail dtc",
            "veridian-ldd guest: w25pt esr",
            "veridian-ldd guest: w25pt fail esr",
            "veridian-ldd guest: w25pt epm",
            "veridian-ldd guest: w25pt fail epm",
            "veridian-ldd guest: w25pt all tme=",
            "veridian-ldd guest: w25px tme rc=0",
            "veridian-ldd guest: w25px fail tme",
            "veridian-ldd guest: w25px lup pid=",
            "__attribute__((naked)) void _start(void)",
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        // The counted marks emit only after the stage verdicts
        // are known: every `w25pt/w25px fail <stage>` string in
        // the persona carries the `fail` token between the
        // prefix and the stage name -- the census needles can
        // structurally never match them.
        let fail_marks = init.matches(" guest: w25pt fail ").count()
            + init.matches(" guest: w25px fail ").count();
        assert!(fail_marks >= 10, "fail-mark set thinned: {fail_marks}");
        // The wire-order contract: the TRACEME leg's stages
        // precede the attach leg's -- check the string sites
        // sit in order.
        let tme = init.find("w25_ptrace(W25_PTRACE_TRACEME").unwrap();
        let pek = init.find("w25_ptrace(W25_PTRACE_PEEKDATA, c,").unwrap();
        let pok = init.find("w25_ptrace(W25_PTRACE_POKETEXT, c,").unwrap();
        let grg = init.find("w25_ptrace(W25_PTRACE_GETREGS, c, 0,").unwrap();
        let cnt = init.find("w25_ptrace(W25_PTRACE_CONT, c, 0, 0)").unwrap();
        let att = init
            .find("w25_ptrace(W25_PTRACE_ATTACH, c2, 0, 0)")
            .unwrap();
        let stp = init
            .find("w25_ptrace(W25_PTRACE_SINGLESTEP, c2, 0, 0)")
            .unwrap();
        let epm = init.find("w25_ptrace(W25_PTRACE_ATTACH, 2, 0, 0)").unwrap();
        assert!(
            tme < pek && pek < pok && pok < grg && grg < cnt && cnt < att && att < stp && stp < epm,
            "persona stage order wrong"
        );
        let uart = read_anchor(UART_H);
        for needle in [
            "w25-proc-uart.h",
            "W25_SYS_kill   62",
            "W25_SYS_ptrace 101",
            "W25_PTRACE_TRACEME    0",
            "W25_PTRACE_PEEKTEXT   1",
            "W25_PTRACE_PEEKDATA   2",
            "W25_PTRACE_POKETEXT   4",
            "W25_PTRACE_POKEDATA   5",
            "W25_PTRACE_CONT       7",
            "W25_PTRACE_SINGLESTEP 9",
            "W25_PTRACE_GETREGS    12",
            "W25_PTRACE_ATTACH     16",
            "W25_PTRACE_DETACH     17",
            "W25_SIGTRAP 5",
            "W25_SIGSTOP 19",
            "W25_EPERM  1",
            "W25_ESRCH  3",
            "W25_EIO    5",
            "W25_ENOSYS 38",
            "struct w25_user_regs",
            "unsigned long orig_rax;",
            "unsigned long rip;",
            "unsigned long cs;",
            "unsigned long rsp;",
            "w25_sc4(W25_SYS_ptrace",
        ] {
            assert!(uart.contains(needle), "uart header missing {needle}");
        }
        // The shared door is byte-frozen by sibling rev pins --
        // it keeps carrying the raw-syscall layer this lane
        // rides (open/read/pipe/fork/wait4/nanosleep/pause)
        // unchanged.
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_open       2",
            "W25_SYS_close      3",
            "W25_SYS_pipe       22",
            "W25_SYS_nanosleep  35",
            "W25_SYS_getpid     39",
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
            "W25_SYS_getppid    110",
            "W25_SYS_exit_group 231",
            "w25_com1_raw",
            "w25_ln_flush",
        ] {
            assert!(shared.contains(needle), "shared header missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-ptrace-initramfs",
            "w25-ptrace-init.c",
            "-nostdlib",
            "070701",
            "dev/console",
            "dev/ttyS0",
            "TRAILER!!!",
            "[w25pt-ptrace] packed",
            "target/linux-guest",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The committed carrier log carries the whole ptrace
    /// chain verbatim and in causal order -- the wire order
    /// IS the proof: init < tme(px) < tme < pek < pok < grg
    /// < cnt < xit < obs < esx < lup(px) < att < stp < rat
    /// < dtc < esr < epm < all < census.
    #[test]
    fn carrier_log_ptrace_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25pt init pid=1 ppid=0",
            "w25px tme rc=0 a=0x",
            "v=0x50ba5ec0ffee1122",
            "w25pt tme st=0000137f sig=19 ok=1",
            "w25pt pek a=0x",
            "w25pt pok a=0x",
            "w=0xdead5eedc0de7744",
            "rb=0xdead5eedc0de7744",
            "w25pt grg rip=0x",
            "w25pt cnt rc=0 ok=1",
            "w25pt xit st=00000700 xst=7 ok=1",
            "w25pt obs v=0xdead5eedc0de7744 ok=1",
            "w25pt esx rc=-3 ok=1",
            "w25px lup pid=",
            "w25pt att rc=0 st=",
            "w25pt stp rc=0 st=",
            "w25pt rat rc=",
            "w25pt dtc rc=0 st=",
            "w25pt esr rc=-3 ok=1",
            "w25pt epm rc=-1 ok=1",
            "w25pt all tme=1 pek=1 pok=1 grg=1 cnt=1 xit=1 obs=1 esx=1 att=1 stp=1 rat=1 dtc=1 esr=1 epm=1 ok=1",
            "w25pt done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The TRACEME stop decoded real: si_status 0x137f
        // carries the SIGSTOP the child raised.
        let tme = log
            .lines()
            .find(|l| l.contains("w25pt tme st="))
            .unwrap_or("");
        assert!(tme.contains("st=0000137f"), "tme status != 0x137f");
        assert_eq!(field(tme, "sig="), 19, "tme stop signal != 19");
        // PEEKDATA read the child's self-reported canary word
        // byte-exact: the line's `v=` is the peeked value.
        let pek = log
            .lines()
            .find(|l| l.contains("w25pt pek a=0x"))
            .unwrap_or("");
        assert!(pek.contains("v=0x50ba5ec0ffee1122"), "peek readback wrong");
        // The poke installed W25_POKE_V and the re-peek read
        // it back -- and the RESUMED child's own canary read
        // returns the same word (the tracee observed the
        // mutation in its own address space).
        let pok = log
            .lines()
            .find(|l| l.contains("w25pt pok a=0x"))
            .unwrap_or("");
        assert!(pok.contains("w=0xdead5eedc0de7744"), "poke word wrong");
        assert!(pok.contains("rb=0xdead5eedc0de7744"), "re-peek wrong");
        let obs = log
            .lines()
            .find(|l| l.contains("w25pt obs v=0x"))
            .unwrap_or("");
        assert!(
            obs.contains("v=0xdead5eedc0de7744"),
            "child observed != poke"
        );
        // GETREGS filled a live register set: rip nonzero and
        // under the user-canonical bound, orig_rax a real
        // syscall number.
        let grg = log
            .lines()
            .find(|l| l.contains("w25pt grg rip=0x"))
            .unwrap_or("");
        assert!(grg.contains(" ok=1"), "grg verdict not ok");
        assert!(grg.contains(" orx="), "orig_rax field missing");
        // The reaped tracee's exit: st=0x0700, exit status 7.
        let xit = log
            .lines()
            .find(|l| l.contains("w25pt xit st="))
            .unwrap_or("");
        assert!(xit.contains("st=00000700"), "child A status != 0x700");
        assert_eq!(field(xit, "xst="), 7, "child A exit status != 7");
        // The attach leg: the seized child stopped (sig field
        // verbatim), the single step re-stopped it on SIGTRAP.
        let att = log
            .lines()
            .find(|l| l.contains("w25pt att rc="))
            .unwrap_or("");
        assert_eq!(sfield(att, "rc="), 0, "ATTACH rc != 0");
        assert_eq!(field(att, "sig="), 19, "ATTACH stop signal != 19");
        assert_eq!(field(att, "ok="), 1, "att verdict not ok");
        let stp = log
            .lines()
            .find(|l| l.contains("w25pt stp rc="))
            .unwrap_or("");
        assert_eq!(sfield(stp, "rc="), 0, "SINGLESTEP rc != 0");
        assert_eq!(field(stp, "sig="), 5, "step stop signal != SIGTRAP");
        assert_eq!(field(stp, "ok="), 1, "stp verdict not ok");
        // The released tracee free-ran to exit 6.
        let dtc = log
            .lines()
            .find(|l| l.contains("w25pt dtc rc="))
            .unwrap_or("");
        assert_eq!(field(dtc, "xst="), 6, "child B exit status != 6");
        // The honest refusals: -ESRCH on the dead pid, -EPERM
        // on the non-child kthreadd seize.
        let esr = log
            .lines()
            .find(|l| l.contains("w25pt esr rc="))
            .unwrap_or("");
        assert_eq!(sfield(esr, "rc="), -3, "dead-pid peek != -ESRCH");
        let epm = log
            .lines()
            .find(|l| l.contains("w25pt epm rc="))
            .unwrap_or("");
        assert_eq!(sfield(epm, "rc="), -1, "non-child attach != -EPERM");
        // The aggregate: every parent verdict held.
        let all = log
            .lines()
            .find(|l| l.contains("w25pt all tme="))
            .unwrap_or("");
        assert_eq!(field(all, "ok="), 1, "all verdict not ok");
        // No abort mark ever printed.
        for abort in [
            "w25pt fail tme",
            "w25pt fail pek",
            "w25pt fail pok",
            "w25pt fail grg",
            "w25pt fail cnt",
            "w25pt fail xit",
            "w25pt fail obs",
            "w25pt fail esx",
            "w25pt fail att",
            "w25pt fail stp",
            "w25pt fail rat",
            "w25pt fail dtc",
            "w25pt fail esr",
            "w25pt fail epm",
            "w25px fail tme",
        ] {
            assert_eq!(find(&log, abort), 0, "abort mark seen: {abort}");
        }
        // Wire order IS the causal proof.
        let ini = log.find("w25pt init pid=").unwrap();
        let xtm = log.find("w25px tme rc=0").unwrap();
        let tme2 = log.find("w25pt tme st=").unwrap();
        let pek2 = log.find("w25pt pek a=0x").unwrap();
        let pok2 = log.find("w25pt pok a=0x").unwrap();
        let grg2 = log.find("w25pt grg rip=0x").unwrap();
        let cnt = log.find("w25pt cnt rc=0").unwrap();
        let xit2 = log.find("w25pt xit st=").unwrap();
        let obs2 = log.find("w25pt obs v=0x").unwrap();
        let esx = log.find("w25pt esx rc=").unwrap();
        let xlp = log.find("w25px lup pid=").unwrap();
        let att2 = log.find("w25pt att rc=").unwrap();
        let stp2 = log.find("w25pt stp rc=").unwrap();
        let rat = log.find("w25pt rat rc=").unwrap();
        let dtc2 = log.find("w25pt dtc rc=").unwrap();
        let esr2 = log.find("w25pt esr rc=").unwrap();
        let epm2 = log.find("w25pt epm rc=").unwrap();
        let allp = log.find("w25pt all tme=").unwrap();
        let cen = log.find("w25pt done: ini=").unwrap();
        assert!(
            ini < xtm
                && xtm < tme2
                && tme2 < pek2
                && pek2 < pok2
                && pok2 < grg2
                && grg2 < cnt
                && cnt < xit2
                && xit2 < obs2
                && obs2 < esx
                && esx < xlp
                && xlp < att2
                && att2 < stp2
                && stp2 < rat
                && rat < dtc2
                && dtc2 < esr2
                && esr2 < epm2
                && epm2 < allp
                && allp < cen,
            "ptrace chain wire order wrong"
        );
    }

    /// The `w25pt done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark -- with the raw log's own marker counts
    /// agreeing. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25pt done: ini="))
            .unwrap_or("");
        for (name, want) in [
            ("ini=", 1u64),
            ("tme=", 1),
            ("pek=", 1),
            ("pok=", 1),
            ("grg=", 1),
            ("cnt=", 1),
            ("xit=", 1),
            ("obs=", 1),
            ("esx=", 1),
            ("att=", 1),
            ("stp=", 1),
            ("rat=", 1),
            ("dtc=", 1),
            ("esr=", 1),
            ("epm=", 1),
            ("all=", 1),
            ("xtm=", 1),
            ("xlp=", 1),
        ] {
            assert_eq!(field(line, name), want, "census field {name} != {want}");
        }
        // The persona's own accounting agrees: one line per
        // stage, zero abort marks.
        for mark in [
            "w25pt init ",
            "w25pt tme ",
            "w25pt pek ",
            "w25pt pok ",
            "w25pt grg ",
            "w25pt cnt ",
            "w25pt xit ",
            "w25pt obs ",
            "w25pt esx ",
            "w25pt att ",
            "w25pt stp ",
            "w25pt rat ",
            "w25pt dtc ",
            "w25pt esr ",
            "w25pt epm ",
            "w25pt all ",
            "w25px tme ",
            "w25px lup ",
        ] {
            assert_eq!(find(&log, mark), 1, "marker count wrong: {mark}");
        }
    }

    /// The stage_span re-aim this lane's census pages
    /// demanded: the eighteen w25pt/w25px census arms +
    /// `w25pt done` print grew the FEATURED union ELF's first
    /// PT_LOAD one page -- re-measured on the built ELF
    /// (readelf per-segment page-span + 16 stack + DDENV,
    /// feature w22-virtio-console on): 139 PT_LOAD pages
    /// (114+14+11), demand 156, band re-aimed 3888..4044
    /// inside the same fence headroom.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-ptrace",
            "139 PT_LOAD",
            "demand 156",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1695): limit: 4044->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-ptrace",
            "PTRACE_TRACEME",
            "PTRACE_ATTACH",
            "PTRACE_DETACH",
            "PTRACE_PEEKDATA",
            "PTRACE_POKETEXT",
            "PTRACE_GETREGS",
            "PTRACE_CONT",
            "PTRACE_SINGLESTEP",
            "user_regs_struct",
            "SIGSTOP",
            "SIGTRAP",
            "ESRCH",
            "EPERM",
            "wait4",
            "w25pt all",
            "w25px",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-ptrace",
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
        assert!(tracker.contains("| w25-ptrace |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_ptrace\"",
            "\"| w25-ptrace |\"",
            "pub mod r_w25_ptrace;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-ptrace/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_ptrace.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_ptrace;"));
        assert!(successor_admits("| w25-ptrace |"));
    }
}
