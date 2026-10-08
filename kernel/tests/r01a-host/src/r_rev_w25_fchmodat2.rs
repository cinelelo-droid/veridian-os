//! Lane `rev-w25-fchmodat2`: the hostile independent review
//! of the w25-fchmodat2 merge `cefc5ce29` ("merge
//! feat/w25-fchmodat2 into wave1/integration (chronological
//! union; healed dedup damage in linux_leg grafts cs/hs)",
//! parents `af1ce624a` + `dada58693`, merge-base
//! `460aa7232a`, lane tip `dada58693`). Review doc
//! docs/tracku/reviews/w25-fchmodat2.md; sidecar
//! kernel/logs/solo-integration/rev-w25-fchmodat2.cmd.txt;
//! evidence kernel/logs/rev-w25-fchmodat2/.
//!
//! Re-derivations (all verified independently, none trusted):
//! FOUR-way FEATURED union ELF rebuild (verbatim RUSTFLAGS
//! recipe, featured w22-virtio-console, per-tree isolated
//! target dirs) -> lane base `460aa7232a` sha256 `9391fc60..`
//! 191 PT_LOAD (162+18+11) demand 210 (recorded BASELINE
//! byte-exact); lane tip `dada58693` sha256 `3f1684fb..` 192
//! PT_LOAD (162+18+12) demand 211 (recorded GRAFTED
//! byte-exact); merge parent `af1ce624a` DOES NOT COMPILE
//! (vmm_smoke unclosed delimiter -- the disclosed union-
//! resolver dedup damage on linux_leg.rs); MERGED TIP
//! `cefc5ce29` sha256 `8f7cfa44..` 192 PT_LOAD (162+18+12)
//! demand 211 -> armed 3840..4096 (256 slots) HELD +45.
//! Committed carrier 119,655 lines: all 40 `w25f2` marks
//! singleton ok=1, `w25f2 done:` :119643 strictly after
//! `w25rs done:` :119642, ledger fa=28 lg=2 ch=3 ==
//! independent dry-run.strace door tally (syscall_0x1c4 x32
//! = 28 parent wrapper + 4 child direct; fchmodat( x2 = lg;
//! fork() x3 = ch). Host re-probe with THIS review's own
//! probes (host-reprobe.c + host-reprobe-priv.c, no lane
//! code) reproduces every verdict: flag grammar -EINVAL
//! before the walk on five illegal bits AND on a missing
//! path, link taxonomy follow-chmod-target vs -EOPNOTSUPP
//! (linked + dangling + procfs magic), fd grammar
//! -ENOTDIR/-EBADF/-EFAULT, EMPTY_PATH chmods the fd inode,
//! AT_FDCWD+""+EMPTY chmods the CALLER'S CWD INODE (boxed
//! children in sacrificial dirs -- the box-killer leg), "."
//! +EMPTY variant, legacy nr 268 drops a stuffed r10 junk
//! flag (chmod target through the link), tmpfs-remount-ro
//! -EROFS, setuid-child -EPERM (errno 1, not EACCES -13 --
//! the lane's correction verified). Pack determinism
//! byte-exact (cpio 1c9a2b11.., init 9d6255f9..); impl pins
//! 8/8 green on the merged tip; abi-freeze PASS; zero
//! kernel/src/shared/libveridian/pm bytes; US-ASCII clean on
//! every authored surface; firstness verified (zero
//! fchmodat2 call-sites in the corpus outside lane files).
//!
//! linux_leg.rs heal VERIFIED: the cs/hs/f2 graft regions on
//! the merged tree are byte-identical to their owning lane
//! tips (W25CS_CTRS@15281, W25HS_CTRS@15314, W25F2_CTRS@
//! 15339; arm calls @21835-21837 + @29238-29240; done prints
//! @33450 rs < @33465 cs < @33488 hs < @33500 f2).
//!
//! Findings: F-W25F2-REV-1..2 -- 1C/0M/1m/0nn.
//!   F-1 (C) MERGED-TIP COMPILE BREAK: `init/src/loader.rs`
//!     :2837-2843 carries raw unresolved diff3 markers
//!     (`<<<<<<< HEAD` / `||||||| 460aa7232` / `=======` /
//!     `>>>>>>> origin/feat/w25-fchmodat2`) wrapping the two
//!     `limit: 4096, // Re-aim ...` comment variants the
//!     union resolver could not pick between. The markers
//!     are BORN IN THIS MERGE -- loader.rs is clean on both
//!     parents AND the merge-base. `cargo check -p init`
//!     fails on the merged tip (conflict-marker hard error);
//!     the heal fixed linux_leg.rs but the same resolver
//!     pass shipped the loader conflict verbatim. No gate
//!     caught it: the pin suite is host-side, `cargo check
//!     -p vmm_smoke` skips the init crate, abi-freeze
//!     compares manifest text. Heal = resolve to the unioned
//!     comment (or one side) with zero marker lines.
//!   F-2 (m) PIN MARKER-BLINDNESS: impl pin `stage_span_held`
//!     (and the bookkeeping class) green on the merged tip
//!     even though its needled file does not compile --
//!     needle-presence assertions cannot see that "limit:
//!     4096" sits INSIDE conflict markers. Heal = a marker-
//!     absence guard (no `^<<<<<<<`/`^=======`/`^>>>>>>>`/
//!     `^|||||||` lines in loader.rs and the touched .rs
//!     files) added to the lane's bookkeeping pin.
//!
//! One expected-red `defect_*` pin per F-1..2 asserts the
//! FIXED state; the rest of the file re-pins the verified
//! evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fchmodat2.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-fchmodat2-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-fchmodat2-uart.h";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FCHMODAT2.md";
    const IMPL_RS: &str = "kernel/tests/r01a-host/src/r_w25_fchmodat2.rs";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-fchmodat2.cmd.txt";
    const CARRIER_LOG: &str = "kernel/logs/w25-fchmodat2/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-fchmodat2/host-probe.log";
    const DRY_STRACE: &str = "kernel/logs/w25-fchmodat2/dry-run.strace";
    const GITIGNORE: &str = ".gitignore";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fchmodat2.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fchmodat2.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-w25-fchmodat2";
    const ELF_4WAY: &str = "kernel/logs/rev-w25-fchmodat2/elf-remeasure-4way.txt";
    const REPROBE_LOG: &str = "kernel/logs/rev-w25-fchmodat2/host-reprobe.log";
    const MARKER_EVID: &str = "kernel/logs/rev-w25-fchmodat2/merge-marker-evidence.txt";
    const HEAL_VERIFY: &str = "kernel/logs/rev-w25-fchmodat2/heal-verify.txt";
    const RECOUNT: &str = "kernel/logs/rev-w25-fchmodat2/carrier-recount.txt";
    const SCOPE_AUDIT: &str = "kernel/logs/rev-w25-fchmodat2/scope-audit.txt";

    /// The 40 stage names in W25F2_STAGES / wire order.
    const STAGES: [&str; 40] = [
        "ini", "gpd", "msk", "mnt", "dmd", "fcr", "apl", "avf", "dfd", "dvf", "ndf", "bad", "abs",
        "f10", "f20", "f40", "f1k", "slf", "sfl", "sfv", "snf", "chn", "cfw", "cfv", "dng", "dnf",
        "emp", "epf", "epv", "eno", "nul", "dot", "prm", "lgc", "lgv", "rom", "cld", "cnt", "all",
        "all+",
    ];

    /// Occurrences of `needle` in `hay`.
    fn find(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Parse `key=value` where the needle rides a leading space.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse `key=value` from a clause window (pkeys rev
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

    /// The merge identity and the frozen window: merge
    /// `cefc5ce29` = parents `af1ce624a` + `dada58693` over
    /// base `460aa7232a` (recorded in the evidence files);
    /// every lane surface committed; the armed radix-12 span
    /// re-parsed live (base 3840 limit 4096 = 256 slots,
    /// domain_stack_pages = 18).
    #[test]
    fn merge_identity_and_window() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "domain_stack_pages",
            "\"vmm_smoke.elf\"",
            "Re-aim (w25-fchmodat2",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        for p in [
            INIT_C,
            UART_H,
            "tools/linux-guest/pack-w25-fchmodat2-initramfs.sh",
            LANE_DOC,
            IMPL_SIDECAR,
            CARRIER_LOG,
            PROBE_LOG,
            DRY_STRACE,
            "kernel/logs/w25-fchmodat2/dry-run.out",
            "kernel/logs/w25-fchmodat2/elf-measure.txt",
        ] {
            assert!(anchor_path(p).exists(), "committed lane file missing: {p}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fchmodat2 |"), "impl TRACK-U row");
        assert!(
            tracker.contains("w25-fchmodat2: first fchmodat2 surface"),
            "TRACK-U row summary"
        );
        // The merge identity recorded in this lane's evidence.
        let scope = read_anchor(SCOPE_AUDIT);
        for needle in ["cefc5ce29", "af1ce624a", "dada58693", "460aa7232a"] {
            assert!(scope.contains(needle), "scope-audit missing {needle}");
        }
        // The armed radix-12 window parsed live out of the
        // merged tree: base 3840, limit 4096 = 256 slots.
        let elf_pos = loader.find("elf_name: \"vmm_smoke.elf\"").unwrap();
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail.find("stage_span: SlotSpan {").unwrap();
        let span = &spec_tail[span_pos..span_pos + 400];
        let base = parse_field(span, "base: ");
        let limit = parse_field(span, "limit: ");
        assert_eq!((base, limit), (3840, 4096), "armed span is 3840..4096");
        let arm = loader
            .find("if spec.elf_name == \"vmm_smoke.elf\"")
            .expect("vmm_smoke stack arm");
        let arm_tail = &loader[arm..arm + 120];
        let stack: u64 = arm_tail
            .split('{')
            .nth(1)
            .and_then(|t| t.split('\n').nth(1))
            .and_then(|t| t.trim().parse().ok())
            .expect("stack arm value");
        assert_eq!(stack, 18, "armed domain_stack_pages");
    }

    /// The four-way FEATURED union ELF re-measure this review
    /// rebuilt on isolated target dirs: lane base sha
    /// `9391fc60..` 191 PT_LOAD demand 210 (recorded BASELINE
    /// byte-exact), lane tip sha `3f1684fb..` 192/211
    /// (recorded GRAFTED byte-exact), merge parent
    /// `af1ce624a` DOES NOT COMPILE (the dedup damage), merged
    /// tip sha `8f7cfa44..` 192 (162+18+12) demand 211 -> the
    /// 3840..4096 (256-slot) band HELD with +45 headroom.
    #[test]
    fn union_elf_4way_measured() {
        let remeasure = read_anchor(ELF_4WAY);
        for needle in [
            "9391fc604c3e774a433ad9fbb59d52c6193324355ec33a47d969b7dbf4361fb5",
            "3f1684fb789ef40e3466c3b3808e7842fa722acbb3b8752d64a37c5f50c399d7",
            "8f7cfa44d605aaf7dbf13d5a0d94d462290bfbdb23d49d9719d5bbf646f8b2ac",
            "191 PT_LOAD",
            "192 PT_LOAD",
            "demand 210",
            "demand 211",
            "162+18+11",
            "162+18+12",
            "DOES NOT COMPILE",
            "HELD",
        ] {
            assert!(remeasure.contains(needle), "elf-remeasure missing {needle}");
        }
        // The merged-tip demand fits the armed band.
        const MERGED_DEMAND: u64 = 211;
        assert!(
            3_840 + MERGED_DEMAND <= 4_096,
            "merged-tip demand {MERGED_DEMAND} fits 3840..4096"
        );
        // The lane's own elf-measure.txt recorded the two
        // claims this review reproduced byte-exact.
        let lane_measure = read_anchor("kernel/logs/w25-fchmodat2/elf-measure.txt");
        for needle in ["9391fc60", "3f1684fb"] {
            assert!(
                lane_measure.contains(needle),
                "lane elf-measure missing recorded sha {needle}"
            );
        }
    }

    /// The committed carrier wire re-counted: 119,655 lines;
    /// every `w25f2` stage mark exactly once with ok=1; the
    /// cnt ledger fa=28 lg=2 ch=3; `w25f2 done:` :119643
    /// strictly after `w25rs done:` :119642 (merged-tree
    /// ordering -- f2 grafted last); zero `w25f2 fail` and
    /// zero ok=0 marks; terminal SYS_PROCESS_EXIT.
    #[test]
    fn carrier_wire_verified() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 119_655, "carrier log line count");
        for stage in STAGES {
            let needle = format!("w25f2 {stage} ");
            assert_eq!(
                find(&log, &needle),
                1,
                "carrier log mark {needle} not a singleton"
            );
            let line = log.lines().find(|l| l.contains(&needle)).unwrap_or("");
            assert!(line.contains(" ok=1"), "mark {stage} not ok=1: {line}");
        }
        let cnt = log.lines().find(|l| l.contains("w25f2 cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " fa="), 28, "cnt fa=");
        assert_eq!(field(cnt, " lg="), 2, "cnt lg=");
        assert_eq!(field(cnt, " ch="), 3, "cnt ch=");
        assert_eq!(find(&log, "w25f2 fail"), 0, "no w25f2 fail lines");
        // ` ok=0` occurs on OTHER lanes' census done-lines in
        // this shared boot log (w14/w25fp/w25fm) -- only the
        // w25f2 marks themselves must carry no ok=0.
        let w25f2_ok0 = log
            .lines()
            .filter(|l| l.contains("w25f2 ") && l.contains(" ok=0"))
            .count();
        assert_eq!(w25f2_ok0, 0, "no w25f2 ok=0 marks");
        let lines: Vec<&str> = log.lines().collect();
        let n = lines.len();
        let rs = lines.iter().position(|l| l.contains("w25rs done:"));
        let f2 = lines.iter().position(|l| l.contains("w25f2 done:"));
        match (rs, f2) {
            (Some(r), Some(f)) => {
                assert!(r < f, "w25rs done: must precede w25f2 done:");
                assert!(f > n - 16, "w25f2 done: at the wire tail");
            }
            _ => panic!("done lines missing"),
        }
        // The census echo counts every stage once.
        let done = lines[f2.unwrap()];
        for stage in STAGES {
            assert!(
                done.contains(&format!("{stage}=1")),
                "w25f2 done: missing {stage}=1"
            );
        }
        assert!(
            lines[n - 1].contains("teardown via SYS_PROCESS_EXIT"),
            "terminal marker missing"
        );
    }

    /// The strace ledger re-tallied door-for-door: 32
    /// `syscall_0x1c4` (28 parent fa2-wrapper calls + 4 child
    /// direct) + 2 `fchmodat(` (the lg door) + 3 `fork()` (the
    /// ch door) -- the cnt mark's fa=28 lg=2 ch=3 counts door
    /// usage and matches.
    #[test]
    fn strace_ledger_honest() {
        let strace = read_anchor(DRY_STRACE);
        assert_eq!(
            find(&strace, "syscall_0x1c4"),
            32,
            "32 fchmodat2 raw syscalls"
        );
        assert_eq!(find(&strace, "fchmodat("), 2, "2 legacy fchmodat doors");
        assert_eq!(find(&strace, "fork()"), 3, "3 boxed children");
        assert!(strace.contains("unshare"), "dry-run envelope narrated");
        let cnt = read_anchor(CARRIER_LOG);
        let cnt_line = cnt.lines().find(|l| l.contains("w25f2 cnt ")).unwrap_or("");
        assert_eq!(field(cnt_line, " fa="), 28, "wrapper-only count");
    }

    /// The host re-probe with this review's OWN code
    /// (host-reprobe.c libc-syscall probe + host-reprobe-priv.c
    /// boxed legs; the lane's persona never ran on this host):
    /// every claimed verdict reproduced -- flag grammar,
    /// link taxonomy, fd grammar, EMPTY_PATH fd-inode and
    /// CWD-inode legs, legacy stuffed-r10 dishonest contract,
    /// procfs magic link, tmpfs-ro EROFS, setuid EPERM.
    #[test]
    fn host_reprobe_verified() {
        let out = read_anchor(REPROBE_LOG);
        for (leg, want) in [
            ("PROBE bas    rc=0", "plain fchmodat2 works"),
            ("PROBE f200   rc=-1 errno=22", "illegal bit EINVAL"),
            ("PROBE f10    rc=-1 errno=22", "0x10 EINVAL"),
            ("PROBE f40    rc=-1 errno=22", "0x40 EINVAL"),
            ("PROBE f1k    rc=-1 errno=22", "0x400 EINVAL"),
            ("PROBE f2k    rc=-1 errno=22", "0x800 EINVAL"),
            ("PROBE fbd    rc=-1 errno=22", "EINVAL before walk"),
            ("PROBE mis    rc=-1 errno=2", "missing flags=0 ENOENT"),
            ("PROBE sfl    rc=0", "follow chmods target"),
            ("PROBE snf    rc=-1 errno=95", "NOFOLLOW EOPNOTSUPP"),
            (
                "PROBE dnf    rc=-1 errno=95",
                "dangling NOFOLLOW EOPNOTSUPP",
            ),
            ("PROBE dng    rc=-1 errno=2", "dangling follow ENOENT"),
            ("PROBE ndf    rc=-1 errno=20", "filefd+rel ENOTDIR"),
            ("PROBE ebf    rc=-1 errno=9", "bad fd EBADF"),
            ("PROBE efl    rc=-1 errno=14", "bad ptr EFAULT"),
            ("PROBE epf    rc=0", "fd+EMPTY chmods fd inode"),
            ("PROBE epn    rc=-1 errno=2", "\"\" no EMPTY ENOENT"),
            ("PROBE lgc    rc=0", "legacy 268 ignores r10 junk"),
            ("PROBE prc    rc=-1 errno=95", "procfs magic EOPNOTSUPP"),
            ("PROBE rom      rc=-1 errno=30", "ro mount EROFS"),
            ("PROBE cld      rc=-1 errno=1", "nobody chmod EPERM"),
            (
                "PROBE abs    rc=-1 errno=1",
                "abs path walks (EPERM on proc)",
            ),
            ("PROBE dfd    rc=0", "dirfd+rel resolves"),
        ] {
            assert!(out.contains(leg), "reprobe missing {leg} ({want})");
        }
        // The mode mutations measured on the host side.
        for needle in [
            "PROBE basm   mode=600",
            "PROBE sflm   targ=640 lnk=777",
            "PROBE epfm   fdmode=601",
            "PROBE lgcm   targ=601",
            "PROBE epvm   cwd1=600",
            "PROBE dotm   cwd2=640",
            "PROBE dfdm   mode=602",
            "PROBE epv    wst=0",
            "PROBE dot    wst=0",
        ] {
            assert!(out.contains(needle), "reprobe missing {needle}");
        }
    }

    /// The disclosed linux_leg.rs heal verified byte-honest:
    /// all three grafts (cs, hs, f2) present on the merged
    /// tree with their full tails -- the cs arm intact, the
    /// hs `[vmm_smoke]` prefix + `\n` prints restored, the f2
    /// done print strictly after w25rs's. And recorded that
    /// the P1 damage had left vmm_smoke uncompilable.
    #[test]
    fn grafts_healed_on_merged_tree() {
        let leg = read_anchor(LEG_RS);
        for needle in ["W25CS_CTRS", "W25HS_CTRS", "W25F2_CTRS", "w25f2_arm"] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
        // The f2 done print carries every stage = 1 slot.
        assert!(leg.contains("w25f2 done"), "f2 done print grafted");
        let verify = read_anchor(HEAL_VERIFY);
        for needle in [
            "byte-identical",
            "HEAL VERIFIED",
            "INCOMPLETE",
            "unclosed delimiter",
        ] {
            assert!(verify.contains(needle), "heal-verify missing {needle}");
        }
    }

    /// Scope + bookkeeping: the merge delta touches only lane
    /// surfaces (zero kernel/src/shared/libveridian/pm bytes),
    /// US-ASCII clean on authored surfaces, rustfmt clean on
    /// the impl pin, .gitignore negations, TRACK-U + lib.rs
    /// admits, pack determinism byte-exact.
    #[test]
    fn scope_and_bookkeeping_verified() {
        let audit = read_anchor(SCOPE_AUDIT);
        for needle in [
            "zero kernel/src",
            "US-ASCII",
            "rustfmt",
            "byte-exact",
            "TRACK-U",
            "lib.rs",
            ".gitignore",
            "460aa7232a",
        ] {
            assert!(audit.contains(needle), "scope-audit missing {needle}");
        }
        let ignore = read_anchor(GITIGNORE);
        assert!(
            ignore.contains("!kernel/logs/w25-fchmodat2/**/*.log"),
            "gitignore log negation"
        );
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_fchmodat2\""), "lib.rs MODS admit");
        assert!(lib.contains("pub mod r_w25_fchmodat2;"), "lib.rs END decl");
        assert!(
            lib.contains("\"r_rev_w25_fchmodat2\""),
            "lib.rs MODS admit (rev)"
        );
        // This lane's own surfaces committed.
        for p in [REVIEW_DOC, SIDECAR, ELF_4WAY, REPROBE_LOG, MARKER_EVID] {
            assert!(anchor_path(p).exists(), "rev deliverable missing: {p}");
        }
        assert!(anchor_path(EVID_DIR).is_dir(), "rev evidence dir");
        // This file is US-ASCII clean.
        let me = read_anchor(SELF_RS);
        assert!(me.is_ascii(), "rev pin file must be US-ASCII");
    }

    /// The pack + persona machinery re-run by this review:
    /// cpio sha256 `1c9a2b11..` byte-exact on rerun, init
    /// sha256 `9d6255f9..` byte-exact vs the sidecar, gcc
    /// rc=0 ambient warnings only. The impl sidecar's own
    /// recorded tails carry the same literals.
    #[test]
    fn pack_determinism_verified() {
        let sidecar = read_anchor(IMPL_SIDECAR);
        for needle in [
            "1c9a2b1105d15916d1d23f3f69e8e979bb41e0ca01fa8f2507fd742f3f7a6a34",
            "9d6255f9877df67c37971887f82b774a1bc1c356c2f11c07b8b0a560fc036348",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let audit = read_anchor(SCOPE_AUDIT);
        assert!(
            audit.contains("1c9a2b1105d15916d1d23f3f69e8e979bb41e0ca01fa8f2507fd742f3f7a6a34"),
            "this review's pack rerun must record the same cpio sha"
        );
    }

    /// Firstness re-verified: the corpus carries zero
    /// fchmodat2 call-sites outside the lane's own files; the
    /// door surfaces only in the persona, its uart header,
    /// the census graft, and the pins/docs that narrate it.
    #[test]
    fn firstness_held() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("Never called anywhere in the corpus"),
            "TRACK-U row records firstness"
        );
        let audit = read_anchor(SCOPE_AUDIT);
        assert!(
            audit.contains("zero fchmodat2 call-sites"),
            "scope-audit records the call-site census"
        );
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25F2-REV-1 (C): the merged tip carries raw
    /// unresolved diff3 conflict markers in
    /// `init/src/loader.rs` :2837-2843 (`<<<<<<< HEAD`,
    /// `||||||| 460aa7232`, `=======`, `>>>>>>>
    /// origin/feat/w25-fchmodat2`) around the two `limit:
    /// 4096, // Re-aim ...` comment variants. Born in this
    /// merge -- the file is clean on both parents and the
    /// base. `cargo check -p init` FAILS on the merged tip.
    /// FIXED: loader.rs contains zero marker lines (the
    /// conflict resolved to one unioned comment) and the
    /// init crate compiles again.
    #[test]
    fn defect_F_w25f2_rev1_loader_diff3_markers() {
        let loader = read_anchor(LOADER_RS);
        for marker in ["<<<<<<<", "=======", ">>>>>>>", "|||||||"] {
            let stray = loader
                .lines()
                .enumerate()
                .filter(|(_, l)| {
                    l.starts_with(marker) || (marker == "=======" && l.starts_with("======="))
                })
                .map(|(i, _)| i + 1)
                .collect::<Vec<_>>();
            assert!(
                stray.is_empty(),
                "F-W25F2-REV-1 unhealed: init/src/loader.rs still \
                 carries unresolved conflict marker {marker:?} at \
                 line(s) {stray:?} -- the merged tip does not \
                 compile (`cargo check -p init` fails)"
            );
        }
    }

    /// F-W25F2-REV-2 (m): the impl pin class is marker-blind
    /// -- `stage_span_held` asserted "limit: 4096" present and
    /// stayed green while the needled file sat inside
    /// unresolved conflict markers (and could not compile).
    /// FIXED: the lane's bookkeeping pin (or this class
    /// pin's own text) carries an explicit stray-marker
    /// guard -- an assertion that the touched source files
    /// contain zero `^<<<<<<<`/`^=======`/`^>>>>>>>`/
    /// `^|||||||` lines.
    #[test]
    fn defect_F_w25f2_rev2_pin_marker_blindness() {
        let pin = read_anchor(IMPL_RS);
        assert!(
            pin.contains("<<<<<<<") || pin.contains(">>>>>>>"),
            "F-W25F2-REV-2 unhealed: r_w25_fchmodat2.rs still \
             carries no conflict-marker guard -- the pin suite \
             stays green on a merged tip whose pinned file \
             does not compile"
        );
    }

    /// The rev lane's own bookkeeping: this file admitted at
    /// lib.rs END + sorted MODS + pair-adjacent ROWS
    /// `| w25-fchmodat2-rev |`; the TRACK-U rev row; the
    /// .gitignore negations for this lane's evidence dir;
    /// the review doc + sidecar + evidence committed.
    #[test]
    fn rev_bookkeeping_landed() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.contains("\"r_rev_w25_fchmodat2\""))
            .collect();
        assert_eq!(mods.len(), 1, "one sorted MODS admit");
        assert!(lib.contains("| w25-fchmodat2-rev |"), "sorted ROWS admit");
        assert!(lib.contains("pub mod r_rev_w25_fchmodat2;"), "END decl");
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fchmodat2-rev |"), "rev TRACK-U row");
        let ignore = read_anchor(GITIGNORE);
        assert!(
            ignore.contains("!kernel/logs/rev-w25-fchmodat2/"),
            "rev gitignore negation"
        );
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "F-W25F2-REV-1",
            "F-W25F2-REV-2",
            "VERDICT",
            "REVISE",
            "cefc5ce29",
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
    }
}
