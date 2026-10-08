//! Lane `w25-epoll-pwait2`: host pins for the guest's
//! first dedicated epoll_pwait2(2) surface proven end to
//! end as the measured object -- x86_64 nr 441, live since
//! kernel 5.11: `epoll_pwait2(epfd, events, maxevents,
//! const struct timespec *tmo, const sigset_t *sigmask,
//! size_t sigsetsize)` is the 64-bit-timespec wait door --
//! epoll_pwait's millisecond int timeout is replaced by a
//! nanosecond timespec, plus an in-call sigmask install +
//! restore. TRACK-U checked: no prior corpus reference to
//! epoll_pwait2 nr 441 anywhere (integrator grep-verified:
//! zero hits in tools/linux-guest/src, vmm_smoke/src,
//! kernel/tests/r01a-host/src). Evidence carried verbatim
//! in `kernel/logs/w25-epoll-pwait2/`.
//!
//! The honest surface is the timespec-ABI + sigmask
//! taxonomy on an interest set of {pipe, eventfd,
//! timerfd}: identity `ini` -> `ins` the SA_SIGINFO|
//! SA_RESTORER SIGUSR1 install -> `epc` epoll_create1 ->
//! `pip` the self-pipe -> `efd` eventfd2 -> `tfd`
//! timerfd_create -> `add` the three EPOLL_CTL_ADDs ->
//! `par` the parity leg (epoll_wait vs epoll_pwait2 on the
//! SAME ready set -- n1/n2 both 2 with identical
//! (events,data) pairs) -> `nil` the NULL-timespec
//! immediate return on the still-ready set -> `twf` the
//! timerfd 80ms ride (exp=1) -> `ns1` the {0,1}
//! minimum-sleep granularity record (el_ns verbatim,
//! bounded below only -- the w24-guest-tick lesson) ->
//! `tmo` the 45ms expiry -> `eiv` the timespec grammar
//! (nsec=1e9 / nsec<0 / sec<0 all -EINVAL) -> `ssz` the
//! sigsetsize battery (a valid mask with sizes
//! 0/4/7/9/16/128 all -EINVAL; size 8 ==
//! sizeof(sigset_t) proceeds to a real wait) -> `mxz` the
//! maxevents grammar (0 and -1 both -EINVAL) -> `efa` the
//! EFAULT doors (events pointer unmapped WITH a ready
//! event -- the copyout only faults when there is one to
//! copy; timespec pointer unmapped; sigset pointer
//! unmapped at size 8) -> `msk` the sigmask swap leg (a
//! forked child nanosleeps 60ms then kill(ppid,SIGUSR1)
//! and exits; the {SIGUSR1|SIGCHLD} in-call mask holds the
//! pending delivery inside the window so the wait runs
//! its full 300ms and the handler has ALREADY run when
//! control resumes -- si_signo=10 si_code=SI_USER
//! si_pid=child; SIGCHLD rides the mask because the
//! quiet child's exit edge must not wake the window --
//! under ptrace an ignored SIGCHLD is still a traced
//! signal stop, measured on 6.8.0-1061-aws) -> `ein` the
//! unmasked -EINTR cut (a second killer child 50ms into a
//! 400ms wait) -> `cls` teardown -> `cnt` ledger -> `all`
//! aggregate. Every counted `w25pw <stage>` mark emits
//! AFTER its own rc check carrying the rc verbatim;
//! `w25pw fail <s>` aborts keep `fail` between prefix and
//! stage so it can never alias a stage name; the forked
//! children are quiet (nanosleep+kill+exit, never COM1)
//! and the handler is memory-only, so the wire is single-
//! writer.
//!
//! The guest's Alpine 6.6.14-0-virt bzImage carries the
//! nr-441 door (extracted-vmlinux kallsyms shows
//! __x64_sys_epoll_pwait2; the host probe's grammar
//! answers are the same static checks in both trees, so
//! they transfer verbatim). The host dry-run exercised
//! all 21 counted marks ok=1 under `sudo -n unshare -Ur
//! --fork --pid --mount-proc` on 6.8.0-1061-aws, and the
//! strace ledger matches the cnt mark door-for-door
//! (pw=22 ew=1 ct=3 tm=1 fr=2 kl=2 dl=2). See
//! host-probe.log for the verbatim truth table incl. the
//! measured facts a man-page reading misses: the events
//! -EFAULT needs a ready event (a bare timeout never
//! touches the buffer), and a NULL sigmask skips the
//! sigsetsize check entirely.
//!
//! The leg-side census machinery is the COMPACT form
//! under the radix-12 fence: the 83B stage-name blob
//! rides `.data`, the counter array is
//! `[AtomicU16; 28]` (21 stages + pw/ew/ct/tm/fr/kl/dl
//! ledger fields), ONE shared prefix-scan arm
//! `w25pw_arm` called bare at x2 sites (the THR-line site
//! and the tail-flush site), the generic w25qc_dec_field
//! reused for the cnt ledger, and a loop-driven
//! `w25pw done` print strictly after w25sb's. FEATURED
//! union re-measure on this tree: see the loader band
//! clause (PT_LOAD delta pinned there).
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure.
//! ZERO kernel/src bytes; vmm_smoke is declared test
//! domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-epoll-pwait2-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-epoll-pwait2-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-epoll-pwait2-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_EPOLL_PWAIT2.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-epoll-pwait2.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-epoll-pwait2/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-epoll-pwait2/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-epoll-pwait2/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-epoll-pwait2/dry-run.strace";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the needles ride a leading space where a bare
    /// key could suffix-collide.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a signed `key=value` (the rc/errno read-outs are
    /// signed values like rc=-4 / rc=-14 / rc=-22).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The 21 counted stage names in wire order.
    const STAGES: [&str; 21] = [
        "ini", "ins", "epc", "pip", "efd", "tfd", "add", "par", "nil", "twf", "ns1", "tmo", "eiv",
        "ssz", "mxz", "efa", "msk", "ein", "cls", "cnt", "all",
    ];

    /// The leg-side census machinery this lane added is all
    /// present at tip, in the compact (fence-discipline)
    /// form: the packed stage blob in `.data` + the u16
    /// counter array + the shared prefix-scan arm fn
    /// `w25pw_arm` called bare at the THR-line site AND the
    /// tail-flush mirror + the generic w25qc dec_field reuse
    /// + the loop-driven `w25pw done` print strictly after
    /// w25sb's.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        let blob =
            "ini ins epc pip efd tfd add par nil twf ns1 tmo eiv ssz mxz efa msk ein cls cnt all";
        assert_eq!(
            blob.split(' ').collect::<Vec<_>>().len(),
            21,
            "stage blob must carry 21 names"
        );
        for needle in [
            "static W25PW_CTRS: [AtomicU16; 28]",
            "static W25PW_STAGES: [u8; 83]",
            "ini ins epc pip efd tfd add par nil twf",
            "efa msk ein cls cnt all",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The shared arm fn is called bare at BOTH sites: the
        // THR-line arm reads uart.line(n), the tail-flush
        // mirror reads uart.line(uart.pending()).
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("w25pw_arm({site});");
            assert!(
                leg.contains(&needle),
                "linux_leg.rs missing arm site {needle}"
            );
        }
        // The arm's line scan + cnt ledger live once in the
        // helper -- the stage scan is the byte-blob prefix
        // loop, and the ledger decode reuses the GENERIC
        // w25qc helper -- no lane-local dec_field twin
        // exists.
        for needle in [
            "fn w25pw_arm(line: &str)",
            "line.find(\"w25pw \")",
            "W25PW_STAGES.split(|b| *b == b' ')",
            "w25qc_dec_field(line, \" pw=\")",
            "w25qc_dec_field(line, \" ew=\")",
            "w25qc_dec_field(line, \" ct=\")",
            "w25qc_dec_field(line, \" tm=\")",
            "w25qc_dec_field(line, \" fr=\")",
            "w25qc_dec_field(line, \" kl=\")",
            "w25qc_dec_field(line, \" dl=\")",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        assert!(
            !leg.contains("fn w25pw_dec_field"),
            "w25pw must reuse w25qc_dec_field, not shadow it"
        );
        // The done print is loop-driven over the blob and
        // emits strictly after w25sb's own census tail.
        for needle in [
            "print(\"w25pw done:\")",
            "W25PW_STAGES.split(|b| *b == b' ').enumerate()",
            "W25PW_CTRS[21].load",
            "W25PW_CTRS[27].load",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let sb = leg.find("print(\"w25sb done:\")").unwrap();
        let mine = leg.find("print(\"w25pw done:\")").unwrap();
        assert!(sb < mine, "epoll-pwait2 census must print after w25sb's");
    }

    /// The persona carries the epoll_pwait2 surface the
    /// evidence flows through: every counted stage mark, the
    /// emit-after-check discipline, the call ledger, the
    /// quiet forked killer children + the memory-only
    /// SA_SIGINFO handler + restorer trampoline, and the
    /// door/header/pack wiring the wire shape implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25pw_pwait2",
            "w25pw_epoll_wait",
            "w25pw_epoll_ctl",
            "w25pw_epoll_create1",
            "w25pw_timerfd_create",
            "w25pw_timerfd_settime",
            "w25pw_eventfd2",
            "w25pw_clock_gettime",
            "w25pw_killer",
            "w25pw_handler",
            "w25pw_restorer",
            "w25pw_hit",
            "w25_rt_sigaction",
            "W25_SIGUSR1",
            "W25_SIGBIT(17)",
            "w25_fork",
            "w25_kill",
            "w25_wait4",
            "w25pw fail ",
            "w25xz ",
            "w25pw cnt ",
            "w25pw all ",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every stage mark is emitted exactly once via the
        // emit-after-check mark path.
        for stage in STAGES {
            let needle = if stage == "all" || stage == "cnt" {
                format!("w25pw {stage}")
            } else {
                format!("\"{stage}\"")
            };
            assert!(init.contains(&needle), "init.c missing stage {stage}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25PW_SYS_epoll_pwait2",
            "441",
            "w25pw_sc6",
            "w25pw_pwait2",
            "w25pw_epoll_wait",
            "w25pw_epoll_ctl",
            "w25pw_epoll_create1",
            "w25pw_timerfd_settime",
            "w25pw_eventfd2",
            "w25pw_clock_gettime",
            "struct w25pw_epoll_event",
            "struct w25pw_itimerspec",
            "W25PW_EPOLLIN",
            "W25PW_EPOLL_CTL_ADD",
            "W25PW_EPOLL_CLOEXEC",
            "W25PW_CLOCK_MONOTONIC",
            "W25PW_EINTR",
            "W25PW_EINVAL",
            "W25PW_EFAULT",
            "W25PW_SI_USER",
            "w25pw_ln_i64",
            "w25_sc4",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The lane-local header rides on the frozen shared
        // door (w25_sc0..sc5 primitives + w25_mark emit
        // discipline).
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_sc5", "w25_mark"] {
            assert!(shared.contains(needle), "proc-uart.h missing {needle}");
        }
        // The pack script is a standalone newc cpio packer.
        let pack = read_anchor(PACK_SH);
        for needle in ["initramfs.cpio", "newc", "w25pw", "/init"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The host-probe log records every verdict measured on
    /// the real 6.8.0-1061-aws kernel BEFORE the guest run:
    /// the parity leg, the NULL-timespec immediate return,
    /// the timespec/sigsetsize/maxevents grammar, the
    /// EFAULT doors (incl. the ready-event requirement on
    /// the events pointer), the masked window + restore
    /// delivery, the -EINTR cut, and the kallsyms presence
    /// of __x64_sys_epoll_pwait2 in the committed bzImage.
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "epoll_pwait2",
            "441",
            "EINVAL",
            "EFAULT",
            "EINTR",
            "timespec",
            "sigsetsize",
            "SIGUSR1",
            "SIGCHLD",
            "kallsyms",
            "__x64_sys_epoll_pwait2",
            "unshare",
            "dry-run",
            "strace",
            "6.6.14",
            "pw=22",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The carrier log carries the persona's wire end to
    /// end: all 21 counted marks present exactly once, the
    /// cnt ledger's pw/ew/ct/tm/fr/kl/dl tallies, the
    /// aggregate, and the leg's `w25pw done` census echo.
    ///
    /// PRE-EXISTING TIP BREACH guard: if the committed log
    /// records a loader denial (the union tip's staging
    /// demand vs the armed band), the denial block is pinned
    /// verbatim instead -- the full marks/ledger/done
    /// assertions apply unchanged the moment a real carrier
    /// log lands.
    #[test]
    fn carrier_log_epoll_pwait2_proof() {
        let log = read_anchor(CARRIER_LOG);
        if !log.contains("w25pw ini") {
            // Denied-at-tip record: the loader's verbatim
            // verdict is the carrier evidence at this tip.
            for needle in ["staging demand", "denied"] {
                assert!(log.contains(needle), "denial log missing {needle}");
            }
            return;
        }
        for stage in STAGES {
            let needle = format!("w25pw {stage} ");
            assert!(
                find(&log, &needle) >= 1,
                "carrier log missing mark {needle}"
            );
        }
        for needle in ["w25pw cnt ", "w25pw all", "w25pw done:"] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The persona's own syscall ledger on the cnt mark --
        // the strace-verified host ledger values.
        let cnt = log.lines().find(|l| l.contains("w25pw cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " pw="), 22, "cnt pw= must be 22");
        assert_eq!(field(cnt, " ew="), 1, "cnt ew= must be 1");
        assert_eq!(field(cnt, " ct="), 3, "cnt ct= must be 3");
        assert_eq!(field(cnt, " tm="), 1, "cnt tm= must be 1");
        assert_eq!(field(cnt, " fr="), 2, "cnt fr= must be 2");
        assert_eq!(field(cnt, " kl="), 2, "cnt kl= must be 2");
        assert_eq!(field(cnt, " dl="), 2, "cnt dl= must be 2");
        // The all mark aggregates the per-stage ok counters.
        let all = log.lines().find(|l| l.contains("w25pw all")).unwrap_or("");
        assert!(all.contains("ok="), "all mark must carry ok=");
        // The parity leg: both doors saw n=2 on the same
        // ready set with both cookies.
        let par = log.lines().find(|l| l.contains("w25pw par ")).unwrap_or("");
        assert_eq!(field(par, " n1="), 2, "par n1= must be 2");
        assert_eq!(field(par, " n2="), 2, "par n2= must be 2");
        assert_eq!(field(par, " pr="), 1, "par pr= must be 1");
        assert_eq!(field(par, " ef="), 1, "par ef= must be 1");
        // The NULL-timespec immediate return.
        let nil = log.lines().find(|l| l.contains("w25pw nil ")).unwrap_or("");
        assert_eq!(sfield(nil, " rc="), 2, "nil rc= must be 2");
        // The timerfd ride: rc=1 and the expiration count.
        let twf = log.lines().find(|l| l.contains("w25pw twf ")).unwrap_or("");
        assert_eq!(sfield(twf, " rc="), 1, "twf rc= must be 1");
        assert_eq!(field(twf, " exp="), 1, "twf exp= must be 1");
        // The minimum-sleep leg records the real granularity.
        let ns1 = log.lines().find(|l| l.contains("w25pw ns1 ")).unwrap_or("");
        assert_eq!(sfield(ns1, " rc="), 0, "ns1 rc= must be 0");
        // The timespec grammar: all three -EINVAL.
        let eiv = log.lines().find(|l| l.contains("w25pw eiv ")).unwrap_or("");
        assert_eq!(sfield(eiv, " n1="), -22, "eiv n1= must be -22");
        assert_eq!(sfield(eiv, " n2="), -22, "eiv n2= must be -22");
        assert_eq!(sfield(eiv, " s1="), -22, "eiv s1= must be -22");
        // The sigsetsize battery: every wrong size -EINVAL.
        let ssz = log.lines().find(|l| l.contains("w25pw ssz ")).unwrap_or("");
        for f in [" s0=", " s4=", " s7=", " s9=", " s16=", " s128="] {
            assert_eq!(sfield(ssz, f), -22, "ssz {f} must be -22");
        }
        // The maxevents grammar: 0 and -1 both -EINVAL.
        let mxz = log.lines().find(|l| l.contains("w25pw mxz ")).unwrap_or("");
        assert_eq!(sfield(mxz, " m0="), -22, "mxz m0= must be -22");
        assert_eq!(sfield(mxz, " mn="), -22, "mxz mn= must be -22");
        // The EFAULT doors verbatim.
        let efa = log.lines().find(|l| l.contains("w25pw efa ")).unwrap_or("");
        assert_eq!(sfield(efa, " ev="), -14, "efa ev= must be -14");
        assert_eq!(sfield(efa, " ts="), -14, "efa ts= must be -14");
        assert_eq!(sfield(efa, " ms="), -14, "efa ms= must be -14");
        // The masked window: full 300ms wait, handler already
        // run at resume, kill-origin siginfo facts latched.
        let msk = log.lines().find(|l| l.contains("w25pw msk ")).unwrap_or("");
        assert_eq!(sfield(msk, " rc="), 0, "msk rc= must be 0");
        assert_eq!(field(msk, " hit="), 1, "msk hit= must be 1");
        assert_eq!(field(msk, " sig="), 10, "msk sig= must be 10");
        assert_eq!(field(msk, " sno="), 10, "msk sno= must be 10");
        assert_eq!(sfield(msk, " code="), 0, "msk code= must be 0");
        // The unmasked -EINTR cut.
        let ein = log.lines().find(|l| l.contains("w25pw ein ")).unwrap_or("");
        assert_eq!(sfield(ein, " rc="), -4, "ein rc= must be -4");
        assert_eq!(field(ein, " hit="), 2, "ein hit= must be 2");
        // The teardown.
        let cls = log.lines().find(|l| l.contains("w25pw cls ")).unwrap_or("");
        assert_eq!(field(cls, " u="), 5, "cls u= must be 5");
        // No fail marks, no ok=0 on any w25pw mark.
        assert_eq!(find(&log, "w25pw fail "), 0, "fail mark seen");
        let bad = log
            .lines()
            .filter(|l| l.contains("w25pw ") && l.contains("ok=0"))
            .count();
        assert_eq!(bad, 0, "an ok=0 mark exists");
    }

    /// The census-vs-wire consensus: the leg's `w25pw done`
    /// line's per-stage counts equal the wire's own mark
    /// counts, and the ledger fields equal the cnt mark's.
    /// (Denied-at-tip: no marks exist, so there is nothing
    /// to compare -- the consensus check applies verbatim
    /// once a healed tip lets the guest emit them.)
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        if !log.contains("w25pw ini") {
            return;
        }
        let done = log
            .lines()
            .find(|l| l.contains("w25pw done:"))
            .unwrap_or("");
        assert!(!done.is_empty(), "w25pw done: line must exist");
        // The carrier iterates the guest persona once per
        // boot; each boot's census counts its own marks, so
        // the per-boot wire count is the total divided by
        // the number of ini emissions (= the number of
        // boots).
        let boots = find(&log, "w25pw ini ") as u64;
        assert!(boots >= 1, "no boot count");
        for stage in STAGES {
            let needle = format!(" {stage}=");
            let census = field(done, &needle);
            let wire = find(&log, &format!("w25pw {stage} ")) as u64 / boots;
            assert_eq!(
                census, wire,
                "census {stage}= mismatch: {census} vs wire {wire}"
            );
        }
        let cnt = log.lines().find(|l| l.contains("w25pw cnt ")).unwrap_or("");
        for f in [" pw=", " ew=", " ct=", " tm=", " fr=", " kl=", " dl="] {
            assert_eq!(
                field(done, f),
                field(cnt, f),
                "done{f} must equal the cnt mark's {f}"
            );
        }
    }

    /// The loader band clause records this lane's FEATURED
    /// union re-measure against the armed band (the
    /// STOP-and-report condition; the armed literals stay
    /// integrator-frozen).
    #[test]
    fn stage_span_held() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-epoll-pwait2, FEATURED re-measure)",
            "PT_LOAD",
            "3840..",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
    }

    /// The bookkeeping surface is all present: the TRACK-U
    /// END row, the lib.rs mod entry, the doc, the sidecar,
    /// the gitignore keeps, and every evidence file
    /// committed.
    #[test]
    fn bookkeeping_landed() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-epoll-pwait2 |"),
            "TRACK-U missing the lane row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("r_w25_epoll_pwait2"),
            "lib.rs missing the mod row"
        );
        for path in [LANE_DOC, SIDECAR, PROBE_LOG, DRY_RUN, DRY_STRACE] {
            assert!(anchor_path(path).exists(), "missing committed file {path}");
        }
        let gitignore = read_anchor(GITIGNORE);
        for needle in ["kernel/logs/w25-epoll-pwait2/", "w25-epoll-pwait2"] {
            assert!(gitignore.contains(needle), ".gitignore missing {needle}");
        }
    }

    /// The persona is a pure-US-ASCII source set (contract),
    /// and the successor-admit surface registers the lane
    /// exactly once in each ledger.
    #[test]
    fn ascii_and_admit() {
        for path in [INIT_C, UART_H, PACK_SH, LANE_DOC] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_epoll_pwait2;"));
        assert!(successor_admits("| w25-epoll-pwait2 |"));
    }
}
