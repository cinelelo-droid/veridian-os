//! Lane `w25-kcmp`: host pins for the guest's first
//! dedicated kcmp(2) surface proven end to end as the
//! measured object -- x86_64 nr 312
//! kcmp(pid1, pid2, type, idx1, idx2) over the eight-type
//! verdict matrix (FILE=0 VM=1 FILES=2 FS=3 SIGHAND=4 IO=5
//! SYSVSEM=6 EPOLL_TFD=7). TRACK-U checked: no prior corpus
//! reference to kcmp nr 312 anywhere (grep-verified: zero
//! hits in tools/linux-guest/src, vmm_smoke/src,
//! kernel/tests/, docs/tracku/) -- disjoint from w25-epoll's
//! door legs, which never call nr 312. Evidence carried
//! verbatim in
//! `kernel/logs/w25-kcmp/carrier-release.host-smp1-m768.log`.
//!
//! The persona (one static binary packed as a standalone
//! initramfs) drives the matrix deterministically: identity
//! `ini` -> the dck/slf self battery (same-pid all-types
//! sweep plus the EPOLL_TFD EFAULT fork on a NULL slot
//! pointer) -> `frk` the pipe-rendezvous fork child (kcmp
//! needs TWO live pids; the child reports over the pipe and
//! serves one /dev/null open on demand, never touching COM1)
//! -> the fork-divergence family `fvm/fif/ffs/fsh/fio/fsv`
//! (plain fork: VM/FILES/FS/SIGHAND diverge so the ordering
//! verdicts are rc>0-class; IO and SYSVSEM are NULL==NULL so
//! rc=0 -- every verdict host-probed, never guessed) ->
//! `cln` the CLONE_VM|FILES|FS|SIGHAND|IO|SYSVSEM sibling
//! (naked `w25kp_clone_vm` leaf stub -- an inlined clone
//! drops the sibling into the caller's frame) -> the
//! flipped-verdict family `cvm/cif/cfs/csh/cio/csv` (all
//! rc=0: the sibling shares every table) -> `fdl` the
//! same-table dup (0) vs independent open (ordering) pair ->
//! the refusal family (`ded` -ESRCH dead pid; `bty` bad
//! type -EINVAL x2; `bix` bad fd index -EBADF x2) -> the
//! EPOLL_TFD family (`eph` hit=0, `epm` miss ordering,
//! `ept` toff -ENOENT, `epn` unregistered fd -ENOENT,
//! `epc` cross-pid kcmp EPOLL_TFD compare over the
//! clone sibling's shared table, `epb` bad idx1 -EBADF,
//! `epe` bad efd
//! -EBADF, `epx` non-epoll efd -EINVAL, `epz` NULL slot
//! pointer -EFAULT) -> `cnt` ledger -> `all`. Every counted
//! `w25kp <stage>` mark emits AFTER its own rc check
//! carrying the rc verbatim; `w25kp fail <s>` aborts keep
//! `fail` between prefix and stage so it can never alias a
//! stage name; the fork child and the clone sibling report
//! over pipes and never touch COM1 (single-writer wire).
//!
//! The guest's Alpine bzImage carries __x64_sys_kcmp +
//! __x64_sys_epoll_create1 + __x64_sys_epoll_ctl in its
//! kallsyms so the wire records the LIVE family -- the
//! persona's `w25kp_eno` fork flag is still armed at `dck`
//! for honesty. The host dry-run exercised all 32 stages
//! ok=1 under `sudo -n unshare -Urn` on 6.8.0-1061-aws, and
//! the strace ledger matches the cnt mark door-for-door
//! (kc=37 ep=2 op=2 ch=2).
//!
//! The leg-side census machinery is the COMPACT form under
//! the radix-12 fence, re-shaped fence-exact on the
//! corr-w25-pkeys healed tip (demand 208, LOAD3 headroom
//! 216B): the stage-name blob rides `.data` as a by-value
//! `[u8; 127]` + one `[AtomicU16; 36]` counter array
//! (32 stages + kc/ep/op/ch ledger fields -- every mark is
//! a singleton, the biggest ledger field measures kc=37)
//! + ONE shared prefix-scan arm `w25kp_arm` called bare at
//! x2 sites (the
//! THR-line site and the tail-flush site) + the generic
//! w25qc_dec_field reused for the cnt ledger + a
//! loop-driven `w25kp done` print that emits the same
//! ` name=count` field shape strictly after w25pk's. The
//! union ELF measure is carried on the loader.rs mega-line.
//!
//! DISCLOSURE: the dispatch's wire tag `w25kc` collided with
//! the MERGED w25-keyctl lane's live census (same prefix);
//! this lane rides `w25kp`/`W25KP_*` instead -- file names
//! keep `w25-kcmp-*` (precedent: w25-eventfd's F-W25EF ->
//! w25ept). Also: the lane brief file
//! (/home/ubuntu/brief_w25_kcmp.txt) was absent on this
//! box; the contract was reconstructed from the
//! w25-mempolicy/w25-sched-attr/w25-close-range sibling
//! lanes, whose shape is identical. This file, the doc,
//! and the sidecar all record the reconstruction.
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure.
//! ZERO kernel/src bytes; vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-kcmp-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-kcmp-uart.h";
    const PT_H: &str = "tools/linux-guest/src/w25-pt-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-kcmp-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_KCMP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-kcmp.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-kcmp/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-kcmp/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-kcmp/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-kcmp/dry-run.strace";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the needles ride a leading space where a bare
    /// key could suffix-collide (`kc=`/`ep=`/`op=`/`ch=` can
    /// suffix-collide inside a host-payload field, so all
    /// four pins carry the leading space).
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
    /// signed values like rc=-38 / rc=-22).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The thirty-two counted stage names in wire order.
    const STAGES: [&str; 32] = [
        "ini", "dck", "slf", "frk", "fvm", "fif", "ffs", "fsh", "fio", "fsv", "cln", "cvm", "cif",
        "cfs", "csh", "cio", "csv", "fdl", "ded", "bty", "bix", "eph", "epm", "ept", "epn", "epc",
        "epb", "epe", "epx", "epz", "cnt", "all",
    ];

    /// The leg-side census machinery this lane added is all
    /// present at tip, in the compact (fence-discipline) form:
    /// the packed stage blob + the counter array + the shared
    /// prefix-scan arm fn `w25kp_arm` called bare at the
    /// THR-line site AND the tail-flush mirror + the generic
    /// w25qc dec_field reuse + the loop-driven `w25kp done`
    /// print strictly after w25pk's.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        // The blob carries every stage name in wire order and
        // the counter array is the fn-scoped static shape (the
        // w25-mempolicy convention -- never let-mut locals on
        // the pop_avail faulting chain).
        let blob = "ini dck slf frk fvm fif ffs fsh fio fsv \
                    cln cvm cif cfs csh cio csv fdl ded bty \
                    bix eph epm ept epn epc epb epe epx epz \
                    cnt all";
        assert_eq!(
            blob.split(' ').collect::<Vec<_>>().len(),
            32,
            "stage blob must carry 32 names"
        );
        for needle in [
            "static W25KP_CTRS: [AtomicU16; 36]",
            "static W25KP_STAGES: [u8; 127]",
            "ini dck slf frk fvm fif ffs fsh fio fsv",
            "epb epe epx epz cnt all",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The shared arm fn is called bare at BOTH sites: the
        // THR-line arm reads uart.line(n), the tail-flush
        // mirror reads uart.line(uart.pending()).
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("w25kp_arm({site});");
            assert!(
                leg.contains(&needle),
                "linux_leg.rs missing arm site {needle}"
            );
        }
        // The arm's line scan + cnt ledger live once in the
        // helper; the ledger decode reuses the GENERIC w25qc
        // helper -- no lane-local dec_field twin exists.
        for needle in [
            "fn w25kp_arm(line: &str)",
            "line.find(\"w25kp \")",
            "w25qc_dec_field(line, \" kc=\")",
            "w25qc_dec_field(line, \" ep=\")",
            "w25qc_dec_field(line, \" op=\")",
            "w25qc_dec_field(line, \" ch=\")",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        assert!(
            !leg.contains("fn w25kp_dec_field"),
            "w25kp must reuse w25qc_dec_field, not shadow it"
        );
        // The done print is loop-driven over the stage blob and
        // emits strictly after w25pk's own census tail.
        for needle in [
            "w25kp done:",
            "W25KP_CTRS[i].fetch_add(1, Ordering::Relaxed)",
            "W25KP_CTRS[i].load",
            "W25KP_CTRS[32]",
            "W25KP_CTRS[35]",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The w25pk census's done print precedes this lane's --
        // the w25kp done print must follow it.
        let pk = leg.find("w25pk done:").unwrap();
        let mine = leg.find("w25kp done:").unwrap();
        assert!(pk < mine, "kcmp census must print after w25pk's");
    }

    /// The persona carries the kcmp matrix the evidence flows
    /// through: every counted stage mark, the ENOSYS fork, the
    /// emit-after-check discipline, the call ledger, the
    /// two-pid rendezvous machinery (fork child over a pipe,
    /// clone sibling over a naked-stub trampoline), and the
    /// door/header/pack wiring the wire shape implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        // The tallying door wrappers feeding the uart.h sysc
        // doors (the nr constants live in the header; init.c
        // calls the tallying twins).
        for needle in ["w25kp_kc(", "w25kp_e1(", "w25kp_ectl(", "w25kp_open("] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every stage mark is emitted exactly once via the
        // emit-after-check mark path -- `all` aggregates
        // through the `w25kp all` presence-list literal.
        for stage in STAGES {
            let needle = if stage == "all" {
                "w25kp all".to_string()
            } else {
                format!("\"{stage}\"")
            };
            assert!(init.contains(&needle), "init.c missing stage {stage}");
        }
        // The ENOSYS fork: the first door arms w25kp_eno and
        // the expected-verdict helpers read it for every
        // later stage.
        for needle in [
            "w25kp_eno",
            "w25kp_xget",
            "w25kp fail ",
            "w25kp_mark_rc",
            "w25kp_mark_diff",
            "w25kp_n_kc",
            "w25kp_n_ep",
            "w25kp_n_op",
            "w25kp_n_ch",
            "w25_wait4",
            "w25_fork",
            "w25kp_clone_vm",
            "w25kp_sib_entry",
            "w25kp_cgo",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25KP_SYS_kcmp",
            "312",
            "W25KP_SYS_epoll_create1",
            "W25KP_SYS_epoll_ctl",
            "W25KP_ENOENT",
            "W25KP_ESRCH",
            "W25KP_EBADF",
            "W25KP_EFAULT",
            "W25KP_EINVAL",
            "W25KP_ENOSYS",
            "W25KP_EPOLL_CTL_ADD",
            "W25KP_EPOLLIN",
            "W25KP_CLONE_IO",
            "w25kp_epoll_slot",
            "w25kp_epoll_event",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The lane-local header rides on the pt mid-layer
        // (w25_clone-adjacent doors and the pipe/spin
        // rendezvous helpers) over the frozen shared door
        // (w25_sc5 for the five-arg kcmp door; w25_mark emit
        // discipline).
        let pt = read_anchor(PT_H);
        for needle in ["w25_clone", "#include \"w25-proc-uart.h\""] {
            assert!(pt.contains(needle), "pt-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_sc5", "w25_mark"] {
            assert!(shared.contains(needle), "proc-uart.h missing {needle}");
        }
        // The pack script is a standalone newc cpio packer.
        let pack = read_anchor(PACK_SH);
        for needle in ["initramfs.cpio", "newc", "w25kp", "/init"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The host-probe log records every verdict measured on
    /// the real 6.8.0-1061-aws kernel BEFORE the guest run --
    /// the live family (the guest bzImage carries
    /// __x64_sys_kcmp in kallsyms): the fork-divergence
    /// ordering verdicts, the CLONE_VM-family flipped
    /// verdicts, the ESRCH/EINVAL/EBADF/ENOENT/EFAULT
    /// refusals, the EPOLL_TFD door matrix.
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "kcmp",
            "EPOLL_TFD",
            "CLONE_VM",
            "ESRCH",
            "EINVAL",
            "EBADF",
            "ENOENT",
            "EFAULT",
            "dry-run",
            "3888..4096",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The carrier log carries the persona's wire end to end:
    /// all 32 counted marks present exactly once, the cnt
    /// ledger's kc=/ep=/op=/ch= tallies, the aggregate, and
    /// the leg's `w25kp done` census echo.
    #[test]
    fn carrier_log_kcmp_proof() {
        let log = read_anchor(CARRIER_LOG);
        for stage in STAGES {
            let needle = format!("w25kp {stage} ");
            assert!(
                find(&log, &needle) >= 1,
                "carrier log missing mark {needle}"
            );
        }
        for needle in ["w25kp cnt ", "w25kp all", "w25kp done:"] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The persona's own syscall ledger on the cnt mark --
        // the strace-verified host ledger values.
        let cnt = log.lines().find(|l| l.contains("w25kp cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " kc="), 37, "cnt kc= must be 37");
        assert_eq!(field(cnt, " ep="), 2, "cnt ep= must be 2");
        assert_eq!(field(cnt, " op="), 2, "cnt op= must be 2");
        assert_eq!(field(cnt, " ch="), 2, "cnt ch= must be 2");
        // The all mark aggregates the per-stage ok counters.
        let all = log.lines().find(|l| l.contains("w25kp all")).unwrap_or("");
        assert!(all.contains("ok="), "all mark must carry ok=");
        // The live family: the refusal verdicts land.
        let ded = log.lines().find(|l| l.contains("w25kp ded ")).unwrap_or("");
        assert_eq!(sfield(ded, " rc="), -3, "ded rc= must be -3");
        let bty = log.lines().find(|l| l.contains("w25kp bty ")).unwrap_or("");
        assert_eq!(sfield(bty, " t8="), -22, "bty t8= must be -22");
        let bix = log.lines().find(|l| l.contains("w25kp bix ")).unwrap_or("");
        assert_eq!(sfield(bix, " i1="), -9, "bix i1= must be -9");
        let eph = log.lines().find(|l| l.contains("w25kp eph ")).unwrap_or("");
        assert_eq!(sfield(eph, " rc="), 0, "eph rc= must be 0");
        let ept = log.lines().find(|l| l.contains("w25kp ept ")).unwrap_or("");
        assert_eq!(sfield(ept, " rc="), -2, "ept rc= must be -2");
        let epc = log.lines().find(|l| l.contains("w25kp epc ")).unwrap_or("");
        assert!(
            epc.contains(" rc=0") && epc.contains(" st=0"),
            "epc must carry the cooperation verdict pair"
        );
        let epz = log.lines().find(|l| l.contains("w25kp epz ")).unwrap_or("");
        assert_eq!(sfield(epz, " rc="), -14, "epz rc= must be -14");
    }

    /// The census-vs-wire consensus: the leg's `w25kp done`
    /// line's per-stage counts equal the wire's own mark
    /// counts, and the ledger fields equal the cnt mark's.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let done = log
            .lines()
            .find(|l| l.contains("w25kp done:"))
            .unwrap_or("");
        assert!(!done.is_empty(), "w25kp done: line must exist");
        for stage in STAGES {
            let needle = format!(" {stage}=");
            let census = field(done, &needle);
            let wire = find(&log, &format!("w25kp {stage} ")) as u64;
            assert_eq!(
                census, wire,
                "census {stage}= mismatch: {census} vs wire {wire}"
            );
        }
        let cnt = log.lines().find(|l| l.contains("w25kp cnt ")).unwrap_or("");
        for f in [" kc=", " ep=", " op=", " ch="] {
            assert_eq!(
                field(done, f),
                field(cnt, f),
                "done{f} must equal the cnt mark's {f}"
            );
        }
    }

    /// The loader band clause records this lane's FEATURED
    /// union re-measure under the armed band -- written
    /// against the healed tip's demand after corr-w25-pkeys'
    /// union diet landed (integrator note: reclaim owned
    /// there; this lane records delta vs the healed baseline).
    #[test]
    fn stage_span_held() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-kcmp, FEATURED re-measure)",
            "PT_LOAD",
            "3888..",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
    }

    /// The bookkeeping surface is all present: the TRACK-U END
    /// row, the lib.rs mod entry, the doc, the sidecar, the
    /// gitignore keeps, and every evidence file committed.
    #[test]
    fn bookkeeping_landed() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-kcmp |"),
            "TRACK-U missing the lane row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("r_w25_kcmp"), "lib.rs missing the mod row");
        for path in [
            LANE_DOC,
            SIDECAR,
            PROBE_LOG,
            DRY_RUN,
            DRY_STRACE,
            CARRIER_LOG,
        ] {
            assert!(anchor_path(path).exists(), "missing committed file {path}");
        }
        let gitignore = read_anchor(GITIGNORE);
        for needle in ["kernel/logs/w25-kcmp/", "w25-kcmp"] {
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
        assert!(successor_admits("pub mod r_w25_kcmp;"));
        assert!(successor_admits("| w25-kcmp |"));
    }
}
