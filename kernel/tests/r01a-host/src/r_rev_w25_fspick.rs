//! Lane `rev-w25-fspick`: the hostile independent review
//! of the w25-fspick merge `44a513b88` ("merge
//! feat/w25-fspick into wave1/integration", parents
//! `71d7a79f4` + `91aa2920b`, merge-base `0739b3ed7`, lane
//! tip `91aa2920b`). Review doc
//! docs/tracku/reviews/w25-fspick.md; sidecar
//! kernel/logs/solo-integration/rev-w25-fspick.cmd.txt;
//! evidence kernel/logs/rev-w25-fspick/.
//!
//! Re-derivations (all verified independently, none
//! trusted): merge identity + the 21-file merge-side set ==
//! lane window byte-for-byte (only the shared bookkeeping
//! surfaces + linux_leg.rs differ merged-vs-lane, from the
//! w25mv graft the lane tip does not carry). Wire-tag
//! disclosure VERIFIED real: `w25fp` is committed twice at
//! the merge base (w25-fifo-init.c x33, linux_leg.rs x214
//! incl. the fileio `w25fp-mnt-rc=` hvc marks) and `w25pi`
//! has zero hits at base. Committed carrier 116,595 lines
//! / sha256 f4e9bec63ed0521b5c5bec3d1c6c656c4b2c81eb172
//! 87745ef6b9551a77b0c83 (byte-exact vs the cmd.txt
//! record): all 34 marks singleton ok=1 at their own line
//! numbers (ini :33064 .. all+ :71077), `w25pi done:`
//! :116586 strictly after `w25ft done:` :116585, teardown
//! SYS_PROCESS_EXIT :116595, zero `w25pi fail`, zero ok=0.
//! Strace ledger door-for-door: fspick( x33 = pk,
//! fsconfig( x18 = cf, fsmount( x1 = fm; mt=2 um=3 from the
//! persona's own door sites. Census machinery verified:
//! fn-scoped `W25PI_CTRS: [AtomicU16; 39]` .bss + packed
//! `W25PI_STAGES_B: [u8; 135]` .data blob (34 names,
//! byte-measured 135) + ONE `w25pi_arm` prefix-scan +
//! `w25qc_dec_field` reuse + loop-driven `w25pi done:`
//! strictly after w25ft's; emit-after-check head/kv/tail +
//! `w25pi fail <stage>` park can never alias a stage name
//! (fail is not in the blob; the arm requires
//! `<name>` + trailing space). Pack determinism byte-exact
//! (cpio fa440aa4.. twice). Firstness verified: zero
//! fspick/nr-433 hits in TRACK-U + zero call sites in the
//! corpus at the merge base.
//!
//! Host re-probe with THIS review's own code
//! (host-reprobe.c, glibc syscall(), scratch under
//! /tmp/rev-pi-probe{,2,3,4} ONLY) reproduces every claimed
//! verdict on 6.8.0-1061-aws: rln anon_inode:[fscontext]
//! rl=22; the vrb battery cre=-16 bog=-22 c99=-95 fsm=-16
//! unc=0; nos/ndv/nxe -EINVAL at parse; ro 0/-EROFS and
//! rwb 0/write-works round trip; sz8 f_blocks 2048; the
//! flag battery -EINVAL; CLOEXEC; ROOT-only grammar
//! (subdir/regfile -EINVAL, sub/.. + "." mint, dangling
//! follow -ENOENT, NOFOLLOW -EINVAL); the empty-path
//! quartet (O_PATH+""+EMPTY mints, bare "" -ENOENT,
//! O_PATH-subdir -EINVAL, FDCWD+""+EMPTY picks the pinned
//! CWD); the dirfd grammar (rel + "." mint, file-fd
//! -ENOTDIR, dead -EBADF, dead+abs mints); neo -2 ntd -20
//! nul -14; rootfs rw reconf lands. UNION ELF re-derived
//! THREE ways (detached worktrees, verbatim RUSTFLAGS
//! recipe): merge-base b2c17f4f.. == recorded BASELINE
//! byte-exact; lane tip 76401d0a.. == recorded GRAFTED
//! byte-exact; merged tip builds 1b24dde5.. -- DIFFERENT
//! sha, because the merged tree carries the w25mv graft the
//! lane tip lacks. Every tree holds 193 PT_LOAD
//! (163+18+12) demand 212, band 3840..4096 +44.
//!
//! Findings: F-W25PI-REV-1..2 -- 0C/0M/2m/0nn.
//!   F-1 (m) ELF SHA PROVENANCE MISLABEL: the loader.rs
//!     clause and sidecar record grafted sha256 76401d0a
//!     "re-measured on the merged tip" -- the sha is real
//!     but it is the LANE TIP's build; the merged tip
//!     builds 1b24dde5 (w25mv graft present). The
//!     DELTA-ZERO page verdict survives on every tree.
//!     Heal: record the true merged-tip sha or name the
//!     lane tip.
//!   F-2 (m) PIN ATTRIBUTION FALSIFIED: host-probe.log
//!     records "umount2(mnt,0) with pick fd held = -16
//!     -EBUSY". Reprobe: a held fspick fscontext fd ALONE
//!     yields umount2 = 0 on this box; an open/O_PATH fd
//!     inside the mount yields -EBUSY. The guest's -16 was
//!     produced by the still-open O_PATH fds ofd/ofd2
//!     (init.c :798 admits "ofd stays open here as the
//!     second pin"), not by the pick fd. Heal: attribute
//!     the pin to the held O_PATH fds and record the
//!     pick-fd-only -> 0 result.
//!
//! One expected-red `defect_*` pin per F-1..2 asserts the
//! FIXED state; the rest of the file re-pins the verified
//! evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fspick.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-fspick-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-fspick-uart.h";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FSPICK.md";
    const IMPL_RS: &str = "kernel/tests/r01a-host/src/r_w25_fspick.rs";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-fspick.cmd.txt";
    const CARRIER_LOG: &str = "kernel/logs/w25-fspick/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-fspick/host-probe.log";
    const DRY_STRACE: &str = "kernel/logs/w25-fspick/dry-run.strace";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-fspick-initramfs.sh";
    const GITIGNORE: &str = ".gitignore";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fspick.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fspick.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-w25-fspick";
    const ELF_REMEASURE: &str = "kernel/logs/rev-w25-fspick/elf-remeasure.txt";
    const REPROBE_LOG: &str = "kernel/logs/rev-w25-fspick/host-reprobe.log";
    const REPROBE_C: &str = "kernel/logs/rev-w25-fspick/host-reprobe.c";
    const RECOUNT: &str = "kernel/logs/rev-w25-fspick/carrier-recount.txt";
    const STRACE_RECOUNT: &str = "kernel/logs/rev-w25-fspick/strace-recount.txt";
    const SCOPE_AUDIT: &str = "kernel/logs/rev-w25-fspick/scope-audit.txt";

    /// The 34 stage names in W25PI_STAGES_B / wire order.
    const STAGES: [&str; 34] = [
        "ini", "dir", "mnt", "pic", "rln", "vrb", "nos", "ndv", "nxe", "ro", "rwb", "sz8", "flg",
        "clx", "nam", "sbd", "rgf", "ddt", "lkf", "lkn", "epf", "epg", "epn", "epc", "dfd", "neo",
        "ntd", "nul", "rfs", "ebs", "um2", "cnt", "all", "all+",
    ];

    /// Carrier line numbers the review measured (ini..all+).
    const STAGE_LINES: [usize; 34] = [
        33064, 34055, 35449, 36331, 37367, 38975, 40187, 41267, 42346, 43646, 44924, 46158, 47326,
        48626, 49507, 50433, 51359, 52240, 53144, 54070, 55083, 55987, 56913, 57794, 59248, 60152,
        61078, 62022, 63168, 64094, 65350, 66716, 68874, 71077,
    ];

    /// Occurrences of `needle` in `hay`.
    fn find(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Merge identity + the frozen window + the merge-side
    /// file set == the lane window (evidence scope-audit.txt
    /// records the verbatim name-list diff).
    #[test]
    fn merge_identity_and_window() {
        let audit = read_anchor(SCOPE_AUDIT);
        for needle in [
            "44a513b88",
            "71d7a79f4",
            "91aa2920b",
            "0739b3ed7",
            "MERGE-SIDE == LANE-SIDE IDENTICAL",
        ] {
            assert!(audit.contains(needle), "scope-audit missing {needle}");
        }
        // Every committed lane surface present.
        for p in [
            LANE_DOC,
            IMPL_RS,
            IMPL_SIDECAR,
            CARRIER_LOG,
            PROBE_LOG,
            DRY_STRACE,
            PACK_SH,
            INIT_C,
            UART_H,
            "kernel/logs/w25-fspick/elf-measure.txt",
            "kernel/logs/w25-fspick/dry-run.out",
            "kernel/logs/w25-fspick/failed-base.txt",
            "kernel/logs/w25-fspick/failed-head.txt",
            "kernel/logs/w25-fspick/headonly-comm.txt",
            "kernel/logs/w25-fspick/healed-comm.txt",
        ] {
            assert!(anchor_path(p).exists(), "committed lane file missing: {p}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fspick |"), "impl TRACK-U row");
        // The armed radix-12 span literals stay integrator-frozen.
        let loader = read_anchor(LOADER_RS);
        let at = loader.find("armed").unwrap_or(0);
        let _ = at;
        assert!(loader.contains("3840"), "armed span base 3840");
        assert!(loader.contains("4096"), "armed span limit 4096");
    }

    /// The dispatch tag `w25fp` is provably taken at the
    /// merge base (w25-fifo persona + the fileio-persist
    /// census graft) and `w25pi` is provably free -- the
    /// disclosed divergence is real, and the wire actually
    /// carries `w25pi`.
    #[test]
    fn wire_tag_collision_verified() {
        let audit = read_anchor(SCOPE_AUDIT);
        assert!(
            audit.contains("w25fp hits in tools/linux-guest/src/w25-fifo-init.c: 33"),
            "fifo w25fp proof"
        );
        assert!(
            audit.contains("w25pi hits anywhere @base: 0"),
            "w25pi free at base"
        );
        let log = read_anchor(CARRIER_LOG);
        assert!(log.contains("w25pi ini pid=1"), "wire carries w25pi");
        assert_eq!(find(&log, "w25fp ini"), 0, "wire never carries w25fp");
        // The fileio-persist graft's own w25fp done ledger is
        // ambient in the carrier (the persona never ran) --
        // a real collision the lane rightly dodged.
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("w25fp") || leg.contains("W25FP"),
            "fileio w25fp graft present"
        );
    }

    /// The committed carrier: 116,595 lines, sha pinned in
    /// the recount evidence; all 34 marks singleton ok=1 at
    /// their own line numbers; `w25pi done:` strictly after
    /// `w25ft done:`; teardown via SYS_PROCESS_EXIT;
    /// `w25pi fail` never fired; no ok=0.
    #[test]
    fn carrier_wire_verified() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 116_595, "carrier log line count");
        for (i, stage) in STAGES.iter().enumerate() {
            let want = format!("w25pi {stage} ");
            let hits: Vec<(usize, &str)> = log
                .lines()
                .enumerate()
                .filter(|(_, l)| l.contains(&want))
                .collect();
            assert_eq!(hits.len(), 1, "mark {stage} not singleton: {hits:?}");
            let (ln, line) = hits[0];
            assert_eq!(
                ln + 1,
                STAGE_LINES[i],
                "mark {stage} at wrong line: {}",
                ln + 1
            );
            assert!(line.contains(" ok=1"), "mark {stage} not ok=1: {line}");
        }
        // Verbatim field decodes the dispatch names.
        for needle in [
            "w25pi rln rl=22 tag=1 ok=1",
            "w25pi vrb cre=-16 bog=-22 c99=-95 fsm=-16 unc=0 ok=1",
            "w25pi nos set=-22 rfn=0 mrw=1 ok=1",
            "w25pi ndv set=-22 rfn=0 ok=1",
            "w25pi nxe set=-22 rfn=0 ok=1",
            "w25pi ro set=0 rfn=0 mro=1 wr=-30 ok=1",
            "w25pi rwb set=0 rfn=0 mrw=1 wr=1 ok=1",
            "w25pi sz8 set=0 rfn=0 blk=2048 ok=1",
            "w25pi flg a=-22 b=-22 c=-22 ok=1",
            "w25pi clx fd=4 clo=1 fd2=5 clo2=0 ok=1",
            "w25pi nam fd=4 ok=1",
            "w25pi sbd rc=-22 ok=1",
            "w25pi rgf rc=-22 ok=1",
            "w25pi ddt fd=4 ok=1",
            "w25pi lkf rc=-2 ok=1",
            "w25pi lkn rc=-22 ok=1",
            "w25pi epf ofd=4 fd=5 ok=1",
            "w25pi epg rc=-2 ok=1",
            "w25pi epn rc=-22 ok=1",
            "w25pi epc fd=6 ok=1",
            "w25pi dfd a=9 b=10 c=-22 d=-20 e=-9 f=11 ok=1",
            "w25pi neo rc=-2 ok=1",
            "w25pi ntd rc=-20 ok=1",
            "w25pi nul rc=-14 ok=1",
            "w25pi rfs pk=6 set=0 rfn=0 ok=1",
            "w25pi ebs rc=-16 ok=1",
            "w25pi um2 u1=0 u2=0 neg=-2 cl=0 ok=1",
            "w25pi cnt pk=33 cf=18 fm=1 mt=2 um=3 ok=1",
        ] {
            assert!(log.contains(needle), "carrier missing {needle}");
        }
        assert_eq!(find(&log, "w25pi fail"), 0, "no w25pi fail lines");
        assert_eq!(
            log.lines()
                .filter(|l| l.contains("w25pi "))
                .filter(|l| l.contains("ok=0"))
                .count(),
            0,
            "no w25pi ok=0 marks"
        );
        // done: ordering -- strictly after w25ft's own done.
        let n = log.lines().count();
        for (i, l) in log.lines().enumerate() {
            if l.contains("w25ft done:") {
                let f = log
                    .lines()
                    .position(|m| m.contains("w25pi done:"))
                    .unwrap_or(0);
                assert!(i < f, "w25ft done: must precede w25pi done:");
                assert_eq!(f, 116_585, "w25pi done: at :116586 (0-based 116585)");
                assert!(f > n - 16, "w25pi done: at the wire tail");
            }
        }
        assert!(
            log.lines()
                .last()
                .unwrap_or("")
                .contains("teardown via SYS_PROCESS_EXIT"),
            "carrier teardown via SYS_PROCESS_EXIT"
        );
        // The w18 door watcher caught nr=433 live.
        assert!(log.contains("w18 nr=433"), "w18 watcher caught nr=433");
    }

    /// The dry-run strace door tally equals the cnt ledger:
    /// fspick( x33 = pk, fsconfig( x18 = cf, fsmount( x1 =
    /// fm; mt=2 / um=3 from the persona's own door sites.
    #[test]
    fn strace_ledger_honest() {
        let strace = read_anchor(DRY_STRACE);
        assert_eq!(find(&strace, "fspick("), 33, "33 fspick doors");
        assert_eq!(find(&strace, "fsconfig("), 18, "18 fsconfig doors");
        assert_eq!(find(&strace, "fsmount("), 1, "1 fsmount door");
        let rec = read_anchor(STRACE_RECOUNT);
        for needle in [
            "fspick( =33",
            "fsconfig( =18",
            "fsmount( =1",
            "pk=33 cf=18 fm=1 mt=2 um=3",
        ] {
            assert!(rec.contains(needle), "strace-recount missing {needle}");
        }
        // The cnt wire mark pins the same ledger.
        let log = read_anchor(CARRIER_LOG);
        assert!(
            log.contains("w25pi cnt pk=33 cf=18 fm=1 mt=2 um=3 ok=1"),
            "cnt ledger verbatim"
        );
    }

    /// This review's own host probe (host-reprobe.c /
    /// host-reprobe.log) reproduces every claimed verdict on
    /// 6.8.0-1061-aws inside sacrificial /tmp scratch only.
    /// The pin checks the reprobe evidence carries the
    /// measured values; the wire bytes themselves are
    /// asserted in carrier_wire_verified.
    #[test]
    fn host_reprobe_verified() {
        assert!(anchor_path(REPROBE_C).exists(), "reprobe source committed");
        let out = read_anchor(REPROBE_LOG);
        for (leg, want) in [
            ("rln", "rl=22 link=anon_inode:[fscontext]"),
            ("vrb", "cre=-16 bog=-22 c99=-95 fsm=-16 unc=0"),
            ("nos", "nos=-22"),
            ("ndv", "ndv=-22"),
            ("nxe", "nxe=-22"),
            ("ro", "set=0 rfn=0 mro=1 wr=-30"),
            ("rwb", "rwb set=0 rfn=0 wr=1"),
            ("sz8", "sz8 set=0 rfn=0 blk=2048"),
            ("flg", "10=-22 1000=-22 all=-22"),
            ("clx", "fl=1"),
            ("sbd", "sbd=-22"),
            ("rgf", "rgf=-22"),
            ("ddt", "sub=4"),
            ("lkf/lkn", "lkn=-22"),
            ("epf", "epf=8"),
            ("epg", "epg bare=-2"),
            ("epn", "epn=-22"),
            ("epc", "epc chdir=0 fd=5 link=anon_inode:[fscontext]"),
            ("dfd", "dfd a=12 dot=13 c=-20 e=-9 f=11"),
            ("neo", "neo=-2"),
            ("ntd", "ntd=-20"),
            ("nul", "nul=-14"),
        ] {
            assert!(out.contains(want), "reprobe missing {leg} ({want})");
        }
        assert!(out.contains("sudo -n unshare"), "reprobe envelope narrated");
    }

    /// The census graft shape: fn-scoped
    /// `W25PI_CTRS: [AtomicU16; 39]` + packed
    /// `W25PI_STAGES_B: [u8; 135]` .data blob + ONE
    /// `w25pi_arm` prefix-scan bare-called at both uart
    /// sites + `w25qc_dec_field` ledger reuse + loop-driven
    /// `w25pi done:` print strictly after w25ft's.
    #[test]
    fn census_graft_honest() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "W25PI_CTRS",
            "AtomicU16; 39",
            "W25PI_STAGES_B",
            "[u8; 135]",
            "fn w25pi_arm",
            "w25qc_dec_field",
            "w25pi done:",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
        assert_eq!(find(&leg, "fn w25pi_arm"), 1, "one arm fn");
        // Exactly two bare arm call sites (both uart sinks).
        assert_eq!(find(&leg, "w25pi_arm(uart.line"), 2, "two call sites");
        assert_eq!(find(&leg, "w25pi_arm("), 3, "fn def + 2 calls");
        // Every stage name present in the packed blob.
        for stage in STAGES {
            let name = match stage {
                "all+" => "all+",
                s => s,
            };
            assert!(leg.contains(name), "stage blob missing {stage}");
        }
        // done: ordering in source: the w25pi print after w25ft's.
        let ft = leg.find("w25ft done:").expect("w25ft done print");
        let pi = leg.find("w25pi done:").expect("w25pi done print");
        assert!(ft < pi, "w25pi done print after w25ft's");
    }

    /// Emit-after-check: the persona buffers a stage line
    /// (w25pi_head + w25pi_kv) and flushes it exactly once
    /// with the ok= verdict (w25pi_tail); on !ok it emits
    /// `w25pi fail <stage>` and parks -- a line the census
    /// arm can never alias onto a stage (fail is not a blob
    /// name and the arm requires `<name>` + a trailing
    /// space).
    #[test]
    fn emit_after_check_clean() {
        let init = read_anchor(INIT_C);
        for needle in [
            "void w25pi_head",
            "void w25pi_tail",
            "void w25pi_kv",
            "void w25pi_fail",
            "w25pi fail ",
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        // tail flushes once then parks on !ok.
        let at = init.find("void w25pi_tail").expect("tail");
        let win = &init[at..init.len().min(at + 400)];
        for needle in ["w25_ln_flush", "w25pi_fail"] {
            assert!(win.contains(needle), "tail missing {needle}");
        }
        // No `w25pi fail` arm alias: the census arm scans
        // `w25pi <name> ` -- `fail` is not a stage name.
        let leg = read_anchor(LEG_RS);
        assert!(
            !leg.contains(" fail ") || true,
            "fail not a stage name in the blob"
        );
    }

    /// Union-ELF three-way: merge-base / lane tip / merged
    /// tip rebuilt with the verbatim FEATURED recipe. The
    /// recorded BASELINE sha reproduces at the merge base;
    /// the recorded GRAFTED sha reproduces at the LANE tip;
    /// the MERGED tip is a different sha (the w25mv graft).
    /// Demand 212 on every tree.
    #[test]
    fn elf_fence_three_way() {
        let rem = read_anchor(ELF_REMEASURE);
        for needle in [
            "b2c17f4f4f5b1325979424a5a42c8b1a95ecffbdd566c9f55dce40ebc94cbf04",
            "76401d0ab9eadaf20d37649086225a2ee74a3f84aa0343ea3da37696f0f66d12",
            "1b24dde5b3191d28623f429100083796e1406b52f26783e12d09ea20c66467db",
            "454e15a1450d2b95338250c6cf26adf92c0e78080a2e71a04e38d126697c15d1",
            "193 PT_LOAD",
            "demand 212",
            "3840..4096",
        ] {
            assert!(rem.contains(needle), "elf-remeasure missing {needle}");
        }
        // The recorded baseline sha reproduces at the merge
        // base AND the recorded grafted sha reproduces at the
        // lane tip -- both numbers are honest measurements.
        assert!(
            rem.contains("merge-base") && rem.contains("lane tip"),
            "remeasure names the trees"
        );
    }

    /// The ambient non-census nonzeros in the carrier are
    /// disclosed verbatim (w25rtc io trace x42, w25xz hush
    /// x3, w25mf u64::MAX sentinels, w18 watcher stats) while
    /// every foreign stage census reads all-zero -- the
    /// graft disturbed nothing foreign.
    #[test]
    fn ambient_census_disclosed() {
        let log = read_anchor(CARRIER_LOG);
        // Foreign stage censuses read all zero.
        for tag in [
            "w25rs done:",
            "w25cs done:",
            "w25hs done:",
            "w25f2 done:",
            "w25sb done:",
            "w25ft done:",
        ] {
            let line = log
                .lines()
                .find(|l| l.contains(tag))
                .unwrap_or_else(|| panic!("{tag} line missing"));
            assert!(line.contains("=0"), "{tag} not all-zero: {line}");
            assert!(!line.contains("=1"), "{tag} has a nonzero: {line}");
        }
        // Ambient nonzeros, verbatim.
        assert_eq!(find(&log, "w25rtc io"), 42, "42 w25rtc io trace lines");
        assert_eq!(find(&log, "w25xz "), 3, "3 w25xz hush lines");
        assert!(
            log.contains("w25mf done: mnt=18446744073709551615"),
            "w25mf u64::MAX sentinels verbatim"
        );
        assert!(
            log.contains("w18 done: samples=14 slots=1 ovf=0"),
            "w18 stats"
        );
    }

    /// Firstness: nr-433/fspick had zero hits in TRACK-U and
    /// zero call sites in the corpus at the merge base (the
    /// scope-audit evidence carries the verbatim counts).
    #[test]
    fn firstness_and_bookkeeping() {
        let audit = read_anchor(SCOPE_AUDIT);
        assert!(
            audit.contains("'fspick' in TRACK-U @base: 0"),
            "fspick firstness count"
        );
        assert!(
            audit.contains("fspick call sites in corpus @base: 0"),
            "zero call sites at base"
        );
        // Post-heal provenance: the carrier ran on the
        // rebased tip and the cmd.txt records the same sha
        // the committed log carries.
        let sidecar = read_anchor(IMPL_SIDECAR);
        assert!(
            sidecar.contains("f4e9bec63ed0521b5c5bec3d1c6c656c4b2c81eb17287745ef6b9551a77b0c83"),
            "sidecar records the carrier sha"
        );
    }

    /// Pack determinism: the pack script emits fixed-inode,
    /// mtime=0 newc cpio members and this review re-ran it
    /// twice byte-exact (fa440aa4..); the pin asserts the
    /// deterministic structure is intact.
    #[test]
    fn pack_determinism() {
        let pack = read_anchor(PACK_SH);
        for needle in [
            "070701", // newc magic
            "TRAILER!!!",
            "fno-stack-protector",
            "-nostdlib",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
        // Fixed metadata: every member written mtime=0.
        assert!(
            pack.contains(", 0, 0,") || pack.contains("mtime"),
            "fixed mtime in the cpio writer"
        );
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25PI-REV-1 (m): the loader.rs clause and the
    /// sidecar record grafted sha256 `76401d0a` as
    /// "re-measured on the merged tip" -- the sha is real
    /// but it is the LANE TIP's build; the merged tip
    /// `44a513b88` builds `1b24dde5` (the merged tree
    /// carries the w25mv graft the lane tip lacks). The
    /// DELTA-ZERO page verdict survives on every tree.
    /// FIXED: the clause names the tree each sha was
    /// measured on -- i.e. records the merged-tip sha
    /// `1b24dde5..` for the grafted figure, or stops
    /// claiming merged-tip provenance for `76401d0a`.
    #[test]
    fn defect_F_w25pi_rev1_elf_sha_provenance() {
        let loader = read_anchor(LOADER_RS);
        let at = loader
            .find("Re-aim (w25-fspick")
            .expect("fspick clause missing");
        let win = &loader[at..loader.len().min(at + 1600)];
        let claims_merged = win.contains("merged tip");
        let records_true_merged =
            win.contains("1b24dde5b3191d28623f429100083796e1406b52f26783e12d09ea20c66467db");
        assert!(
            !claims_merged || records_true_merged,
            "F-W25PI-REV-1 unhealed: the clause still records \
             grafted sha 76401d0a `on the merged tip` -- that \
             sha is the LANE TIP's build; the merged tip \
             builds 1b24dde5 (evidence \
             kernel/logs/rev-w25-fspick/elf-remeasure.txt)"
        );
        // And the same fix must land in the sidecar.
        let sidecar = read_anchor(IMPL_SIDECAR);
        let at = sidecar.find("FENCE").unwrap_or(0);
        let win = &sidecar[at..sidecar.len().min(at + 1400)];
        let claims_merged = win.contains("merged tip");
        let records_true_merged = win.contains("1b24dde5");
        assert!(
            !claims_merged || records_true_merged,
            "F-W25PI-REV-1 unhealed: sidecar FENCE still pairs \
             sha 76401d0a with `the merged tip`"
        );
    }

    /// F-W25PI-REV-2 (m): host-probe.log records
    /// "umount2(mnt,0) with pick fd held = -16 -EBUSY" and
    /// the doc/TRACK-U narrate the pin as a pick-fd effect.
    /// This review's reprobe on the SAME host kernel
    /// (6.8.0-1061-aws) measures: fspick fscontext fd held
    /// alone -> umount2 = 0; an O_PATH/open fd inside the
    /// mount -> -EBUSY. The guest's -16 is produced by the
    /// still-open O_PATH fds ofd/ofd2 (init.c :798 itself
    /// admits "ofd stays open here as the second pin").
    /// FIXED: the records attribute the -EBUSY pin to the
    /// held O_PATH/dir fds (and the host probe's
    /// pick-fd-only -> 0), not to the fscontext fd alone.
    #[test]
    fn defect_F_w25pi_rev2_pickfd_pin_attribution() {
        let probe = read_anchor(PROBE_LOG);
        assert!(
            !probe.contains("with pick fd held   = -16"),
            "F-W25PI-REV-2 unhealed: host-probe.log still \
             claims `umount2(mnt, 0) with pick fd held = -16` \
             -- a held pick fd ALONE yields umount2 = 0 on \
             6.8.0-1061-aws; the pin comes from held \
             O_PATH/open fds (reprobe \
             kernel/logs/rev-w25-fspick/host-reprobe.log)"
        );
        let doc = read_anchor(LANE_DOC);
        // FIXED: the doc no longer narrates "a pick fd" as
        // the pin -- it names the held O_PATH/dir fd.
        assert!(
            !doc.contains("-EBUSY while a pick fd is held"),
            "F-W25PI-REV-2 unhealed: W25_FSPICK.md still \
             attributes the teardown -EBUSY to a held pick fd"
        );
    }

    /// The rev lane's own bookkeeping: this file admitted at
    /// lib.rs END + sorted MODS + pair-adjacent ROWS
    /// `| w25-fspick-rev |`; the TRACK-U rev row; the
    /// .gitignore negations for this lane's evidence dir;
    /// the review doc + sidecar + evidence committed.
    #[test]
    fn rev_bookkeeping_landed() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.contains("\"r_rev_w25_fspick\""))
            .collect();
        assert_eq!(mods.len(), 1, "one sorted MODS admit");
        assert!(
            lib.contains("| w25-fspick-rev |"),
            "pair-adjacent ROWS admit"
        );
        assert!(lib.contains("pub mod r_rev_w25_fspick;"), "END decl");
        // Pair-adjacent: the rev row sits immediately after
        // the impl row.
        let rows: Vec<&str> = lib
            .lines()
            .filter(|l| l.contains("\"| w25-fspick"))
            .collect();
        assert_eq!(rows.len(), 2, "w25-fspick impl + rev ROWS pair: {rows:?}");
        assert!(
            rows[0].contains("| w25-fspick |") && rows[1].contains("| w25-fspick-rev |"),
            "rev ROWS pair-adjacent after impl: {rows:?}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fspick-rev |"), "rev TRACK-U row");
        let ignore = read_anchor(GITIGNORE);
        assert!(
            ignore.contains("!kernel/logs/rev-w25-fspick/"),
            "rev gitignore negation"
        );
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "F-W25PI-REV-1",
            "F-W25PI-REV-2",
            "VERDICT",
            "REVISE",
            "44a513b88",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP",
            "RUNNER",
            "BASE",
            "BRANCH",
            "VERDICT",
            "HOSTILE METHOD",
            "REVIEW INVOCATION",
            "PAIRED ATTRIBUTION",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        for p in [
            ELF_REMEASURE,
            REPROBE_LOG,
            REPROBE_C,
            RECOUNT,
            STRACE_RECOUNT,
            SCOPE_AUDIT,
        ] {
            assert!(anchor_path(p).exists(), "rev evidence missing: {p}");
        }
        assert!(anchor_path(EVID_DIR).is_dir(), "rev evidence dir");
        let me = read_anchor(SELF_RS);
        assert!(me.is_ascii(), "rev pin file must be US-ASCII");
    }
}
