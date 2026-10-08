//! Lane `rev-w25-process-madvise`: the hostile independent
//! review of the w25-process-madvise merge 71d7a79f4
//! ("merge w25-process-madvise (PR #687)", Merge:
//! 0739b3ed7 a963a6e23; lane tip a963a6e23 "carrier wire
//! landed post-heal (fam1, 32/32 marks ok=1)"). Review doc
//! docs/tracku/reviews/w25-process-madvise.md; sidecar
//! kernel/logs/solo-integration/rev-w25-process-madvise.
//! cmd.txt; evidence kernel/logs/rev-w25-process-madvise/.
//!
//! Re-derivations (all verified independently, none
//! trusted): merge tree == lane tip byte-identical (0 diff
//! lines), file sets identical (16 files); committed carrier
//! log sha256 0aa15d00a635db1172250365ed67a640f2c0412d83cf1
//! 73fa52a8d12246bd -- 114,700 lines -- all 32 `w25mv`
//! stage marks singleton ok=1 at their recorded offsets
//! (:34573 ini .. :63908 cht, `cnt` :65142, `all` :67323,
//! `all+` :69437, `w25mv done:` :114688 strictly after
//! `w25sb done:` :114686 and `w25ft done:` :114687,
//! teardown `exiting; teardown via SYS_PROCESS_EXIT`
//! :114700; zero `w25mv fail`). Field decodes verbatim:
//! gpd rc=4096 fam=1, efd r1=r2=r3=-9, esr pfd=6 rc=-3
//! rc2=-3, ept su=0 pfd=6 rc=-13 (the -EACCES ptrace wall),
//! sdr su=0 pfd=6 rc=-1 (the -EPERM cap wall behind the
//! self-mm short-circuit), cht pfd=8 r1=4096 r2=4096
//! r3=-22, cnt mv=29 pf=5 ch=4 mt=3. Door tallies
//! re-derived from the persona's own call sites: mv=29 =
//! 22 single-call legs + efd x3 + esr x1 + cht x3 (the
//! strace records 31 nr-440 = 29 parent + ept + sdr
//! children; 7 pidfd_open = 5 parent + 2 children).
//! Census graft verified at the merged tip: packed
//! `W25MV_STAGES` [u8;127] blob pinned .data, fn-scoped
//! `W25MV_CTRS: [AtomicU16; 36]` (32 stages + mv/pf/ch/mt),
//! ONE `w25mv_arm` prefix-scan bare-called at both uart
//! sites strictly after w25sb_arm, `w25qc_dec_field` ledger
//! reuse, loop-driven `w25mv done:` print strictly after
//! w25ft's block. Emit-after-check read line-by-line in
//! init.c; `w25mv fail <s>` parks forever and can never
//! alias a stage mark; `w25xz` hush preamble uncounted.
//! Pack determinism re-run twice: init sha256 8a7f9f77..,
//! cpio f6016076.. -- byte-exact with the sidecar record.
//! Host re-probe on 6.8.0-1061-aws with THIS review's own
//! raw-asm probe (glibc syscall() flattens -errno to -1 --
//! an early draft of this probe hid every refusal behind
//! -1; fixed and re-run): under
//! `sudo -n unshare --fork --pid --mount-proc` (real uid0)
//! every claimed fam1 verdict reproduces byte-exact --
//! 4096/8192 bytes-advised, grammar battery -EINVAL, vec
//! -EFAULT beating fd -EBADF beating behavior -EINVAL,
//! -ENOMEM unmapped/hole, EBADF x3, ESRCH zombie +
//! post-reap mint, ept su=0 rc=-EACCES, sdr su=0 rc=-EPERM,
//! cht 4096/4096/-EINVAL; under `-Urn` every valid leg
//! answers -EPERM (the init-userns CAP_SYS_NICE wall) while
//! grammar legs keep their -EINVAL/-EFAULT verdicts. The
//! fam3 -ENOSYS fork is unstageable on this host (nr 440
//! live since 5.10) -- an honesty fork only. bzImage
//! kallsyms (gzip @16057, 33,856,000B) carries
//! __x64_sys_process_madvise + __x64_sys_pidfd_open.
//! FEATURED carrier confirmed (`w22 virtio-console
//! present` :4502). Firstness holds: zero process_madvise
//! call-sites / w25mv tokens anywhere at merge base
//! 0739b3ed7. Foreign stage censuses (w25sb/w25ft and every
//! persona-family done line) print all-zero -- ambient
//! nonzeros live only on device-telemetry lines (w13 pci
//! cf8_wr=910, w22con rxb=60, w25rtc drd=19, w25mf
//! u64::MAX sentinels), disclosed verbatim in
//! evidence-slices.log. Post-heal provenance honest: the
//! denied-pending period, the deferral, and the post-heal
//! rebase onto 0739b3ed7 are all in the lane's own commit
//! chain; the carrier cmd.txt records
//! terminal_marker=observed, marker_misses=0,
//! iter1_log_sha256 byte-exact.
//! FOUR-way FEATURED union ELF re-measure (verbatim
//! RUSTFLAGS recipe, isolated target dirs): baseline
//! e9059b8fe sha256 7e520db4.. 192 PT_LOAD (162+18+12)
//! demand 211 -- the clause's recorded baseline sha
//! byte-exact; merge first parent 0739b3ed7 sha256
//! b2c17f4f.. 193/212 (rev-w25-faccessat2's merged-tip
//! record); lane tip == merged tip sha256 454e15a1.. 193
//! (163+18+12) demand 212 -- the sidecar's recorded
//! post-rebase sha byte-exact; review base 44a513b88 sha256
//! 1b24dde5.. 193/212. Armed band 3840..4096 stages demand
//! 212 fence-exact, +44 headroom -- HELD on every tree.
//!
//! Findings: F-W25MV-REV-1..2 -- 0C/0M/1m/1nn.
//!   F-1 (m) doc :157 + sidecar :59-60 + host-probe.log's
//!     last line all claim "all 36 counters =1" on the
//!     `w25mv done:` census -- contradicted by the wire the
//!     same files reproduce: the done line's 32 stage
//!     counters are =1 but its four ledger cells are
//!     mv=29 pf=5 ch=4 mt=3. The persona's own pin asserts
//!     the correct split; the prose mislabels it on three
//!     surfaces.
//!   F-2 (nn) the loader clause ("baseline pre-graft 192
//!     PT_LOAD ... +1 page .text delta") and the TRACK-U
//!     row's "PT_LOAD DELTA +1 page (.text)" cite the
//!     lane-frame delta vs e9059b8fe without naming the
//!     frame -- on the merged tree the graft's marginal
//!     cost is ZERO pages (merge base already 193/212 sha
//!     b2c17f4f; the sidecar honestly discloses "my
//!     arm/print stayed in-page this round"). Every cited
//!     number verifies byte-exact; the un-anchored baseline
//!     inside a union clause is the nit.
//!
//! One expected-red `defect_*` pin per F-1..2 asserts the
//! FIXED state; the rest of the file re-pins the verified
//! evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_process_madvise.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-process-madvise-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-process-madvise-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-process-madvise-initramfs.sh";
    const IMPL_RS: &str = "kernel/tests/r01a-host/src/r_w25_process_madvise.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_PROCESS_MADVISE.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-process-madvise.cmd.txt";
    const CARRIER_LOG: &str = "kernel/logs/w25-process-madvise/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str =
        "kernel/logs/w25-process-madvise/carrier-release.host-smp1-m768.cmd.txt";
    const PROBE_LOG: &str = "kernel/logs/w25-process-madvise/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-process-madvise/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-process-madvise/dry-run.strace";
    const GITIGNORE: &str = ".gitignore";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-process-madvise.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-process-madvise.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-w25-process-madvise";
    const ELF_REMEASURE: &str = "kernel/logs/rev-w25-process-madvise/elf-remeasure.txt";
    const REPROBE_C: &str = "kernel/logs/rev-w25-process-madvise/host-reprobe.c";
    const REPROBE_URN: &str = "kernel/logs/rev-w25-process-madvise/host-reprobe-urn.log";
    const REPROBE_UID0: &str = "kernel/logs/rev-w25-process-madvise/host-reprobe-uid0.log";
    const SRC_AUDIT: &str = "kernel/logs/rev-w25-process-madvise/source-audit.log";
    const KERN_SEM: &str = "kernel/logs/rev-w25-process-madvise/kernel-semantics.txt";
    const SLICES: &str = "kernel/logs/rev-w25-process-madvise/evidence-slices.log";

    /// The 32 counted stage names in W25MV_STAGES / wire
    /// order (`all+` rides the wire uncounted -- the '+'
    /// suffix escapes the arm's stage-name match).
    const STAGES: [&str; 32] = [
        "ini", "mmp", "pfo", "gpd", "slf", "pgt", "wnr", "clp", "lck", "mis", "fl1", "fl2", "fbf",
        "vl0", "zln", "vbf", "vbd", "vpn", "vln", "vv2", "bh0", "bh4", "bhb", "nmm", "prt", "efd",
        "esr", "ept", "sdr", "cht", "cnt", "all",
    ];

    /// Occurrences of `needle` in `hay`.
    fn find(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Parse `key=value` where the needle rides a leading
    /// space.
    fn field(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse `key=value` from a clause window (the pkeys rev
    /// convention).
    fn parse_field(win: &str, key: &str) -> u64 {
        let at = win.find(key).unwrap_or(0) + key.len();
        win[at..]
            .trim_start()
            .split(|c: char| c == ',' || c == ' ' || c == '}')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The merge identity and the frozen window: two-parent
    /// merge 71d7a79f4 = 0739b3ed7 + a963a6e23 (merge tree ==
    /// lane tip byte-identical; evidence-slices.log), and the
    /// lane's surfaces all committed. The armed radix-12 span
    /// is re-parsed live.
    #[test]
    fn merge_identity_and_window() {
        let slices = read_anchor(SLICES);
        for needle in [
            "71d7a79f4",
            "0739b3ed7 a963a6e23",
            "merge-tree vs lane-tip diff lines: 0",
        ] {
            assert!(slices.contains(needle), "evidence-slices missing {needle}");
        }
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "domain_stack_pages",
            "\"vmm_smoke.elf\"",
            "Re-aim (w25-process-madvise",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        for p in [
            INIT_C,
            UART_H,
            PACK_SH,
            IMPL_RS,
            LANE_DOC,
            IMPL_SIDECAR,
            CARRIER_LOG,
            CARRIER_CMD,
            PROBE_LOG,
            DRY_RUN,
            DRY_STRACE,
        ] {
            assert!(anchor_path(p).exists(), "committed lane file missing: {p}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-process-madvise |"),
            "impl TRACK-U row"
        );
        // The armed span: base 3840 limit 4096 = 256 slots.
        let elf_pos = loader.find("elf_name: \"vmm_smoke.elf\"").unwrap();
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail.find("stage_span: SlotSpan {").unwrap();
        let span = &spec_tail[span_pos..span_pos + 400];
        let base = parse_field(span, "base: ");
        let limit = parse_field(span, "limit: ");
        assert_eq!((base, limit), (3840, 4096), "armed span is 3840..4096");
    }

    /// The four-way FEATURED union ELF measure recorded in
    /// elf-remeasure.txt: baseline e9059b8fe 192/211 sha
    /// 7e520db4.. (the clause's recorded baseline byte-exact),
    /// merge base 0739b3ed7 193/212 sha b2c17f4f.., lane tip
    /// == merged tip 193/212 sha 454e15a1.. (the recorded
    /// post-rebase sha byte-exact), review base 44a513b88
    /// 193/212 sha 1b24dde5.. -- DELTA 0 on the merged tree;
    /// the armed span stages the true demand fence-exact.
    #[test]
    fn union_elf_remeasure_measured() {
        let remeasure = read_anchor(ELF_REMEASURE);
        for needle in [
            "7e520db465205976deab322bcb9ee0d951d00915d190ea944ad8227daab2e83e",
            "b2c17f4f4f5b1325979424a5a42c8b1a95ecffbdd566c9f55dce40ebc94cbf04",
            "454e15a1450d2b95338250c6cf26adf92c0e78080a2e71a04e38d126697c15d1",
            "1b24dde5b3191d28623f429100083796e1406b52f26783e12d09ea20c66467db",
            "= 192 PT_LOAD",
            "= 193 PT_LOAD",
            "demand = 192+18+1 = 211",
            "demand = 193+18+1 = 212",
            "merge first parent",
            "lane tip == merged tip",
            "MARGINAL DELTA ON THE MERGED TREE: ZERO",
        ] {
            assert!(remeasure.contains(needle), "elf-remeasure missing {needle}");
        }
        // Measured on the merged tree: 193 PT_LOAD + 18 + 1 =
        // 212; the armed band holds it fence-exact.
        const MEASURED_DEMAND: u64 = 212;
        assert_eq!(
            3_840 + MEASURED_DEMAND,
            4_052,
            "merged-tip demand {MEASURED_DEMAND} inside the 3840..4096 span \
             (+44 headroom)"
        );
        assert!(3_840 + MEASURED_DEMAND <= 4_096, "demand fence-exact");
    }

    /// The committed carrier wire re-counted: every `w25mv`
    /// stage mark appears exactly once with ok=1, `all+`
    /// singleton (uncounted by the census), the cnt ledger
    /// reads mv=29 pf=5 ch=4 mt=3, the done-line recounts
    /// 32 stage counters =1 then the ledger, `w25mv done:`
    /// lands strictly after `w25sb done:` and `w25ft done:`
    /// inside the wire tail, zero `w25mv fail`, and the
    /// verbatim field decodes hold (gpd fam=1 bytes-advised,
    /// ept -EACCES, sdr -EPERM, cht 4096/4096/-EINVAL, efd
    /// -EBADF x3, esr -ESRCH x2, nmm/prt -ENOMEM, the vec
    /// grammar -EFAULT family, vl0/zln 0, vv2 8192).
    /// The log is the recorded 114,700 lines.
    #[test]
    fn carrier_wire_verified() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 114_700, "carrier log line count");
        for stage in STAGES {
            let needle = format!("w25mv {stage} ");
            assert_eq!(
                find(&log, &needle),
                1,
                "carrier log mark {needle} not a singleton"
            );
            let line = log.lines().find(|l| l.contains(&needle)).unwrap_or("");
            assert!(line.contains(" ok=1"), "mark {stage} not ok=1: {line}");
        }
        for needle in ["w25mv all+ ", "w25mv done:"] {
            assert_eq!(
                find(&log, needle),
                1,
                "carrier log {needle} not a singleton"
            );
        }
        assert_eq!(find(&log, "w25mv fail"), 0, "no fail marks");
        // The cnt ledger door-for-door.
        let cnt = log.lines().find(|l| l.contains("w25mv cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " mv="), 29, "cnt mv=");
        assert_eq!(field(cnt, " pf="), 5, "cnt pf=");
        assert_eq!(field(cnt, " ch="), 4, "cnt ch=");
        assert_eq!(field(cnt, " mt="), 3, "cnt mt=");
        // The verbatim fam1 field decodes.
        let gpd = log.lines().find(|l| l.contains("w25mv gpd ")).unwrap_or("");
        assert!(
            gpd.contains("rc=4096") && gpd.contains("fam=1"),
            "gpd must carry the fam1 bytes-advised verdict"
        );
        let ept = log.lines().find(|l| l.contains("w25mv ept ")).unwrap_or("");
        assert!(
            ept.contains("su=0") && ept.contains("rc=-13"),
            "ept must carry the -EACCES priv-drop verdict"
        );
        let sdr = log.lines().find(|l| l.contains("w25mv sdr ")).unwrap_or("");
        assert!(
            sdr.contains("su=0") && sdr.contains("rc=-1"),
            "sdr must carry the -EPERM self-mm verdict"
        );
        let cht = log.lines().find(|l| l.contains("w25mv cht ")).unwrap_or("");
        assert!(
            cht.contains("r1=4096") && cht.contains("r2=4096") && cht.contains("r3=-22"),
            "cht must carry remote fam1 + the advice-class EINVAL"
        );
        let efd = log.lines().find(|l| l.contains("w25mv efd ")).unwrap_or("");
        assert!(
            efd.contains("r1=-9") && efd.contains("r2=-9") && efd.contains("r3=-9"),
            "efd must carry the EBADF battery"
        );
        let esr = log.lines().find(|l| l.contains("w25mv esr ")).unwrap_or("");
        assert!(
            esr.contains("rc=-3") && esr.contains("rc2=-3"),
            "esr must carry ESRCH on zombie + post-reap"
        );
        let vv2 = log.lines().find(|l| l.contains("w25mv vv2 ")).unwrap_or("");
        assert!(vv2.contains("rc=8192"), "vv2 must carry 8192 bytes advised");
        for (stage, rc) in [
            ("clp", -22),
            ("lck", -22),
            ("mis", -22),
            ("fl1", -22),
            ("fl2", -22),
            ("fbf", -22),
            ("vbf", -14),
            ("vbd", -14),
            ("vpn", -14),
            ("vln", -22),
            ("bh0", -22),
            ("bh4", -22),
            ("bhb", -22),
            ("nmm", -12),
            ("prt", -12),
        ] {
            let line = log
                .lines()
                .find(|l| l.contains(&format!("w25mv {stage} ")))
                .unwrap_or("");
            assert_eq!(field(line, " rc="), rc, "{stage} must carry rc={rc}");
        }
        for stage in ["vl0", "zln"] {
            let line = log
                .lines()
                .find(|l| l.contains(&format!("w25mv {stage} ")))
                .unwrap_or("");
            assert!(line.contains("rc=0"), "{stage} must carry rc=0");
        }
        // The census done-line recounts the wire mark-for-
        // mark: 32 stage counters =1, then the ledger cells.
        let done = log
            .lines()
            .find(|l| l.contains("w25mv done:"))
            .unwrap_or("");
        for stage in STAGES {
            let needle = format!(" {stage}=1");
            assert!(done.contains(&needle), "done line missing {needle}");
        }
        for (f, v) in [(" mv=", 29), (" pf=", 5), (" ch=", 4), (" mt=", 3)] {
            assert_eq!(field(done, f), v, "done{f}");
        }
        // done strictly after w25sb's and w25ft's, at the
        // wire tail; foreign stage censuses all-zero.
        let lines: Vec<&str> = log.lines().collect();
        let n = lines.len();
        let sb = lines.iter().position(|l| l.contains("w25sb done:"));
        let ft = lines.iter().position(|l| l.contains("w25ft done:"));
        let mine = lines.iter().position(|l| l.contains("w25mv done:"));
        match (sb, ft, mine) {
            (Some(s), Some(f), Some(m)) => {
                assert!(s < m && f < m, "w25mv done: must follow w25sb/w25ft");
                assert!(m > n - 16, "w25mv done: at the wire tail");
            }
            _ => panic!("done lines missing"),
        }
        let sb_done = lines[sb.unwrap()];
        let ft_done = lines[ft.unwrap()];
        assert!(
            !sb_done.contains("=1") && !ft_done.contains("=1"),
            "foreign stage censuses must be all-zero on this run"
        );
        // Teardown lands.
        assert!(
            lines[n - 1].contains("teardown via SYS_PROCESS_EXIT"),
            "terminal teardown line"
        );
        // The hush preamble is present and uncounted.
        assert!(find(&log, "w25xz ") >= 1, "w25xz hush marks on the wire");
    }

    /// The dry-run wire + strace ledger: 33 `w25mv` marks
    /// ok=1 under the fam2 (-Urn) envelope with fam=2
    /// verdict strings, the cnt ledger identical to the
    /// carrier's, and the strace recording 31 nr-440 calls
    /// (29 parent + ept child + sdr child) + 7 pidfd_open
    /// (5 parent + 2 children).
    #[test]
    fn dry_run_strace_honest() {
        let out = read_anchor(DRY_RUN);
        let mut marks = 0usize;
        for line in out.lines() {
            if line.contains(" w25mv ") || line.contains(": w25mv ") {
                marks += 1;
                assert!(line.contains("ok=1"), "dry-run mark not ok=1: {line}");
            }
        }
        assert_eq!(marks, 33, "dry-run carries 33 w25mv marks (32 + all+)");
        for stage in STAGES {
            let needle = format!("w25mv {stage} ");
            assert_eq!(
                find(&out, &needle),
                1,
                "dry-run mark {needle} not a singleton"
            );
        }
        let gpd = out.lines().find(|l| l.contains("w25mv gpd ")).unwrap_or("");
        assert!(
            gpd.contains("rc=-1") && gpd.contains("fam=2"),
            "fam2 wire: gpd carries the EPERM family detection"
        );
        let ept = out.lines().find(|l| l.contains("w25mv ept ")).unwrap_or("");
        assert!(
            ept.contains("su=-22") && ept.contains("rc=-1"),
            "fam2 wire: ept carries honest failed drop + EPERM"
        );
        let cnt = out.lines().find(|l| l.contains("w25mv cnt ")).unwrap_or("");
        for (f, v) in [(" mv=", 29), (" pf=", 5), (" ch=", 4), (" mt=", 3)] {
            assert_eq!(field(cnt, f), v, "dry-run cnt{f}");
        }
        assert_eq!(find(&out, "w25mv fail"), 0, "no fail marks");
        let st = read_anchor(DRY_STRACE);
        assert_eq!(
            find(&st, "process_madvise("),
            31,
            "strace process_madvise tally must be 31 (29+2 children)"
        );
        assert_eq!(
            find(&st, "pidfd_open("),
            7,
            "strace pidfd_open tally must be 7 (5+2 children)"
        );
    }

    /// This review's own host re-probe (raw-asm nr 440 +
    /// nr 434 so the -errno gates are not glibc-flattened):
    /// the fam1 real-uid0 leg reproduces every claimed
    /// verdict, and the fam2 -Urn leg lands the cap wall on
    /// every valid leg.
    #[test]
    fn host_reprobe_verified() {
        let u0 = read_anchor(REPROBE_UID0);
        for needle in [
            "mv-reprobe: host 6.8.0-1061-aws",
            "gpd_cold_self            rc=4096",
            "pgt_self                 rc=4096",
            "wnr_self                 rc=4096",
            "clp_self                 rc=-22",
            "lck_locked               lk=0 rc=-22",
            "mis_align                rc=-22",
            "fl1_flag1                rc=-22",
            "fl2_flagFF               rc=-22",
            "fbf_flag1_badfd          rc=-22",
            "flag_over_badvec         rc=-22",
            "vl0_vlen0                rc=0",
            "zln_iovlen0              rc=0",
            "vbf_badvec               rc=-14",
            "vbd_badvec_badfd         rc=-14",
            "vpn_vec_prot_none        rc=-14",
            "vln_maxiov               rc=-22",
            "vec_over_badbehav        rc=-14",
            "pidfd_over_badbehav      rc=-9",
            "vv2_scatter              rc=8192",
            "bh0_adv0                 rc=-22",
            "bh4_dontneed             rc=-22",
            "bhb_big                  rc=-22",
            "nmm_unmapped             rc=-12",
            "prt_hole                 rc=-12",
            "efd_battery              r1=-9 r2=-9 r3=-9",
            "rc=-3 rc2=-3",
            "ept_parent",
            "su=0",
            "rc=-13",
            "sdr_self",
            "rc=-1",
            "cht_remote",
            "r1=4096 r2=4096 r3=-22",
        ] {
            assert!(u0.contains(needle), "uid0 reprobe missing {needle}");
        }
        let urn = read_anchor(REPROBE_URN);
        for needle in [
            "mv-reprobe: host 6.8.0-1061-aws",
            "gpd_cold_self            rc=-1",
            "fl1_flag1                rc=-22",
            "flag_over_badvec         rc=-22",
            "vbf_badvec               rc=-14",
            "pidfd_over_badbehav      rc=-9",
            "efd_battery              r1=-9 r2=-9 r3=-9",
            "rc=-3 rc2=-3",
            "cht_remote",
            "r1=-1 r2=-1 r3=-1",
        ] {
            assert!(urn.contains(needle), "Urn reprobe missing {needle}");
        }
        let src = read_anchor(REPROBE_C);
        for needle in [
            "raw_sc(440",
            "raw_sc(434",
            "MADV_COLLAPSE",
            "setuid",
            "pidfd_open",
        ] {
            assert!(src.contains(needle), "reprobe source missing {needle}");
        }
    }

    /// Syscall truth re-verified: the kernel-semantics table
    /// carries the gate order + errno taxonomy checked
    /// against this review's own re-probe; the committed
    /// bzImage's kallsyms carries the live nr-440 family.
    #[test]
    fn syscall_truth_verified() {
        let sem = read_anchor(KERN_SEM);
        for needle in [
            "process_madvise",
            "pidfd_open",
            "nr 440",
            "-EBADF",
            "-EINVAL",
            "-ESRCH",
            "-EFAULT",
            "-ENOMEM",
            "-EACCES",
            "-EPERM",
            "CAP_SYS_NICE",
            "mm_access",
            "import_iovec",
            "pidfd_get_task",
            "behavior_valid",
            "__x64_sys_process_madvise",
            "__x64_sys_pidfd_open",
            "6.6.14-0-virt",
        ] {
            assert!(sem.contains(needle), "kernel-semantics missing {needle}");
        }
    }

    /// The compact census graft is intact at the merged tip
    /// -- re-derived, not trusted: the packed stage blob
    /// riding .data, the fn-scoped [AtomicU16; 36], the
    /// shared `w25mv_arm` prefix-scan (`p + 6`) bare-called
    /// at both uart sites strictly after w25sb_arm,
    /// w25qc_dec_field ledger reuse, and the loop-driven
    /// `w25mv done:` print strictly after w25ft's own.
    #[test]
    fn census_graft_intact() {
        let leg = read_anchor(LEG_RS);
        let blob = "ini mmp pfo gpd slf pgt wnr clp lck mis fl1 fl2 fbf vl0 zln \
                    vbf vbd vpn vln vv2 bh0 bh4 bhb nmm prt efd esr ept sdr cht \
                    cnt all";
        for needle in [
            "static W25MV_CTRS: [AtomicU16; 36]",
            "static W25MV_STAGES: [u8; 127]",
            blob,
            "fn w25mv_arm(line: &str)",
            "line.find(\"w25mv \")",
            "[p + 6..]",
            "w25qc_dec_field(line, \" mv=\")",
            "w25qc_dec_field(line, \" pf=\")",
            "w25qc_dec_field(line, \" ch=\")",
            "w25qc_dec_field(line, \" mt=\")",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("w25mv_arm({site});");
            assert!(leg.contains(&needle), "arm site {needle} missing");
            // strictly after w25sb_arm at the same site
            let at = leg.find(&needle).unwrap();
            let win = &leg[..at];
            let sb = win.rfind(&format!("w25sb_arm({site})"));
            assert!(sb.is_some(), "w25sb_arm must precede {needle}");
        }
        let ft = leg.find("w25ft done:").unwrap();
        let mine = leg.find("w25mv done:").unwrap();
        assert!(ft < mine, "w25mv census must print after w25ft's");
        // emit-after-check + fail park, re-read in init.c.
        let init = read_anchor(INIT_C);
        for needle in [
            "w25mv_pre",
            "w25mv_tail",
            "w25mv_fail",
            "w25xz",
            "static unsigned long w25mv_n_mv",
            "static unsigned long w25mv_n_pf",
            "static unsigned long w25mv_n_ch",
            "static unsigned long w25mv_n_mt",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
    }

    /// Firstness and the lane window: the source audit
    /// records zero pre-merge process_madvise call-sites
    /// outside the lane's own files and zero TRACK-U hits at
    /// merge base 0739b3ed7; the merge stayed inside the
    /// sanctioned surface (zero kernel/src/shared/libveridian
    /// /pm bytes on the lane side; loader.rs +1 comment).
    #[test]
    fn firstness_and_window() {
        let audit = read_anchor(SRC_AUDIT);
        for needle in [
            "FIRSTNESS",
            "process_madvise",
            "0739b3ed7",
            "TRACK-U hits at merge base: 0",
            "w25mv_pmv(",
            "w25mv_pfo(",
            "strace ledger",
            "mt=3",
        ] {
            assert!(audit.contains(needle), "source-audit missing {needle}");
        }
        // No sibling persona carries the door.
        for f in [
            "tools/linux-guest/src/w25-process-mrelease-init.c",
            "tools/linux-guest/src/w25-pidfd-init.c",
            "tools/linux-guest/src/w25-memfd-secret-init.c",
        ] {
            let s = read_anchor(f);
            assert!(
                !s.contains("process_madvise"),
                "firstness broken: {f} names process_madvise"
            );
        }
    }

    /// The review's own bookkeeping surface: review doc,
    /// this pin file, sidecar, evidence set, .gitignore
    /// negations, and the successor admits (MODS + ROWS +
    /// END + TRACK-U).
    #[test]
    fn rev_bookkeeping() {
        for f in [
            REVIEW_DOC,
            SELF_RS,
            SIDECAR,
            ELF_REMEASURE,
            REPROBE_C,
            REPROBE_URN,
            REPROBE_UID0,
            SRC_AUDIT,
            KERN_SEM,
            SLICES,
        ] {
            let p = anchor_path(f);
            assert!(p.exists(), "missing {f}");
            let bytes = std::fs::read(&p).unwrap();
            assert!(
                bytes.iter().all(|b| b.is_ascii()),
                "{f} carries non-ASCII bytes"
            );
        }
        assert!(anchor_path(EVID_DIR).exists(), "evidence dir missing");
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "VERDICT: REVISE",
            "F-W25MV-REV-1",
            "F-W25MV-REV-2",
            "0C/0M/1m/1nn",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-process-madvise-rev |"),
            "rev TRACK-U row missing"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-process-madvise/**/*.log",
            "!kernel/logs/rev-w25-process-madvise/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(
            successor_admits("pub mod r_rev_w25_process_madvise;"),
            "MODS admit missing"
        );
        assert!(
            successor_admits("| w25-process-madvise-rev |"),
            "ROWS admit missing"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("pub mod r_rev_w25_process_madvise;"),
            "END decl missing"
        );
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25MV-REV-1 (m): the lane doc (:157), the impl
    /// sidecar (:59-60), and host-probe.log's closing line
    /// all claim "all 36 counters =1" on the `w25mv done:`
    /// census -- contradicted by the wire those same files
    /// reproduce: the done line's 32 stage counters are =1
    /// but its four ledger cells are mv=29 pf=5 ch=4 mt=3.
    /// The persona's own pin asserts the correct split (the
    /// machinery is honest); the prose mislabels it on
    /// three surfaces. FIXED: no committed surface claims
    /// "all 36 counters =1" (the honest record is "32 stage
    /// counters =1" + the ledger fields).
    #[test]
    fn defect_F_w25mv_rev1_done_line_counter_count() {
        for (name, f) in [
            ("lane doc", LANE_DOC),
            ("impl sidecar", IMPL_SIDECAR),
            ("host-probe.log", PROBE_LOG),
        ] {
            let s = read_anchor(f);
            assert!(
                !s.contains("all 36 counters =1"),
                "F-W25MV-REV-1 unhealed: {name} still claims \
                 'all 36 counters =1' -- the done line's four \
                 ledger cells are mv=29 pf=5 ch=4 mt=3, not =1"
            );
        }
    }

    /// F-W25MV-REV-2 (nn): the loader clause records
    /// "baseline pre-graft 192 PT_LOAD (162+18+12) demand
    /// 211 ... +1 page .text delta" and the TRACK-U impl row
    /// "PT_LOAD DELTA +1 page (.text)" -- lane-frame numbers
    /// measured vs e9059b8fe (pre-faccessat2-union; every
    /// number verifies byte-exact) but un-anchored inside a
    /// union clause, where the merge-frame truth is marginal
    /// delta ZERO: merge base 0739b3ed7 already stands at
    /// 193/212 (sha256 b2c17f4f.., the rev-w25-faccessat2
    /// merged-tip record) and this graft stayed in-page
    /// (LOAD1 byte-same 0xa3000; the sidecar itself
    /// discloses "my arm/print stayed in-page this round").
    /// FIXED: the clause window names its frame (e.g.
    /// "e9059b8fe") or records the in-page marginal delta
    /// vs the merge base.
    #[test]
    fn defect_F_w25mv_rev2_clause_frame_unanchored() {
        let loader = read_anchor(LOADER_RS);
        // Scope the needle to this lane's own clause window --
        // foreign clauses legitimately carry their own eras'
        // numbers.
        let lane_window = {
            let start = loader
                .find("Re-aim (w25-process-madvise")
                .expect("madvise clause");
            let end = loader[start..]
                .find("/*")
                .map(|o| start + o)
                .unwrap_or(loader.len());
            loader[start..end].to_string()
        };
        assert!(
            lane_window.contains("e9059b8fe")
                || lane_window.contains("in-page")
                || lane_window.contains("marginal"),
            "F-W25MV-REV-2 unhealed: the madvise clause still cites \
             'baseline pre-graft 192 PT_LOAD' without naming its \
             e9059b8fe frame -- on the merged tree the graft's \
             marginal delta is 0 (merge base already 193/212)"
        );
    }
}
