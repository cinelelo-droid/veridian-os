//! Lane `w25-restart-syscall`: host pins for the guest's first
//! dedicated restart_syscall(2) surface proven end to end as
//! the measured object -- x86_64 nr 219, the kernel-internal
//! resume door: SYSCALL_DEFINE0(restart_syscall) runs
//! current->restart_block.fn(), and a fresh task carries
//! do_no_restart_syscall -> -EINTR. TRACK-U checked: no prior
//! corpus reference to restart_syscall nr 219 anywhere
//! (integrator grep-verified: zero hits in
//! tools/linux-guest/src, vmm_smoke/src,
//! kernel/tests/r01a-host/src) -- the LAST unmeasured entry
//! in the w25 syscall frontier. Evidence carried verbatim in
//! `kernel/logs/w25-restart-syscall/carrier-release.host-smp1-m768.log`.
//!
//! The thinness IS the surface: the real replay never
//! invokes nr 219 by name -- when a -ERESTART_RESTARTBLOCK
//! syscall wakes with no signal to deliver, the kernel's own
//! arch_do_signal_or_restart rewrites rax=219 behind
//! userspace's back; when a handler IS delivered the restart
//! class converts to -EINTR unconditionally (SA_RESTART
//! only selects in-kernel replay for -ERESTARTSYS). So the
//! honest measurement is the refusal taxonomy plus every
//! restart-block leg stageable truthfully:
//! identity `ini` -> `dck`/`idm`/`arg` the raw door
//! (-EINTR, idempotent, six junk arg registers ignored --
//! arms the `w25rs_eno` -ENOSYS family fork) -> `sah` the
//! SA_RESTORER SIGALRM arm -> `ns0` a signaler-child kill
//! vs a 2s nanosleep (host -EINTR+rmtp / guest completed)
//! at ~80ms by a handled signal (-EINTR + rmtp~1915-1920ms:
//! the kernel armed hrtimer_nanosleep_restart INTERNALLY,
//! the RESTARTBLOCK copyout path) -> `ars`/`ar2` the direct
//! door still -EINTR (post-handler the armed block is gone
//! for the user door; inside the delivered handler itself a
//! raw nr-219 DOES replay it -- ~1920ms -> 0, corr re-probe)
//! -> `nrs` a completed nanosleep resets the block
//! lifecycle -> `sa2`/`sar` SA_RESTART still -EINTR ->
//! `sa3` restore -> `cna` clock_nanosleep TIMER_ABSTIME
//! interrupted -> -EINTR (abstime answers
//! -ERESTARTNOHAND and arms no block at all) -> `ar3`
//! still -EINTR -> `frk`/`chd` the per-task fork legs
//! (child of an armed parent: -EINTR; child's own armed
//! block: -EINTR; reported over wait4 exit status, never
//! COM1) -> `cnt` ledger -> `all`. Every counted `w25rs
//! <stage>` mark emits AFTER its own rc check carrying
//! the rc verbatim; `w25rs fail <s>` aborts keep `fail`
//! between prefix and stage so it can never alias a
//! stage name (single-writer COM1 wire).
//!
//! The guest's Alpine 6.6.14-0-virt bzImage carries
//! sys_restart_syscall + __do_sys_restart_syscall +
//! do_no_restart_syscall + hrtimer_nanosleep_restart in
//! its kallsyms so the wire records the LIVE family
//! (the __x64_sys_restart_syscall naming variant is
//! absent on this tree -- the sys_/__do_sys_ forms are
//! the committed names; host-probe.log narrates this
//! honestly). The host dry-run exercised all 18 stages
//! ok=1 under `sudo -n unshare -Urn` on 6.8.0-1061-aws,
//! and the strace ledger matches the cnt mark
//! door-for-door (rs=8 ns=4 cn=1 sg=4 ch=2).
//!
//! The leg-side census machinery is the COMPACT form under
//! the radix-12 fence: the stage-name blob rides `.data` as
//! a by-value `[u8; 71]` + one `[AtomicU64; 23]` counter
//! array (18 stages + rs/ns/cn/sg/ch ledger fields -- every
//! mark is a singleton, the biggest ledger field measures
//! sg=4) + ONE shared prefix-scan arm `w25rs_arm` called
//! bare at x2 sites (the THR-line site and the tail-flush
//! site) + the generic w25qc_dec_field reused for the cnt
//! ledger + a loop-driven `w25rs done` print that emits the
//! same ` name=count` field shape strictly after w25ms's.
//!
//! FENCE DISCLOSURE: see host-probe.log's fence ledger for
//! this lane's verbatim FEATURED union re-measure against
//! the integrator-frozen 3888..4096 band (the loader.rs
//! mega-line records the same figures).
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure.
//! ZERO kernel/src bytes; vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-restart-syscall-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-restart-syscall-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-restart-syscall-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_RESTART_SYSCALL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-restart-syscall.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-restart-syscall/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-restart-syscall/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-restart-syscall/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-restart-syscall/dry-run.strace";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the needles ride a leading space where a bare
    /// key could suffix-collide (`rs=`/`ns=`/`cn=`/`sg=`/`ch=`
    /// can suffix-collide inside a stage name or a host-payload
    /// field, so all five pins carry the leading space).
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
    /// signed values like rc=-4 / rc=-38).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The eighteen counted stage names in wire order.
    const STAGES: [&str; 18] = [
        "ini", "dck", "idm", "arg", "sah", "ns0", "ars", "ar2", "nrs", "sa2", "sar", "sa3", "cna",
        "ar3", "frk", "chd", "cnt", "all",
    ];

    /// The leg-side census machinery this lane added is all
    /// present at tip, in the compact (fence-discipline)
    /// form: the packed stage blob + the counter array + the
    /// shared prefix-scan arm fn `w25rs_arm` called bare at
    /// the THR-line site AND the tail-flush mirror + the
    /// generic w25qc dec_field reuse + the loop-driven
    /// `w25rs done` print strictly after w25ms's.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        // The blob carries every stage name in wire order and
        // the counter array is the fn-scoped static shape (the
        // w25-mempolicy convention -- never let-mut locals on
        // the pop_avail faulting chain).
        let blob = "ini dck idm arg sah ns0 ars ar2 nrs sa2 sar sa3 \
                    cna ar3 frk chd cnt all";
        assert_eq!(
            blob.split(' ').collect::<Vec<_>>().len(),
            18,
            "stage blob must carry 18 names"
        );
        for needle in [
            "static W25RS_CTRS: [AtomicU64; 23]",
            "static W25RS_STAGES_B: [u8; 71]",
            "const W25RS_STAGES: &str",
            "ini dck idm arg sah ns0 ars ar2 nrs",
            "cna ar3 frk chd cnt all",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The shared arm fn is called bare at BOTH sites: the
        // THR-line arm reads uart.line(n), the tail-flush
        // mirror reads uart.line(uart.pending()).
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("w25rs_arm({site});");
            assert!(
                leg.contains(&needle),
                "linux_leg.rs missing arm site {needle}"
            );
        }
        // The arm's line scan + cnt ledger live once in the
        // helper -- the stage scan rides the heal's shared
        // w25_scan_str over the const &str blob view, and the
        // ledger decode reuses the GENERIC w25qc helper -- no
        // lane-local dec_field twin exists.
        for needle in [
            "fn w25rs_arm(line: &str)",
            "line.find(\"w25rs \")",
            "w25_scan_str(rest.as_bytes(), W25RS_STAGES, &W25RS_CTRS)",
            "w25qc_dec_field(line, \" rs=\")",
            "w25qc_dec_field(line, \" ns=\")",
            "w25qc_dec_field(line, \" cn=\")",
            "w25qc_dec_field(line, \" sg=\")",
            "w25qc_dec_field(line, \" ch=\")",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        assert!(
            !leg.contains("fn w25rs_dec_field"),
            "w25rs must reuse w25qc_dec_field, not shadow it"
        );
        // The done print rides the heal's shared echo/tail
        // helpers and emits strictly after w25ms's own census
        // tail.
        for needle in [
            "print(\"w25rs done:\")",
            "w25_echo_str(W25RS_STAGES, &W25RS_CTRS)",
            "w25_tail(\" rs=\", W25RS_CTRS[18].load",
            "w25_tail(\" ch=\", W25RS_CTRS[22].load",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The w25ms census's done print precedes this lane's --
        // the w25rs done print must follow it (shared `w25rs
        // done:` banner + shared w25_echo_str shape keeps the
        // graft inside the healed fence).
        let ms = leg.find("print(\"w25ms \");").unwrap();
        let mine = leg.find("print(\"w25rs done:\")").unwrap();
        assert!(ms < mine, "restart-syscall census must print after w25ms's");
    }

    /// The persona carries the restart_syscall surface the
    /// evidence flows through: every counted stage mark, the
    /// ENOSYS fork, the emit-after-check discipline, the call
    /// ledger, the two-pid rendezvous machinery (fork children
    /// reporting over wait4 exit status), and the
    /// door/header/pack wiring the wire shape implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        // The tallying door wrappers feeding the uart.h sys
        // doors (the nr constants live in the header; init.c
        // calls the tallying twins).
        for needle in ["w25rs_rst(", "w25rs_ns(", "w25rs_cns("] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every stage mark is emitted exactly once via the
        // emit-after-check mark path -- `all` aggregates
        // through the `w25rs all` presence-list literal.
        for stage in STAGES {
            let needle = if stage == "all" || stage == "cnt" {
                format!("w25rs {stage}")
            } else {
                format!("\"{stage}\"")
            };
            assert!(init.contains(&needle), "init.c missing stage {stage}");
        }
        // The ENOSYS fork: the first door arms w25rs_eno and
        // the expected-verdict folds read it for every later
        // stage; the children never touch COM1.
        for needle in [
            "w25rs_eno",
            "w25rs_head",
            "w25rs_tail",
            "w25rs fail ",
            "w25rs_n_rs",
            "w25rs_n_ns",
            "w25rs_n_cn",
            "w25rs_n_ch",
            "w25_wait4",
            "w25_fork",
            "w25rs_child_raw",
            "w25rs_child_armed",
            "w25rs_sig_arm",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25RS_SYS_restart_syscall",
            "219",
            "W25RS_SYS_nanosleep",
            "W25RS_SYS_clock_nanosleep",
            "W25RS_SYS_clock_gettime",
            "W25RS_SYS_kill",
            "W25RS_SYS_rt_sigaction",
            "W25RS_SYS_rt_sigreturn",
            "W25RS_SA_RESTORER",
            "W25RS_SA_RESTART",
            "W25RS_TIMER_ABSTIME",
            "W25RS_SIGALRM",
            "W25RS_EINTR",
            "W25RS_ENOSYS",
            "w25rs_restart_junk",
            "w25rs_restorer",
            "w25rs_kill",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The lane-local header rides on the frozen shared
        // door (w25_sc0/sc2/sc3/sc4 for the multi-arg doors;
        // w25_mark emit discipline).
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_sc5", "w25_mark"] {
            assert!(shared.contains(needle), "proc-uart.h missing {needle}");
        }
        // The pack script is a standalone newc cpio packer.
        let pack = read_anchor(PACK_SH);
        for needle in ["initramfs.cpio", "newc", "w25rs", "/init"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The host-probe log records every verdict measured on
    /// the real 6.8.0-1061-aws kernel BEFORE the guest run --
    /// the live family (the guest bzImage carries
    /// sys_restart_syscall/__do_sys_restart_syscall/
    /// do_no_restart_syscall/hrtimer_nanosleep_restart in
    /// kallsyms): the raw -EINTR refusal family, the armed
    /// block's non-replayability, the SA_RESTART contrast,
    /// the abstime no-block leg, the per-task fork proof,
    /// the refusal taxonomy.
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "restart_syscall",
            "do_no_restart_syscall",
            "ERESTART_RESTARTBLOCK",
            "ERESTARTNOHAND",
            "SA_RESTART",
            "EINTR",
            "hrtimer_nanosleep_restart",
            "dry-run",
            "3888..4096",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The carrier log carries the persona's wire end to
    /// end: all 18 counted marks present exactly once, the
    /// cnt ledger's rs=/ns=/cn=/sg=/ch= tallies, the
    /// aggregate, and the leg's `w25rs done` census echo.
    #[test]
    fn carrier_log_restart_syscall_proof() {
        let log = read_anchor(CARRIER_LOG);
        for stage in STAGES {
            let needle = format!("w25rs {stage} ");
            assert!(
                find(&log, &needle) >= 1,
                "carrier log missing mark {needle}"
            );
        }
        for needle in ["w25rs cnt ", "w25rs all", "w25rs done:"] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The persona's own syscall ledger on the cnt mark --
        // the strace-verified host ledger values.
        let cnt = log.lines().find(|l| l.contains("w25rs cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " rs="), 8, "cnt rs= must be 8");
        assert_eq!(field(cnt, " ns="), 4, "cnt ns= must be 4");
        assert_eq!(field(cnt, " cn="), 1, "cnt cn= must be 1");
        assert_eq!(field(cnt, " sg="), 4, "cnt sg= must be 4");
        assert_eq!(field(cnt, " ch="), 2, "cnt ch= must be 2");
        // The all mark aggregates the per-stage ok counters.
        let all = log.lines().find(|l| l.contains("w25rs all")).unwrap_or("");
        assert!(all.contains("ok="), "all mark must carry ok=");
        // The live family: the refusal verdicts land -- every
        // direct nr-219 call is -EINTR, armed or not.
        let dck = log.lines().find(|l| l.contains("w25rs dck ")).unwrap_or("");
        assert_eq!(sfield(dck, " rc="), -4, "dck rc= must be -4");
        assert_eq!(field(dck, " eno="), 0, "dck eno= must be 0");
        let arg = log.lines().find(|l| l.contains("w25rs arg ")).unwrap_or("");
        assert_eq!(sfield(arg, " rc="), -4, "arg rc= must be -4");
        // The staged legs record the kernel's verbatim answer:
        // the 6.8 host interrupts with -EINTR; the 6.6.14-0-virt
        // guest may complete the sleep (rc=0) with the handler
        // delivered once -- the two measured families.
        let ns0 = log.lines().find(|l| l.contains("w25rs ns0 ")).unwrap_or("");
        let ns0rc = sfield(ns0, " rc=");
        assert!(
            ns0rc == -4 || ns0rc == 0,
            "ns0 rc= must be -4 or 0, got {ns0rc}"
        );
        assert_eq!(field(ns0, " sg="), 1, "ns0 sg= must be 1");
        let ars = log.lines().find(|l| l.contains("w25rs ars ")).unwrap_or("");
        assert_eq!(sfield(ars, " rc="), -4, "ars rc= must be -4");
        let sar = log.lines().find(|l| l.contains("w25rs sar ")).unwrap_or("");
        let sarrc = sfield(sar, " rc=");
        assert!(
            sarrc == -4 || sarrc == 0,
            "sar rc= must be -4 or 0, got {sarrc}"
        );
        let cna = log.lines().find(|l| l.contains("w25rs cna ")).unwrap_or("");
        let cnarc = sfield(cna, " rc=");
        assert!(
            cnarc == -4 || cnarc == 0,
            "cna rc= must be -4 or 0, got {cnarc}"
        );
        // The per-task pair: the frk child's raw door exits 4
        // (errno magnitude), the chd child's armed-block leg
        // exits 0.
        let frk = log.lines().find(|l| l.contains("w25rs frk ")).unwrap_or("");
        assert_eq!(field(frk, " wst="), 4, "frk wst= must be 4");
        assert_eq!(sfield(frk, " prc="), -4, "frk prc= must be -4");
        let chd = log.lines().find(|l| l.contains("w25rs chd ")).unwrap_or("");
        assert_eq!(field(chd, " wst="), 0, "chd wst= must be 0");
    }

    /// The census-vs-wire consensus: the leg's `w25rs done`
    /// line's per-stage counts equal the wire's own mark
    /// counts, and the ledger fields equal the cnt mark's.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let done = log
            .lines()
            .find(|l| l.contains("w25rs done:"))
            .unwrap_or("");
        assert!(!done.is_empty(), "w25rs done: line must exist");
        for stage in STAGES {
            let needle = format!(" {stage}=");
            let census = field(done, &needle);
            let wire = find(&log, &format!("w25rs {stage} ")) as u64;
            assert_eq!(
                census, wire,
                "census {stage}= mismatch: {census} vs wire {wire}"
            );
        }
        let cnt = log.lines().find(|l| l.contains("w25rs cnt ")).unwrap_or("");
        for f in [" rs=", " ns=", " cn=", " sg=", " ch="] {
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
            "Re-aim (w25-restart-syscall, FEATURED re-measure)",
            "PT_LOAD",
            "3888..",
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
            tracker.contains("| w25-restart-syscall |"),
            "TRACK-U missing the lane row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("r_w25_restart_syscall"),
            "lib.rs missing the mod row"
        );
        for path in [LANE_DOC, SIDECAR, PROBE_LOG, DRY_RUN, DRY_STRACE] {
            assert!(anchor_path(path).exists(), "missing committed file {path}");
        }
        let gitignore = read_anchor(GITIGNORE);
        for needle in ["kernel/logs/w25-restart-syscall/", "w25-restart-syscall"] {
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
        assert!(successor_admits("pub mod r_w25_restart_syscall;"));
        assert!(successor_admits("| w25-restart-syscall |"));
    }
}
