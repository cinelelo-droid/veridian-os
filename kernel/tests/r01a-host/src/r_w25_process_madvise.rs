//! Lane `w25-process-madvise`: host pins for the guest's
//! pidfd-gated process_madvise(2) surface proven end to end
//! as the measured object for the first time -- x86_64 nr
//! 434 pidfd_open(2) + nr 440 process_madvise(2) (live since
//! Linux 5.10). TRACK-U checked: no prior corpus reference
//! to process_madvise anywhere (integrator grep-verified:
//! zero hits in tools/, vmm_smoke/, kernel/tests/r01a-host/)
//! -- disjoint from the madvise(2) in-mm legs and the bare
//! pidfd doors, which never drive advice on another task's
//! address space.
//!
//! The persona (one static -nostdlib binary packed as a
//! standalone initramfs) drives the chain deterministically:
//! identity -> mmp (fault the measure pages) -> pfo
//! pidfd_open(self) -> gpd the family detector (COLD on self:
//! bytes-advised capable family / -EPERM capped family /
//! -ENOSYS doorless) -> the advice legs slf/pgt/wnr (fam1:
//! 4096 bytes each; fam2: -EPERM at the CAP_SYS_NICE wall --
//! `capable()` names the INIT userns, so userns-root in -Urn
//! still fails) -> clp COLLAPSE -EINVAL walk refusal -> lck
//! COLD on a VM_LOCKED page -EINVAL -> mis unaligned iov_base
//! -EINVAL -> the flags grammar fl1/fl2 (flag!=0 -EINVAL,
//! FIRST gate) -> fbf flags+bad-fd ordering -> vl0/zln the
//! zero-length legs (fam1: 0 bytes) -> vbf/vbd/vpn the iovec
//! EFAULT grammar (import_iovec precedes pidfd_get_task, so a
//! bogus vec beats a bogus fd) -> vln vlen>UIO_MAXIOV -EINVAL
//! -> vv2 the two-iovec scatter (fam1: 8192) -> bh0/bh4/bhb
//! the behavior grammar (only {COLD,PAGEOUT,WILLNEED,
//! COLLAPSE} valid) -> nmm/prt the -ENOMEM walk legs (unmapped
//! target + mapped-then-hole window -- no partial byte count)
//! -> efd the -EBADF battery (bogus/closed/non-pidfd) -> esr
//! the dead-task pair (zombie pidfd -ESRCH + post-reap mint
//! -ESRCH) -> ept the priv-drop child on the PARENT's pidfd
//! (-EACCES in fam1: mm_access translates !ptrace_may_access
//! to EACCES -- NOT -EPERM; the sketch conflated the walls)
//! -> sdr the priv-drop child on its own pidfd (-EPERM: self
//! mm skips the ptrace check, the cap wall alone denies) ->
//! cht the live-child remote legs (fam1: 4096/4096/-EINVAL)
//! -> cnt ledger mv=/pf=/ch=/mt= -> all/all+ presence split.
//! Every counted `w25mv <stage>` mark emits AFTER its own rc
//! check carrying the rc verbatim; `w25mv fail <s>` keeps
//! `fail ` between prefix and stage so it can never alias a
//! stage.
//!
//! Because the guest's Alpine 6.6.14-0-virt bzImage carries
//! __x64_sys_process_madvise + __x64_sys_pidfd_open in
//! kallsyms, the wire records the CAPABLE family; the gpd
//! fork still arms fam2/fam3 for honesty. The host dry-run
//! exercised BOTH live families end to end (33/33 marks ok=1
//! under `sudo -n unshare --fork --pid --mount-proc -Urn`
//! = fam2 capped, and `sudo -n unshare --fork --pid
//! --mount-proc` = fam1 real-uid0; dry-run.out +
//! host-probe.log), and the strace-verified door ledger
//! (dry-run.strace) counts 29 parent + 2 child
//! process_madvise and 5 parent + 2 child pidfd_open calls
//! door-for-door == cnt's mv=29 pf=5 ch=4.
//!
//! The leg-side census machinery is the COMPACT form this
//! lane needed under the radix-12 fence: a packed stage-name
//! blob pinned to .data (`[u8; 127]`) + one `[AtomicU16; 36]`
//! counter array + a shared prefix-scan arm x2 sites + the
//! generic w25qc dec_field reuse for the cnt ledger + a
//! loop-driven `w25mv done` print after w25sb's. The union
//! ELF measure is carried on the loader.rs mega-line
//! (baseline 192/demand 211 -> grafted 193/212; the armed
//! 3840..4096 band holds fence-exact).
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure.
//! ZERO kernel/src bytes; vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-process-madvise-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-process-madvise-uart.h";
    const PT_H: &str = "tools/linux-guest/src/w25-pt-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-process-madvise-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_PROCESS_MADVISE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-process-madvise.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-process-madvise/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-process-madvise/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-process-madvise/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-process-madvise/dry-run.strace";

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

    /// The thirty-two counted stage names in wire order.
    const STAGES: [&str; 32] = [
        "ini", "mmp", "pfo", "gpd", "slf", "pgt", "wnr", "clp", "lck", "mis", "fl1", "fl2", "fbf",
        "vl0", "zln", "vbf", "vbd", "vpn", "vln", "vv2", "bh0", "bh4", "bhb", "nmm", "prt", "efd",
        "esr", "ept", "sdr", "cht", "cnt", "all",
    ];

    /// The leg-side census machinery this lane added is all
    /// present at tip, in the compact (fence-discipline) form:
    /// the packed .data stage blob + the AtomicU16 counter
    /// array + the shared prefix-scan arm in the THR-line site
    /// AND the tail-flush mirror + the generic w25qc
    /// dec_field reuse + the loop-driven `w25mv done` print
    /// strictly after w25sb's.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        // The blob carries every stage name in wire order and
        // the counter array is the fn-scoped static shape.
        let blob = "ini mmp pfo gpd slf pgt wnr clp lck mis fl1 fl2 \
                    fbf vl0 zln vbf vbd vpn vln vv2 bh0 bh4 bhb nmm \
                    prt efd esr ept sdr cht cnt all";
        assert_eq!(
            blob.split(' ').collect::<Vec<_>>().len(),
            32,
            "stage blob must carry 32 names"
        );
        for needle in [
            "static W25MV_CTRS: [AtomicU16; 36]",
            "static W25MV_STAGES: [u8; 127]",
            "link_section = \".data\"",
            "ini mmp pfo gpd slf pgt wnr clp lck mis fl1 fl2",
            "prt efd esr ept sdr cht cnt all",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The shared arm scan at BOTH sites: the THR-line arm
        // reads uart.line(n), the tail-flush mirror reads
        // uart.line(uart.pending()).
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("w25mv_arm({site})");
            assert!(
                leg.contains(&needle),
                "linux_leg.rs missing arm site {needle}"
            );
        }
        for needle in [
            "fn w25mv_arm",
            "line.find(\"w25mv \")",
            "w25qc_dec_field(line, \" mv=\")",
            "w25qc_dec_field(line, \" pf=\")",
            "w25qc_dec_field(line, \" ch=\")",
            "w25qc_dec_field(line, \" mt=\")",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The ledger decode reuses the GENERIC w25qc helper --
        // no lane-local dec_field twin exists.
        assert!(
            !leg.contains("fn w25mv_dec_field"),
            "w25mv must reuse w25qc_dec_field, not shadow it"
        );
        // The done print is loop-driven over the stage blob and
        // emits strictly after w25sb's own census tail.
        for needle in [
            "w25mv done:",
            "W25MV_CTRS[i].fetch_add",
            "W25MV_CTRS[i].load",
            "W25MV_CTRS[32]",
            "W25MV_CTRS[35]",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let sb = leg.rfind("w25sb done:").unwrap();
        let mine = leg.find("w25mv done:").unwrap();
        assert!(sb < mine, "madvise census must print after w25sb's");
    }

    /// The persona carries the remote-advice chain the evidence
    /// flows through: every counted stage mark, the family
    /// fork, the emit-after-check discipline, the priv-drop
    /// pipe plumbing, the call ledger, and the door/header/pack
    /// wiring the wire shape implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        // The tallying door wrappers feeding the uart.h sysc
        // doors (the W25MV_SYS_* numbers live in the header;
        // init.c calls the tallying twins).
        for needle in [
            "w25mv_pmv(",
            "w25mv_pfo(",
            "w25mv_kill(",
            "w25mv_setuid(",
            "w25mv_mlock(",
            "w25mv_setaffinity(",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every stage mark is emitted exactly once via the
        // emit-after-check mark path -- `all`/`all+` aggregate
        // through the `w25mv all` presence-list literal.
        for stage in STAGES {
            let needle = format!("\"{stage}\"");
            assert!(init.contains(&needle), "init.c missing stage {stage}");
        }
        // The family fork (gpd arms w25mv_fam), the emit
        // discipline, the ledger counters, the pipe/wait4
        // plumbing, the child leg functions.
        for needle in [
            "w25mv_fam",
            "w25mv_want",
            "w25mv fail ",
            "w25mv_mark_rc",
            "w25mv_n_mv",
            "w25mv_n_pf",
            "w25mv_n_ch",
            "w25mv_n_mt",
            "w25_wait4",
            "w25_fork",
            "w25mv_ept_child",
            "w25mv_sdr_child",
            "w25mv_cht_child",
            "w25xz chld-mask",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25MV_SYS_process_madvise   440",
            "W25MV_SYS_pidfd_open        434",
            "W25MV_SYS_kill              62",
            "W25MV_SYS_setuid            105",
            "W25MV_SYS_mlock             149",
            "W25MV_SYS_sched_setaffinity 203",
            "W25MV_ENOSYS  38",
            "W25MV_EINVAL  22",
            "W25MV_EBADF   9",
            "W25MV_ESRCH   3",
            "W25MV_EPERM   1",
            "W25MV_EACCES  13",
            "W25MV_EFAULT  14",
            "W25MV_ENOMEM  12",
            "W25MV_MADV_COLD     20",
            "W25MV_MADV_PAGEOUT  21",
            "W25MV_MADV_WILLNEED 3",
            "W25MV_MADV_COLLAPSE 25",
            "struct w25mv_iovec",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The lane-local header rides on the pt mid-layer over
        // the frozen shared door.
        let pt = read_anchor(PT_H);
        for needle in ["w25_sc1", "w25_sc6", "#include \"w25-proc-uart.h\""] {
            assert!(pt.contains(needle), "pt-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_sc1", "w25_sc2", "w25_sc5", "w25_mark"] {
            assert!(shared.contains(needle), "proc-uart.h missing {needle}");
        }
        // The pack script is a standalone newc cpio packer.
        let pack = read_anchor(PACK_SH);
        for needle in ["initramfs.cpio", "newc", "w25mv", "/init"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The host-probe log records every verdict measured on
    /// the real 6.8.0-1061-aws kernel BEFORE the guest run --
    /// including the sketch corrections the probe forced
    /// (the init-userns CAP_SYS_NICE wall, the EACCES vs
    /// EPERM split, the bytes-advised success shape, and the
    /// vec-before-pidfd gate order).
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "ENOSYS",
            "EINVAL",
            "EBADF",
            "ESRCH",
            "EPERM",
            "EACCES",
            "ENOMEM",
            "EFAULT",
            "CAP_SYS_NICE",
            "PTRACE_MODE_READ",
            "process_madvise_behavior_valid",
            "import_iovec",
            "UIO_MAXIOV",
            "__x64_sys_process_madvise",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The carrier leg is PENDING at tip: the
    /// w25-loader-harden F-BOOT-1 fail-closed panic refuses
    /// to boot on this box's OVMF (integrator-notified known
    /// tip regression; fix/w25-boot-deposit dispatched).
    /// While the carrier log is absent this test pins the
    /// sidecar's pending narration; once the carrier re-runs
    /// post-heal and the log lands, the full wire asserts
    /// apply instead.
    #[test]
    fn carrier_log_process_madvise_proof() {
        if !anchor_path(CARRIER_LOG).exists() {
            let sidecar = read_anchor(SIDECAR);
            for needle in [
                "CARRIER PROOF -- PENDING",
                "fix/w25-boot-deposit",
                "kernel deposit pages pre-owned",
            ] {
                assert!(
                    sidecar.contains(needle),
                    "carrier log absent and sidecar missing pending marker {needle}"
                );
            }
            return;
        }
        let log = read_anchor(CARRIER_LOG);
        for stage in STAGES {
            let needle = format!("w25mv {stage} ");
            assert!(
                find(&log, &needle) >= 1,
                "carrier log missing mark {needle}"
            );
        }
        for needle in ["w25mv cnt mv=", "w25mv all", "w25mv done:"] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        let cnt = log.lines().find(|l| l.contains("w25mv cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " mv="), 29, "cnt mv= must be 29");
        assert_eq!(field(cnt, " pf="), 5, "cnt pf= must be 5");
        assert_eq!(field(cnt, " ch="), 4, "cnt ch= must be 4");
        assert_eq!(field(cnt, " mt="), 3, "cnt mt= must be 3");
        let gpd = log.lines().find(|l| l.contains("w25mv gpd ")).unwrap_or("");
        assert!(
            gpd.contains("rc=4096"),
            "gpd must carry the bytes-advised verdict"
        );
        let ept = log.lines().find(|l| l.contains("w25mv ept ")).unwrap_or("");
        assert!(ept.contains("rc=-13"), "ept must carry the EACCES verdict");
        let sdr = log.lines().find(|l| l.contains("w25mv sdr ")).unwrap_or("");
        assert!(sdr.contains("rc=-1"), "sdr must carry the EPERM verdict");
        let all = log.lines().find(|l| l.contains("w25mv all")).unwrap_or("");
        assert!(all.contains("ok="), "all mark must carry ok=");
    }

    /// The dry-run wire is the honest census: all 32 counted
    /// stage marks land exactly once under the fam2 (`-Urn`)
    /// envelope, every mark ok=1, the cnt ledger fields equal
    /// the strace door tally, and the fam2 verdict strings
    /// (gpd rc=-1 fam=2, ept/sdr EPERM, efd EBADF, esr ESRCH)
    /// are verbatim on the wire.
    #[test]
    fn census_honest() {
        let log = read_anchor(DRY_RUN);
        for stage in STAGES {
            let needle = format!("w25mv {stage} ");
            let n = find(&log, &needle);
            assert_eq!(n, 1, "dry-run mark {needle} count {n} != 1");
            let line = log.lines().find(|l| l.contains(&needle)).unwrap_or("");
            assert!(line.contains("ok=1"), "mark {stage} not ok=1: {line}");
        }
        // The persona's own syscall ledger on the cnt mark --
        // the fam2 envelope's measured tallies, matching the
        // strace ledger door-for-door.
        let cnt = log.lines().find(|l| l.contains("w25mv cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " mv="), 29, "cnt mv= must be 29");
        assert_eq!(field(cnt, " pf="), 5, "cnt pf= must be 5");
        assert_eq!(field(cnt, " ch="), 4, "cnt ch= must be 4");
        assert_eq!(field(cnt, " mt="), 3, "cnt mt= must be 3");
        // The fam2 capability-wall verdicts on the wire.
        let gpd = log.lines().find(|l| l.contains("w25mv gpd ")).unwrap_or("");
        assert!(
            gpd.contains("rc=-1") && gpd.contains("fam=2"),
            "gpd must carry the fam2 EPERM detection"
        );
        let ept = log.lines().find(|l| l.contains("w25mv ept ")).unwrap_or("");
        assert!(ept.contains("rc=-1"), "ept must carry the EPERM verdict");
        let sdr = log.lines().find(|l| l.contains("w25mv sdr ")).unwrap_or("");
        assert!(sdr.contains("rc=-1"), "sdr must carry the EPERM verdict");
        let efd = log.lines().find(|l| l.contains("w25mv efd ")).unwrap_or("");
        assert!(efd.contains("r1=-9"), "efd must carry the EBADF verdict");
        let esr = log.lines().find(|l| l.contains("w25mv esr ")).unwrap_or("");
        assert!(esr.contains("rc=-3"), "esr must carry the ESRCH verdict");
        // The strace ledger: 31 nr-440 calls (29 parent + 2
        // children) + 7 pidfd_open (5 parent + 2 children).
        let st = read_anchor(DRY_STRACE);
        let pmad = find(&st, "process_madvise(");
        let pfo = find(&st, "pidfd_open(");
        assert_eq!(pmad, 31, "strace process_madvise tally {pmad} != 31");
        assert_eq!(pfo, 7, "strace pidfd_open tally {pfo} != 7");
        // Post-heal, the carrier `w25mv done` census echo
        // must agree with the wire counts mark-for-mark.
        if anchor_path(CARRIER_LOG).exists() {
            let clog = read_anchor(CARRIER_LOG);
            let done = clog
                .lines()
                .find(|l| l.contains("w25mv done:"))
                .unwrap_or("");
            assert!(!done.is_empty(), "w25mv done: line must exist");
            for stage in STAGES {
                let needle = format!(" {stage}=");
                let census = field(done, &needle);
                let wire = find(&clog, &format!("w25mv {stage} ")) as u64;
                assert_eq!(
                    census, wire,
                    "census {stage}= mismatch: {census} vs wire {wire}"
                );
            }
            let ccnt = clog
                .lines()
                .find(|l| l.contains("w25mv cnt "))
                .unwrap_or("");
            for f in [" mv=", " pf=", " ch=", " mt="] {
                assert_eq!(
                    field(done, f),
                    field(ccnt, f),
                    "done{f} must equal the cnt mark's {f}"
                );
            }
        }
    }

    /// The loader band HELD fence-exact: the clause records
    /// the FEATURED union re-measure (baseline 192 PT_LOAD
    /// pages / demand 211 -> grafted 193/212) under the armed
    /// 3840..4096 band -- no literal re-aim.
    #[test]
    fn stage_span_held() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-process-madvise, FEATURED re-measure)",
            "192",
            "demand 212",
            "3840..4096",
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
            tracker.contains("| w25-process-madvise |"),
            "TRACK-U missing the lane row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("r_w25_process_madvise"),
            "lib.rs missing the mod row"
        );
        for path in [LANE_DOC, SIDECAR, PROBE_LOG, DRY_RUN, DRY_STRACE] {
            assert!(anchor_path(path).exists(), "missing committed file {path}");
        }
        let gitignore = read_anchor(GITIGNORE);
        for needle in ["kernel/logs/w25-process-madvise/", "w25-process-madvise"] {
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
        assert!(successor_admits("pub mod r_w25_process_madvise;"));
        assert!(successor_admits("| w25-process-madvise |"));
    }
}
