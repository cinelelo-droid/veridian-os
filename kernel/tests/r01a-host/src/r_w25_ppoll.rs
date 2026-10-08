//! Lane `w25-ppoll`: host pins for the guest's
//! ppoll(2)/pselect6(2) surface proven end to end as the
//! measured object for the first time -- the precise-timeout
//! polling family on fd sets built from the surfaces the
//! sibling lanes already proved (datagram socketpair, pipe,
//! CLOCK_MONOTONIC timerfd): the NULL-fd pure sleep on a
//! non-jiffy-aligned nanosecond ask, the ready-fd immediate
//! return, the empty-pipe timeout expiry, the sigmask
//! install + pending-drain + restore semantics (a masked
//! SIGALRM stays pending inside the poll window and delivers
//! on the restore), a real-signal -EINTR interruption of the
//! unmasked wait, the pselect6 same-shape legs (including the
//! two-word `{sigmask, size}` pack form its 6th argument
//! carries), and the -EINVAL/-EFAULT refusal doors -- all
//! verified inside the guest's own Linux kernel under the
//! carrier. Evidence carried verbatim in
//! `kernel/logs/w25-ppoll/carrier-release.host-smp1-m768.log`.
//!
//! The guest's Linux carrier had never seen a ppoll or
//! pselect6 mark anywhere in the tree -- the precise-timeout
//! wait surface was unexercised. This lane's persona (one
//! static binary packed as a standalone initramfs, -nostdlib,
//! no busybox -- the w25 family pack shape) drives the chain
//! deterministically: every wait's verdict is the syscall's
//! own rc, the elapsed-window fields ride CLOCK_MONOTONIC
//! (the w24-guest-tick clocksource), and the signal legs reuse
//! the w25-itimer SA_SIGINFO + SA_RESTORER machinery with a
//! memory-only handler. Every mark emits AFTER its own rc
//! check carrying the rc verbatim. The leg's new `w25pp done`
//! census counts the twenty-one stage markers plus the cnt
//! mark's pp/ps/tm/st/dl per-syscall + delivery ledger fields.
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure
//! this lane's census arms were due. ZERO kernel/src bytes;
//! vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-ppoll-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-ppoll-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const SIG_H: &str = "tools/linux-guest/src/w25-sig-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-ppoll-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_PPOLL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-ppoll.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-ppoll/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: `sp=`/`ps=`/`st=` are suffix-collided by
    /// `w25pp`/`pst`/`psm` stage names on the done line -- the
    /// ledger parses ride the space-prefixed needles.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a signed `key=value` (the rc/errno read-outs are
    /// signed values like rc=-4 / rc=-22).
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
    /// present at tip: the twenty-one per-stage marker scans
    /// in the THR-line arm AND the tail-flush mirror, and the
    /// `w25pp done` census print naming every counter --
    /// printing strictly after w25-mremap's own `w25mr done:`
    /// census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25pp_ini",
            "let mut w25pp_ins",
            "let mut w25pp_sp",
            "let mut w25pp_pip",
            "let mut w25pp_tfc",
            "let mut w25pp_tfd",
            "let mut w25pp_slp",
            "let mut w25pp_rdy",
            "let mut w25pp_tmo",
            "let mut w25pp_msk",
            "let mut w25pp_ein",
            "let mut w25pp_psr",
            "let mut w25pp_pst",
            "let mut w25pp_psm",
            "let mut w25pp_eiv",
            "let mut w25pp_eis",
            "let mut w25pp_efa",
            "let mut w25pp_efb",
            "let mut w25pp_cls",
            "let mut w25pp_cnt",
            "let mut w25pp_all",
            "let mut w25pp_pp",
            "let mut w25pp_ps",
            "let mut w25pp_tm",
            "let mut w25pp_st",
            "let mut w25pp_dl",
            "contains(\"w25pp ini \")",
            "contains(\"w25pp ins \")",
            "contains(\"w25pp sp \")",
            "contains(\"w25pp pip \")",
            "contains(\"w25pp tfc \")",
            "contains(\"w25pp tfd \")",
            "contains(\"w25pp slp \")",
            "contains(\"w25pp rdy \")",
            "contains(\"w25pp tmo \")",
            "contains(\"w25pp msk \")",
            "contains(\"w25pp ein \")",
            "contains(\"w25pp psr \")",
            "contains(\"w25pp pst \")",
            "contains(\"w25pp psm \")",
            "contains(\"w25pp eiv \")",
            "contains(\"w25pp eis \")",
            "contains(\"w25pp efa \")",
            "contains(\"w25pp efb \")",
            "contains(\"w25pp cls \")",
            "contains(\"w25pp cnt \")",
            "contains(\"w25pp all \")",
            "w25pp done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twenty-one scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25pp_ini += 1",
            "w25pp_ins += 1",
            "w25pp_sp += 1",
            "w25pp_pip += 1",
            "w25pp_tfc += 1",
            "w25pp_tfd += 1",
            "w25pp_slp += 1",
            "w25pp_rdy += 1",
            "w25pp_tmo += 1",
            "w25pp_msk += 1",
            "w25pp_ein += 1",
            "w25pp_psr += 1",
            "w25pp_pst += 1",
            "w25pp_psm += 1",
            "w25pp_eiv += 1",
            "w25pp_eis += 1",
            "w25pp_efa += 1",
            "w25pp_efb += 1",
            "w25pp_cls += 1",
            "w25pp_cnt += 1",
            "w25pp_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "ins", "sp", "pip", "tfc", "tfd", "slp", "rdy", "tmo", "msk", "ein", "psr",
            "pst", "psm", "eiv", "eis", "efa", "efb", "cls", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25pp {stage} \") {{"))
                    .count(),
                2,
                "w25pp {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-mremap's `w25mr done: ini=` line.
        let mr = leg.find("w25mr done: ini=").unwrap();
        let mine = leg.find("w25pp done: ini=").unwrap();
        assert!(mr < mine, "ppoll census must print after mremap's");
        // The dispatch's per-syscall call ledger: a decimal
        // field parser fed from the `w25pp cnt ` mark at BOTH
        // arm sites, printed on the done line. The needles ride
        // a leading space -- bare `pp=`/`ps=`/`st=` would be
        // suffix-collided by the line's own stage fields.
        for needle in [
            "fn w25pp_dec_field",
            "w25pp_dec_field(uart.line(n), \" pp=\")",
            "w25pp_dec_field(uart.line(n), \" ps=\")",
            "w25pp_dec_field(uart.line(n), \" tm=\")",
            "w25pp_dec_field(uart.line(n), \" st=\")",
            "w25pp_dec_field(uart.line(n), \" dl=\")",
            "w25pp_dec_field(uart.line(uart.pending()), \" pp=\")",
            "w25pp_dec_field(uart.line(uart.pending()), \" dl=\")",
            "print(\" pp=\");",
            "print(\" ps=\");",
            "print(\" tm=\");",
            "print(\" st=\");",
            "print(\" dl=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in [
            "w25pp_pp +=",
            "w25pp_ps +=",
            "w25pp_tm +=",
            "w25pp_st +=",
            "w25pp_dl +=",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the ppoll/pselect6 chain the
    /// evidence flows through: the readiness sources
    /// (socketpair, pipe, timerfd) -> the NULL-fd pure sleep
    /// -> the ready return -> the expiry -> the masked-window
    /// sigmask leg -> the -EINTR leg -> the three pselect6
    /// same-shape legs -> the -EINVAL/-EFAULT doors ->
    /// teardown -> ledger -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25pp_socketpair(W25PP_AF_UNIX, W25PP_SOCK_DGRAM, 0, sv)",
            "w25_pipe(pf)",
            "w25pp_timerfd_create(W25PP_CLOCK_MONOTONIC, 0)",
            "w25pp_timerfd_settime(tfd, 0, &it, 0)",
            "w25pp_ppoll(fds1, 1, &ts, 0)",
            "w25pp_ppoll(0, 0, &ts, 0)",
            "w25pp_ppoll(0, 0, &ts, &mask_alrm)",
            "w25pp_ppoll((struct w25pp_pollfd *)0xdeadbee0ul, 1, &ts",
            "w25pp_pselect6(sv[1] + 1, rdset, 0, 0, &ts, 0)",
            "w25pp_pselect6(0, 0, 0, 0, &ts, 0)",
            "w25pp_pselect6(0, 0, 0, 0, &ts, &pack)",
            "w25pp_pselect6(sv[1] + 1, (unsigned long *)0xdeadbee0ul",
            "w25pp_arm_alarm(60000)",
            "w25pp_arm_alarm(50000)",
            "w25_rt_sigaction(W25PP_SIGALRM, act, 0)",
            "w25pp_restorer",
            "w25pp_handler",
            "W25_SIGBIT(W25PP_SIGALRM)",
            "pack.ss_len = 8",
            "w25pp_mono_ns",
            "w25pp_fd_zero",
            "w25pp_fd_set",
            "w25pp_fd_isset",
            "w25pp ini pid=",
            "w25pp ins rc=",
            "w25pp sp rc=",
            "w25pp pip rc=",
            "w25pp tfc rc=",
            "w25pp tfd rc=",
            "w25pp slp rc=",
            "w25pp rdy rc=",
            "w25pp tmo rc=",
            "w25pp msk rc=",
            "w25pp ein rc=",
            "w25pp psr rc=",
            "w25pp pst rc=",
            "w25pp psm rc=",
            "w25pp eiv rc=",
            "w25pp eis rc=",
            "w25pp efa rc=",
            "w25pp efb rc=",
            "w25pp cls u=",
            "w25pp cnt pp=",
            "w25pp all ini=",
            "w25pp fail ",
        ] {
            assert!(init.contains(needle), "w25-ppoll-init.c missing {needle}");
        }
        // The measured doors fire the real syscalls the
        // evidence claims: eight ppoll legs (tfd, slp, rdy,
        // tmo, msk, ein, eiv, efa), five pselect6 legs (psr,
        // pst, psm, eis, efb) -- the persona's own ledger
        // counts them. The counts include each wrapper's own
        // definition line only where the pattern literally
        // matches the call shape; `w25pp_ppoll(` appears in the
        // wrapper signature too, so the call sites alone are
        // asserted via the mark-emission census below.
        assert_eq!(
            init.matches("w25pp_ppoll(fds1").count()
                + init.matches("w25pp_ppoll(0, 0").count()
                + init
                    .matches("w25pp_ppoll((struct w25pp_pollfd *)0xdeadbee0ul")
                    .count(),
            8,
            "expected 8 ppoll legs"
        );
        assert_eq!(
            init.matches("w25pp_pselect6(sv[1] + 1").count()
                + init.matches("w25pp_pselect6(0, 0").count(),
            5,
            "expected 5 pselect6 legs"
        );
        // The literals the wire records byte-exact: the
        // ns-precision asks and the errnos.
        for needle in [
            "60500000",
            "55000000",
            "65250000",
            "300000000",
            "400000000",
            "1000000000",
            "0xdeadbee0ul",
            "-W25PP_EINTR",
            "-W25PP_EINVAL",
            "-W25PP_EFAULT",
            "W25PP_POLLIN",
        ] {
            assert!(init.contains(needle), "value literal missing {needle}");
        }
        // The door header carries the two wait-syscall numbers,
        // the readiness-source doors, the signal doors, the
        // fd_set/pollfd ABI shapes, and the errnos the refusal
        // doors ride.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25PP_SYS_pselect6        270",
            "W25PP_SYS_ppoll           271",
            "W25PP_SYS_socketpair      53",
            "W25PP_SYS_timerfd_create  283",
            "W25PP_SYS_timerfd_settime 286",
            "W25PP_SYS_setitimer       38",
            "W25PP_SYS_clock_gettime   228",
            "W25PP_POLLIN  0x0001",
            "W25PP_SIGALRM         14",
            "W25PP_EINTR  4",
            "W25PP_EINVAL 22",
            "W25PP_EFAULT 14",
            "struct w25pp_pollfd",
            "struct w25pp_sigpack",
            "w25pp_sc6",
            "w25-sig-uart.h",
        ] {
            assert!(uart.contains(needle), "w25-ppoll-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_pause      34",
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_ioperm     173",
            "W25_SYS_pipe       22",
            "W25_SYS_exit_group 231",
            "W25_SYS_mount      165",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let sig = read_anchor(SIG_H);
        for needle in [
            "W25_SYS_rt_sigaction   13",
            "W25_SYS_rt_sigprocmask 14",
            "W25_SYS_rt_sigreturn   15",
            "W25_SIGBIT",
        ] {
            assert!(sig.contains(needle), "w25-sig-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-ppoll-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/ttyS0",
            "w25-ppoll-uart.h",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated ppoll/pselect6 surface -- the
    /// timerfd readiness, the NULL-fd ns-precision sleep, the
    /// ready-fd immediate return, the empty-pipe expiry, the
    /// sigmask install + pending-drain + restore, the real
    /// -EINTR interruption, the pselect6 same-shape legs with
    /// the two-word pack, the -EINVAL/-EFAULT doors -- with
    /// the aggregate, the census, and the wire order asserted.
    #[test]
    fn carrier_log_ppoll_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25pp ini pid=",
            "w25pp ins rc=",
            "w25pp sp rc=",
            "w25pp pip rc=",
            "w25pp tfc rc=",
            "w25pp tfd rc=",
            "w25pp slp rc=",
            "w25pp rdy rc=",
            "w25pp tmo rc=",
            "w25pp msk rc=",
            "w25pp ein rc=",
            "w25pp psr rc=",
            "w25pp pst rc=",
            "w25pp psm rc=",
            "w25pp eiv rc=",
            "w25pp eis rc=",
            "w25pp efa rc=",
            "w25pp efb rc=",
            "w25pp cls u=",
            "w25pp cnt pp=",
            "w25pp all ini=",
            "w25pp done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25pp ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // ins: the SA_SIGINFO SIGALRM install returned rc 0.
        let ins = log
            .lines()
            .find(|l| l.contains("w25pp ins rc="))
            .unwrap_or("");
        assert_eq!(sfield(ins, "rc="), 0, "sigaction rc != 0");
        assert_eq!(field(ins, " ok="), 1, "ins stage verdict != 1");
        // sp/pip/tfc: the three readiness sources minted.
        let sp = log
            .lines()
            .find(|l| l.contains("w25pp sp rc="))
            .unwrap_or("");
        assert_eq!(sfield(sp, "rc="), 0, "socketpair rc != 0");
        assert_eq!(field(sp, " ok="), 1, "sp stage verdict != 1");
        let pip = log
            .lines()
            .find(|l| l.contains("w25pp pip rc="))
            .unwrap_or("");
        assert_eq!(sfield(pip, "rc="), 0, "pipe rc != 0");
        assert_eq!(field(pip, " ok="), 1, "pip stage verdict != 1");
        let tfc = log
            .lines()
            .find(|l| l.contains("w25pp tfc rc="))
            .unwrap_or("");
        assert!(field(tfc, "fd=") > 0, "timerfd fd not minted");
        assert_eq!(field(tfc, " ok="), 1, "tfc stage verdict != 1");
        // tfd: ppoll answered rc=1 with POLLIN and the read
        // returned expiration count 1.
        let tfd = log
            .lines()
            .find(|l| l.contains("w25pp tfd rc="))
            .unwrap_or("");
        assert_eq!(sfield(tfd, "rc="), 1, "tfd ppoll rc != 1");
        assert_eq!(field(tfd, "rv="), 1, "tfd revents != POLLIN");
        assert_eq!(field(tfd, "exp="), 1, "tfd expirations != 1");
        assert_eq!(field(tfd, " ok="), 1, "tfd stage verdict != 1");
        // slp: the NULL-fd pure sleep expired (rc=0).
        let slp = log
            .lines()
            .find(|l| l.contains("w25pp slp rc="))
            .unwrap_or("");
        assert_eq!(sfield(slp, "rc="), 0, "slp ppoll rc != 0");
        assert_eq!(field(slp, "ns="), 60500000, "slp ask drifted");
        assert_eq!(field(slp, " ok="), 1, "slp stage verdict != 1");
        // rdy: the ready socketpair fd answered rc=1 with
        // POLLIN inside the ceiling.
        let rdy = log
            .lines()
            .find(|l| l.contains("w25pp rdy rc="))
            .unwrap_or("");
        assert_eq!(sfield(rdy, "rc="), 1, "rdy ppoll rc != 1");
        assert_eq!(field(rdy, "rv="), 1, "rdy revents != POLLIN");
        assert_eq!(field(rdy, " ok="), 1, "rdy stage verdict != 1");
        // tmo: the empty pipe expired (rc=0).
        let tmo = log
            .lines()
            .find(|l| l.contains("w25pp tmo rc="))
            .unwrap_or("");
        assert_eq!(sfield(tmo, "rc="), 0, "tmo ppoll rc != 0");
        assert_eq!(field(tmo, " ok="), 1, "tmo stage verdict != 1");
        // msk: the sigmask leg -- the poll expired (rc=0), the
        // handler had not run before the call (h0=0) and had
        // run on the restore path when control returned (h1=1);
        // the latched si_signo is SIGALRM.
        let msk = log
            .lines()
            .find(|l| l.contains("w25pp msk rc="))
            .unwrap_or("");
        assert_eq!(sfield(msk, "rc="), 0, "msk ppoll rc != 0");
        assert_eq!(sfield(msk, "h0="), 0, "msk h0 != 0");
        assert_eq!(field(msk, "h1="), 1, "msk h1 != 1");
        assert_eq!(field(msk, "sig="), 14, "msk sig != SIGALRM");
        assert_eq!(field(msk, "sno="), 14, "msk sno != SIGALRM");
        assert_eq!(field(msk, " ok="), 1, "msk stage verdict != 1");
        // ein: a real SIGALRM cut the unmasked wait -- rc is
        // -EINTR verbatim, the handler ran (hit=2).
        let ein = log
            .lines()
            .find(|l| l.contains("w25pp ein rc="))
            .unwrap_or("");
        assert_eq!(sfield(ein, "rc="), -4, "ein door != -EINTR");
        assert_eq!(field(ein, "hit="), 2, "ein handler count != 2");
        assert_eq!(field(ein, " ok="), 1, "ein stage verdict != 1");
        // psr: pselect6 ready leg -- rc=1, the bit set.
        let psr = log
            .lines()
            .find(|l| l.contains("w25pp psr rc="))
            .unwrap_or("");
        assert_eq!(sfield(psr, "rc="), 1, "psr pselect6 rc != 1");
        assert_eq!(field(psr, "bit="), 1, "psr bit not set");
        assert_eq!(field(psr, " ok="), 1, "psr stage verdict != 1");
        // pst: pselect6 pure sleep expired (rc=0).
        let pst = log
            .lines()
            .find(|l| l.contains("w25pp pst rc="))
            .unwrap_or("");
        assert_eq!(sfield(pst, "rc="), 0, "pst pselect6 rc != 0");
        assert_eq!(field(pst, " ok="), 1, "pst stage verdict != 1");
        // psm: pselect6 masked leg via the two-word pack --
        // rc=0, hit=3.
        let psm = log
            .lines()
            .find(|l| l.contains("w25pp psm rc="))
            .unwrap_or("");
        assert_eq!(sfield(psm, "rc="), 0, "psm pselect6 rc != 0");
        assert_eq!(field(psm, "hit="), 3, "psm handler count != 3");
        assert_eq!(field(psm, " ok="), 1, "psm stage verdict != 1");
        // eiv/eis: the -EINVAL bad-timespec doors verbatim.
        for (mk, st) in [("w25pp eiv rc=", "eiv"), ("w25pp eis rc=", "eis")] {
            let l = log.lines().find(|l| l.contains(mk)).unwrap_or("");
            assert_eq!(sfield(l, "rc="), -22, "{st} door != -EINVAL");
            assert_eq!(field(l, " ok="), 1, "{st} stage verdict != 1");
        }
        // efa/efb: the -EFAULT unmapped-pointer doors verbatim.
        for (mk, st) in [("w25pp efa rc=", "efa"), ("w25pp efb rc=", "efb")] {
            let l = log.lines().find(|l| l.contains(mk)).unwrap_or("");
            assert_eq!(sfield(l, "rc="), -14, "{st} door != -EFAULT");
            assert_eq!(field(l, " ok="), 1, "{st} stage verdict != 1");
        }
        // cls: all five teardown closes returned rc 0.
        let cls = log
            .lines()
            .find(|l| l.contains("w25pp cls u="))
            .unwrap_or("");
        assert_eq!(field(cls, "u="), 5, "teardown count != 5");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // cnt: the leg ledger -- 8 ppoll doors, 5 pselect6
        // doors, 2 timerfd doors, 3 setitimer arms, 3
        // deliveries.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25pp cnt pp="))
            .unwrap_or("");
        assert_eq!(field(cnt, "pp="), 8, "cnt pp ledger != 8");
        assert_eq!(field(cnt, "ps="), 5, "cnt ps ledger != 5");
        assert_eq!(field(cnt, "tm="), 2, "cnt tm ledger != 2");
        assert_eq!(field(cnt, "st="), 3, "cnt st ledger != 3");
        assert_eq!(field(cnt, "dl="), 3, "cnt dl ledger != 3");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25pp all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "ins=", "sp=", "pip=", "tfc=", "tfd=", "slp=", "rdy=", "tmo=", "msk=", "ein=",
            "psr=", "pst=", "psm=", "eiv=", "eis=", "efa=", "efb=", "cls=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < ins < sp < pip < tfc < tfd < slp < rdy < tmo
        // < msk < ein < psr < pst < psm < eiv < eis < efa
        // < efb < cls < cnt < all < census.
        let mut prev = 0usize;
        for needle in [
            "w25pp ini pid=",
            "w25pp ins rc=",
            "w25pp sp rc=",
            "w25pp pip rc=",
            "w25pp tfc rc=",
            "w25pp tfd rc=",
            "w25pp slp rc=",
            "w25pp rdy rc=",
            "w25pp tmo rc=",
            "w25pp msk rc=",
            "w25pp ein rc=",
            "w25pp psr rc=",
            "w25pp pst rc=",
            "w25pp psm rc=",
            "w25pp eiv rc=",
            "w25pp eis rc=",
            "w25pp efa rc=",
            "w25pp efb rc=",
            "w25pp cls u=",
            "w25pp cnt pp=",
            "w25pp all ini=",
            "w25pp done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25pp done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25pp done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "ins=", "sp=", "pip=", "tfc=", "tfd=", "slp=", "rdy=", "tmo=", "msk=", "ein=",
            "psr=", "pst=", "psm=", "eiv=", "eis=", "efa=", "efb=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The pp/ps/tm/st/dl ledgers the done line binds are
        // the persona's verbatim cnt-mark fields: 8 ppoll
        // doors, 5 pselect6 doors, 2 timerfd doors, 3
        // setitimer arms, 3 deliveries. The needles ride a
        // leading space -- bare `sp=`/`ps=`/`st=` would
        // collide as suffixes on this line.
        assert_eq!(field(line, " pp="), 8, "census pp != 8");
        assert_eq!(field(line, " ps="), 5, "census ps != 5");
        assert_eq!(field(line, " tm="), 2, "census tm != 2");
        assert_eq!(field(line, " st="), 3, "census st != 3");
        assert_eq!(field(line, " dl="), 3, "census dl != 3");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25pp ini ",
            "w25pp ins ",
            "w25pp sp ",
            "w25pp pip ",
            "w25pp tfc ",
            "w25pp tfd ",
            "w25pp slp ",
            "w25pp rdy ",
            "w25pp tmo ",
            "w25pp msk ",
            "w25pp ein ",
            "w25pp psr ",
            "w25pp pst ",
            "w25pp psm ",
            "w25pp eiv ",
            "w25pp eis ",
            "w25pp efa ",
            "w25pp efb ",
            "w25pp cls ",
            "w25pp cnt ",
            "w25pp all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment ceil(filesz/4096) page-span
    /// + 16 stack + DDENV, feature w22-virtio-console on) --
    /// the twenty-one w25pp arms + the pp/ps/tm/st/dl ledger
    /// parses + `w25pp done` print grew the union ELF one page
    /// (first LOAD 136 -> 137); the lane's provenance entry
    /// records the measure verbatim in the loader's own chain.
    /// The armed literal binds the union re-measure: 164
    /// PT_LOAD pages (137+16+11) = demand 181, band
    /// 3888..4069, ELF sha256 0cc0094f...9cd1.
    /// The lane-era armed literal was "limit: 4069"
    /// (recorded verbatim; the live needle tracks the
    /// supersession chain through later unions).
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* heal (integrator, w25-sendfile union tip): armed literal superseded 4069 -> 4080 through the madvise..sendfile re-measure chain (merged-tip FEATURED 175 PT_LOAD = demand 192, sha 94bfbd8f) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-ppoll",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1691): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("164 PT_LOAD pages (137+16+11) = demand 181"),
            "union re-measure clause missing"
        );
        assert!(
            loader.contains("0cc0094fe3120edf9aa301b64cd964a0bf99e33f28c9af848ea00a72e6af9cd1"),
            "union ELF sha missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-ppoll",
            "ppoll",
            "pselect6",
            "POLLIN",
            "EINTR",
            "EINVAL",
            "EFAULT",
            "sigmask",
            "w25pp all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w25-ppoll", "RUNNER", "VERDICT", "run-w3-linux-guest-r2.sh"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits,
    /// END decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-ppoll |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_ppoll\"",
            "\"| w25-ppoll |\"",
            "pub mod r_w25_ppoll;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-ppoll/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_ppoll.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_ppoll;"));
        assert!(successor_admits("| w25-ppoll |"));
    }
}
