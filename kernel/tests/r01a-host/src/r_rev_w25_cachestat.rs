//! Lane `rev-w25-cachestat`: the hostile independent review
//! of the w25-cachestat merge `2bec7de0e` ("Merge
//! remote-tracking branch 'origin/feat/w25-cachestat' into
//! wave1/integration", parents `460aa7232` + `b03a45dc3`,
//! merge-base `6d879ecec`). Review doc
//! docs/tracku/reviews/w25-cachestat.md; sidecar
//! kernel/logs/solo-integration/rev-w25-cachestat.cmd.txt;
//! evidence kernel/logs/rev-w25-cachestat/.
//!
//! Re-derivations (all verified independently, none trusted):
//! merge identity + parents + merge-base; impl pin file
//! 8/8 GREEN at the merged tip; committed carrier re-counted
//! (120,450 lines, 37 `w25cs` stage marks singleton ok=1,
//! `w25cs cnt` ledger cs=37 wr=10 rd=4 mm=3 ch=1, `w25cs
//! done:` :120441 strictly after `w25rs done:` :120440,
//! FEATURED w22 gate line, terminal marker, zero `w25cs
//! fail`, zero `w25cs` ok=0); FEATURED ELF re-measure BOTH
//! ways byte-exact (BASELINE merge^1 sha256 `9391fc60..` ==
//! recorded, GRAFTED merged tree sha256 `1ed43aca..` ==
//! recorded; 191 elf_pages = 162+18+11 each; LOAD2 +160B /
//! LOAD3 +48B inside-page deltas verbatim); independent host
//! re-probe (this lane's own raw-syscall-451 program, not
//! the lane's) reproduces every required verdict on
//! 6.8.0-1061-aws; census graft recounted ([AtomicU8;42] +
//! exactly-147B 37-name blob + w25cs_arm bare-called x2 +
//! w25qc_dec_field ledger reuse + all+ dodge); committed
//! bzImage kallsyms exact-symbol counts; firstness (virgin
//! surface at merge-base); zero kernel/src/shared/
//! libveridian/pm bytes in the merge; pre-heal E0062
//! duplicate `limit: 4096` at 6479fc38a real and healed;
//! armed span 3840..4096 re-parsed live (demand 210 <= 256).
//!
//! Findings: F-W25CS-REV-1..4 -- 0C/0M/3m/1nn.
//!   F-1 (m) host-probe.log:89-91 + sidecar DISCLOSURE 5
//!     record memfd_secret -1/ENOSYS "on this host"
//!     (secretmem_enable=0) -- FALSIFIED: memfd_secret(0)
//!     returns a valid fd on this box (6.8.0-1061-aws), bare
//!     AND under the lane's own unshare envelope; cachestat
//!     on it answers rc=0 zeros. The guest wire `sec rc=0
//!     c=0` is unaffected (the guest door exists).
//!   F-2 (m) fabricated wire field: sidecar :84 and
//!     host-probe.log:241 narrate "frk d=3" -- the wire's
//!     frk mark is `w25cs frk cp=374 rc=0 c=3 wst=0 ok=1`
//!     with NO `d=` field at all (frk never prints dirty).
//!     Genuine dirty legs: wr4/rd4/dn4/mmw d=4.
//!   F-3 (m) sidecar CARRIER PROOF "guest iterates twice ->
//!     each appears 2x" -- falsified: every mark is a
//!     singleton (one boot; cmd.txt `iteration=1 of 1`;
//!     census all =1s).
//!   F-4 (nn) denial-record filename mislabel on two
//!     surfaces: sidecar GOAL EVIDENCE + host-probe.log:204
//!     name carrier-release.host-smp1-m768.log for the
//!     loader denial; the verbatim denial lives in
//!     carrier-denied-at-tip.log (:217), committed but
//!     omitted from GOAL EVIDENCE.
//!
//! One expected-red `defect_*` pin per F-1..4 asserts the
//! FIXED state; the rest of the file re-pins the verified
//! evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_cachestat.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-cachestat-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-cachestat-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-cachestat-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_CACHESTAT.md";
    const IMPL_RS: &str = "kernel/tests/r01a-host/src/r_w25_cachestat.rs";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-cachestat.cmd.txt";
    const CARRIER_LOG: &str = "kernel/logs/w25-cachestat/carrier-release.host-smp1-m768.log";
    const DENIED_LOG: &str = "kernel/logs/w25-cachestat/carrier-denied-at-tip.log";
    const PROBE_LOG: &str = "kernel/logs/w25-cachestat/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-cachestat/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-cachestat/dry-run.strace";
    const GITIGNORE: &str = ".gitignore";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-cachestat.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-cachestat.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-w25-cachestat";
    const MERGE_ID: &str = "kernel/logs/rev-w25-cachestat/merge-id.txt";
    const ELF_REMEASURE: &str = "kernel/logs/rev-w25-cachestat/elf-remeasure.txt";
    const REPROBE_C: &str = "kernel/logs/rev-w25-cachestat/host-reprobe.c";
    const REPROBE_OUT: &str = "kernel/logs/rev-w25-cachestat/host-reprobe.out";
    const REPROBE_ENV: &str = "kernel/logs/rev-w25-cachestat/host-reprobe-envelope.txt";
    const REPROBE_ENV_OUT: &str = "kernel/logs/rev-w25-cachestat/host-reprobe-envelope.out";
    const CARRIER_RECOUNT: &str = "kernel/logs/rev-w25-cachestat/carrier-recount.txt";
    const CENSUS_RECOUNT: &str = "kernel/logs/rev-w25-cachestat/census-recount.txt";
    const KALLSYMS: &str = "kernel/logs/rev-w25-cachestat/kallsyms.txt";
    const DRY_RECOUNT: &str = "kernel/logs/rev-w25-cachestat/dry-run-recount.txt";
    const SCOPE_TXT: &str = "kernel/logs/rev-w25-cachestat/scope.txt";
    const BOOKKEEPING: &str = "kernel/logs/rev-w25-cachestat/bookkeeping.txt";
    const IMPL_PINS: &str = "kernel/logs/rev-w25-cachestat/impl-pins.txt";
    const FINDINGS_TXT: &str = "kernel/logs/rev-w25-cachestat/findings.txt";

    /// The 37 stage names in wire order (== the packed blob).
    const STAGES: [&str; 37] = [
        "ini", "mnt", "opn", "dck", "flg", "nll", "nls", "bmp", "pmx", "pmr", "wr4", "ln1", "ln2",
        "of1", "of2", "oe1", "lw1", "lwr", "rd4", "dn4", "mmf", "mmw", "mfd", "sec", "pip", "dir",
        "nul", "skt", "prf", "bad", "opt", "own", "cln", "trn", "frk", "cnt", "all",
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

    /// Parse `key: value` inside a clause window (the pkeys rev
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

    /// The armed vmm_smoke stage_span, re-parsed live from the
    /// loader's mega-line (the integrator-frozen fence window).
    fn armed_span(loader: &str) -> (u64, u64) {
        let elf_pos = loader.find("elf_name: \"vmm_smoke.elf\"").unwrap();
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail.find("stage_span: SlotSpan {").unwrap();
        let span = &spec_tail[span_pos..span_pos + 400];
        (parse_field(span, "base: "), parse_field(span, "limit: "))
    }

    /// Merge identity + the frozen window: two-parent merge
    /// `2bec7de0e` = `460aa7232` + `b03a45dc3` over base
    /// `6d879ecec`, the lane's surfaces all committed, the
    /// armed radix-12 span re-parsed live (3840..4096 = 256
    /// slots), domain_stack_pages = 18.
    #[test]
    fn merge_identity_and_window() {
        let mid = read_anchor(MERGE_ID);
        for needle in [
            "2bec7de0e17f363be9d9e67531d7e6edbbe0acb5",
            "460aa7232a4dfbb1a5704bd5ae0e082d19545864",
            "b03a45dc3b316c80338cc4487bd7f90f8d06e436",
            "6d879ecec0466a2192283c6fc588aa2bcf928f06",
        ] {
            assert!(mid.contains(needle), "merge-id.txt missing {needle}");
        }
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "domain_stack_pages",
            "\"vmm_smoke.elf\"",
            "Re-aim (w25-cachestat",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        assert_eq!(
            find(&loader, "limit: 4096,"),
            1,
            "duplicate limit field regressed (pre-heal E0062; \
             clause prose mentions 'limit: 4096 verbatim' twice \
             and does not count)"
        );
        assert_eq!(armed_span(&loader), (3840, 4096), "armed span");
        // domain_stack_pages arm returns 18 for vmm_smoke.elf.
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
        for p in [
            INIT_C,
            UART_H,
            PACK_SH,
            LANE_DOC,
            IMPL_RS,
            IMPL_SIDECAR,
            CARRIER_LOG,
            DENIED_LOG,
            PROBE_LOG,
            DRY_RUN,
            DRY_STRACE,
        ] {
            assert!(anchor_path(p).exists(), "committed lane file missing: {p}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-cachestat |"),
            "impl TRACK-U row missing"
        );
    }

    /// FEATURED union ELF re-measure, rebuilt independently in
    /// isolated target dirs: BASELINE merge^1 sha256
    /// `9391fc60..` == recorded byte-exact; GRAFTED merged tree
    /// sha256 `1ed43aca..` == recorded byte-exact; both 191
    /// elf_pages = 162+18+11; LOAD2 0x11020->0x110c0 (+160B)
    /// and LOAD3 0xafb0->0xafe0 (+48B) inside-page growth; the
    /// demand 210 sits inside the armed 3840..4096 band.
    #[test]
    fn elf_remeasure_verified() {
        let remeasure = read_anchor(ELF_REMEASURE);
        for needle in [
            "9391fc604c3e774a433ad9fbb59d52c6193324355ec33a47d969b7dbf4361fb5",
            "1ed43acae26629301e65b779af61e5b978400a71ae330fdd768465a0a1c0598f",
            "162+18+11",
            "191",
            "0x11020",
            "0x110c0",
            "0xafb0",
            "0xafe0",
            "demand = 191 + 19 = 210",
            "delta = 0",
        ] {
            assert!(remeasure.contains(needle), "elf-remeasure missing {needle}");
        }
        let loader = read_anchor(LOADER_RS);
        let (base, limit) = armed_span(&loader);
        const MEASURED_DEMAND: u64 = 210;
        assert!(
            base + MEASURED_DEMAND <= limit,
            "armed span {base}..{limit} must stage demand {MEASURED_DEMAND}"
        );
    }

    /// The committed carrier wire re-counted verbatim: 120,450
    /// lines; every `w25cs <stage>` mark a singleton with ok=1;
    /// `w25cs all ` singleton; `w25cs cnt` ledger recounts to
    /// cs=37 wr=10 rd=4 mm=3 ch=1; `w25cs done:` strictly after
    /// `w25rs done:` at the tail; the done-line census carries
    /// all =1 stage fields and the same ledger; FEATURED gate
    /// present; terminal marker; zero fail / ok=0 on w25cs.
    #[test]
    fn carrier_wire_verified() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 120_450, "carrier log line count");
        for stage in STAGES {
            let needle = format!("w25cs {stage} ");
            assert_eq!(
                find(&log, &needle),
                1,
                "carrier log mark {needle} not a singleton"
            );
            let line = log.lines().find(|l| l.contains(&needle)).unwrap_or("");
            assert!(line.contains(" ok=1"), "mark {stage} not ok=1: {line}");
        }
        for needle in ["w25cs cnt ", "w25cs all ", "w25cs done:"] {
            assert_eq!(find(&log, needle), 1, "carrier log {needle} count");
        }
        let cnt = log.lines().find(|l| l.contains("w25cs cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " cs="), 37, "cnt cs=");
        assert_eq!(field(cnt, " wr="), 10, "cnt wr=");
        assert_eq!(field(cnt, " rd="), 4, "cnt rd=");
        assert_eq!(field(cnt, " mm="), 3, "cnt mm=");
        assert_eq!(field(cnt, " ch="), 1, "cnt ch=");
        assert!(
            log.contains("w22 virtio-console present"),
            "FEATURED carrier gate line missing"
        );
        let lines: Vec<&str> = log.lines().collect();
        let n = lines.len();
        let rs = lines.iter().position(|l| l.contains("w25rs done:"));
        let cs = lines.iter().position(|l| l.contains("w25cs done:"));
        match (rs, cs) {
            (Some(r), Some(c)) => {
                assert!(r < c, "w25rs done: must precede w25cs done:");
                assert!(c > n - 16, "w25cs done: at the wire tail");
            }
            _ => panic!("done lines missing"),
        }
        let done = lines[n - 10];
        assert!(done.contains("w25cs done:"), "done line at tail");
        for needle in ["cs=37", "wr=10", "rd=4", "mm=3", "ch=1"] {
            assert!(done.contains(needle), "done census missing {needle}");
        }
        for stage in STAGES {
            let kv = format!("{stage}=1");
            assert!(done.contains(&kv), "done census stage {kv} missing");
        }
        assert!(
            lines[n - 1].contains("teardown via SYS_PROCESS_EXIT"),
            "terminal marker missing"
        );
        assert_eq!(find(&log, "w25cs fail"), 0, "no w25cs fail lines");
        // The wire truth behind F-2: the frk mark carries c=3
        // and NO `d=` field; the dirty legs are wr4/rd4/dn4/mmw.
        let frk = log.lines().find(|l| l.contains("w25cs frk ")).unwrap_or("");
        assert!(frk.contains("c=3"), "frk mark c=3");
        assert!(!frk.contains(" d="), "frk mark has no d= field");
        for tag in ["wr4", "rd4", "dn4", "mmw"] {
            let l = log
                .lines()
                .find(|l| l.contains(&format!("w25cs {tag} ")))
                .unwrap_or("");
            assert!(l.contains(" d=4"), "{tag} wire d=4: {l}");
        }
        let sec = log.lines().find(|l| l.contains("w25cs sec ")).unwrap_or("");
        assert!(sec.contains("rc=0"), "guest secretmem door live: {sec}");
        // The verbatim loader denial lives in the denied log,
        // not the release wire (F-4 evidence).
        let denied = read_anchor(DENIED_LOG);
        assert!(
            denied.contains("staging demand 210 exceeds declared span"),
            "denied log loader verdict"
        );
        assert_eq!(
            find(&log, "denied"),
            0,
            "release log carries no denial text"
        );
    }

    /// The independent host re-probe (this review's own
    /// program, not the lane's) reproduces every required
    /// 6.8 verdict -- including the honest FAIL line for
    /// ambient-mount /proc/version (-EPERM quirk, resolved by
    /// the lane's envelope on a fresh procfs; /proc/self/stat
    /// -- the file the lane probed -- is rc=0 zeros bare).
    #[test]
    fn host_reprobe_verified() {
        let out = read_anchor(REPROBE_OUT);
        for needle in [
            "flags=1 -EINVAL",
            "flags=0x80000000 -EINVAL",
            "range NULL -EFAULT",
            "stat NULL -EFAULT",
            "stat crossing PROT_NONE -EFAULT",
            "stat on PROT_READ -EFAULT",
            "tmpfs write4: rc=0 c=4 d=0",
            "tmpfs HOST dirty==0",
            "len=1B -> c=1",
            "len=4097 -> c=2",
            "off=2p len0 -> c=2",
            "off=EOF -> c=0",
            "off=64p -> c=0",
            "len=(1G+1)p clamp -> c=4",
            "off=4096 len=~0 wrap -> c=0",
            "fadvise DONTNEED rc=0 tmpfs",
            "tmpfs DONTNEED keeps c=4",
            "memfd c=2",
            "secretmem fd rc=0 zeros",
            "pipe rd rc=0 zeros",
            "dir fd rc=0 zeros",
            "/dev/null fd rc=0 zeros",
            "AF_UNIX fd rc=0 zeros",
            "fd=-1 -EBADF",
            "O_PATH -EBADF",
            "O_WRONLY rc=0 c=4",
            "close+reopen c=4",
            "ftruncate 2p -> c=2",
            "ftruncate 0 -> c=0",
            "clone child same cache c=3",
            "ext4 write4: rc=0 c=4 d=4",
            "ext4 fsync d->0",
            "ext4 DONTNEED evicts c=0",
            "ext4 refault c=4",
        ] {
            assert!(out.contains(needle), "re-probe output missing {needle}");
        }
        let env = read_anchor(REPROBE_ENV_OUT);
        for needle in ["procfs: rc=0", "memfd_secret bare: 5"] {
            assert!(env.contains(needle), "envelope re-probe missing {needle}");
        }
        let env_note = read_anchor(REPROBE_ENV);
        assert!(
            env_note.contains("/proc/self/stat"),
            "envelope note names the lane's probed file"
        );
        // bzImage kallsyms re-derived: exact-symbol counts.
        let ks = read_anchor(KALLSYMS);
        for needle in [
            "__x64_sys_cachestat   x1",
            "sys_enter_cachestat   x1",
            "sys_exit_cachestat    x1",
            "filemap_cachestat     x1",
            "33,856,000",
        ] {
            assert!(ks.contains(needle), "kallsyms.txt missing {needle}");
        }
    }

    /// The census graft recounted: [AtomicU8;42], the packed
    /// stage blob re-measured to exactly 147 bytes over the 37
    /// wire names, `w25cs_arm` bare-called at exactly the two
    /// uart sites, the ledger decoded via the shared
    /// `w25qc_dec_field`, and the done print seated strictly
    /// after `w25rs done:`.
    #[test]
    fn census_graft_verified() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("static W25CS_CTRS: [AtomicU8; 42]"),
            "W25CS_CTRS [AtomicU8;42]"
        );
        let blob = "ini mnt opn dck flg nll nls bmp pmx pmr wr4 ln1 ln2 of1 of2 \
                    oe1 lw1 lwr rd4 dn4 mmf mmw mfd sec pip dir nul skt prf \
                    bad opt own cln trn frk cnt all";
        assert_eq!(blob.len(), 147, "stage blob byte count");
        assert_eq!(blob.split(' ').count(), 37, "stage name count");
        assert!(
            leg.contains("static W25CS_STAGES_B: [u8; 147]"),
            "W25CS_STAGES_B [u8;147]"
        );
        assert!(
            leg.contains(blob),
            "linux_leg carries the 147B stage blob verbatim"
        );
        assert_eq!(
            find(&leg, "w25cs_arm(uart.line"),
            2,
            "w25cs_arm bare-called at exactly 2 sites"
        );
        for needle in [
            "w25qc_dec_field(line, \" cs=\")",
            "w25qc_dec_field(line, \" wr=\")",
            "w25qc_dec_field(line, \" rd=\")",
            "w25qc_dec_field(line, \" mm=\")",
            "w25qc_dec_field(line, \" ch=\")",
        ] {
            assert!(leg.contains(needle), "ledger reuse missing {needle}");
        }
        let rs_done = leg.find("print(\"w25rs done:\")").expect("w25rs done");
        let cs_done = leg.find("print(\"w25cs done:\")").expect("w25cs done");
        assert!(rs_done < cs_done, "w25cs done: print after w25rs done:");
        // The `all+` continuation cannot alias the `all` slot:
        // the arm requires a trailing space after the name.
        assert!(
            leg.contains("rest.get(name.len()) == Some(&b' ')"),
            "all+ dodge (trailing-space check)"
        );
        let census = read_anchor(CENSUS_RECOUNT);
        for needle in ["147", "42", "= 2", "w25qc_dec_field"] {
            assert!(census.contains(needle), "census-recount missing {needle}");
        }
    }

    /// Scope + firstness: the merge touches zero
    /// kernel/src/shared/libveridian/pm bytes vs merge^1, and
    /// `cachestat` was a virgin surface at merge-base (the only
    /// cachestat-bearing sources now are the lane's own files).
    #[test]
    fn scope_and_firstness() {
        let scope = read_anchor(SCOPE_TXT);
        assert!(
            scope.contains("zero production-subtree bytes"),
            "scope.txt records the zero-byte subtree diff"
        );
        // Live firstness recount on this tree: the only
        // cachestat-bearing files under tools/vmm_smoke are the
        // lane's own; under this crate, the impl pin + this
        // review pin.
        for (dir, expect) in [
            ("tools/linux-guest/src", 2usize), // init.c + uart.h
            ("vmm_smoke/src", 1usize),         // linux_leg.rs only
        ] {
            let mut hits = 0usize;
            for e in std::fs::read_dir(anchor_path(dir)).unwrap() {
                let p = e.unwrap().path();
                if p.extension().map(|x| x == "rs" || x == "c" || x == "h") != Some(true) {
                    continue;
                }
                if let Ok(t) = std::fs::read_to_string(&p) {
                    if t.contains("cachestat") {
                        hits += 1;
                    }
                }
            }
            assert_eq!(hits, expect, "cachestat-bearing files in {dir}");
        }
    }

    /// Impl bookkeeping lands: TRACK-U row, sorted MODS +
    /// sorted ROWS + END decl (corr-mre then cachestat order),
    /// .gitignore +2 negations, sidecar + doc present.
    #[test]
    fn bookkeeping_landed() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-cachestat |"), "impl row");
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_w25_cachestat;"),
            "impl MODS admit sorted"
        );
        assert!(
            successor_admits("| w25-cachestat |"),
            "impl ROWS admit sorted"
        );
        assert!(lib.contains("pub mod r_w25_cachestat;"), "impl END decl");
        // END decl order: r_corr_w25_process_mrelease decl then
        // r_w25_cachestat decl, both at file END.
        let corr = lib.find("pub mod r_corr_w25_process_mrelease;");
        let cs = lib.find("pub mod r_w25_cachestat;");
        match (corr, cs) {
            (Some(m), Some(c)) => {
                assert!(m < c, "END decl order: corr-mre before cachestat");
            }
            _ => panic!("END decls missing"),
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-cachestat/**/*.log",
            "!kernel/logs/w25-cachestat/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // impl pins green at the merged tip (run tail recorded).
        let pins = read_anchor(IMPL_PINS);
        assert!(pins.contains("8 passed; 0 failed"), "impl pins 8/8 green");
    }

    /// This lane's own bookkeeping: review doc, pin file,
    /// sidecar, evidence dir (all US-ASCII), TRACK-U rev row,
    /// .gitignore +2 negations, sorted MODS + pair-adjacent
    /// ROWS + END decl admits.
    #[test]
    fn rev_bookkeeping() {
        for f in [
            REVIEW_DOC,
            SELF_RS,
            SIDECAR,
            MERGE_ID,
            ELF_REMEASURE,
            REPROBE_C,
            REPROBE_OUT,
            REPROBE_ENV,
            REPROBE_ENV_OUT,
            CARRIER_RECOUNT,
            CENSUS_RECOUNT,
            KALLSYMS,
            DRY_RECOUNT,
            SCOPE_TXT,
            BOOKKEEPING,
            IMPL_PINS,
            FINDINGS_TXT,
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
            "0C/0M/3m/1nn",
            "F-W25CS-REV-1",
            "F-W25CS-REV-2",
            "F-W25CS-REV-3",
            "F-W25CS-REV-4",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-cachestat-rev |"),
            "rev TRACK-U row missing"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-cachestat/**/*.log",
            "!kernel/logs/rev-w25-cachestat/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(
            successor_admits("pub mod r_rev_w25_cachestat;"),
            "MODS admit missing"
        );
        assert!(
            successor_admits("| w25-cachestat-rev |"),
            "ROWS admit missing"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("pub mod r_rev_w25_cachestat;"),
            "END decl missing"
        );
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25CS-REV-1 (m): host-probe.log:89-91 + sidecar
    /// DISCLOSURE 5 record `memfd_secret` as returning
    /// -1/ENOSYS "on this host"/"on this box" -- falsified:
    /// this review's re-probe returns a valid fd on
    /// 6.8.0-1061-aws (bare AND under the lane's unshare
    /// envelope) and cachestat on it answers rc=0 zeros.
    /// FIXED: neither surface attributes a -ENOSYS/unavailable
    /// verdict to THIS host (the persona's both-family binding
    /// is honest and may stay).
    #[test]
    fn defect_F_w25cs_rev1_secretmem_host_record() {
        let probe = read_anchor(PROBE_LOG);
        for falsified in [
            "memfd_secret on this host returned -1/ENOSYS",
            "secretmem_enable=0",
            "rc=-38 when unavailable",
        ] {
            assert!(
                !probe.contains(falsified),
                "F-W25CS-REV-1 unhealed: host-probe.log still \
                 claims '{falsified}'"
            );
        }
        let sc = read_anchor(IMPL_SIDECAR);
        for falsified in [
            "memfd_secret returns -ENOSYS on this box",
            "secretmem disabled at boot",
        ] {
            assert!(
                !sc.contains(falsified),
                "F-W25CS-REV-1 unhealed: sidecar still claims \
                 '{falsified}'"
            );
        }
    }

    /// F-W25CS-REV-2 (m): sidecar CARRIER PROOF and
    /// host-probe.log narrate "frk d=3" -- the wire's frk mark
    /// (`w25cs frk cp=374 rc=0 c=3 wst=0 ok=1`) carries NO `d=`
    /// field; the value is invented from wr4's shape.
    /// FIXED: no record surface attributes a `d=` value to the
    /// frk mark while the wire's frk line lacks the field.
    #[test]
    fn defect_F_w25cs_rev2_frk_dirty_fabricated() {
        let log = read_anchor(CARRIER_LOG);
        let frk = log.lines().find(|l| l.contains("w25cs frk ")).unwrap_or("");
        let wire_has_d = frk.contains(" d=");
        for (name, s) in [
            ("impl sidecar", read_anchor(IMPL_SIDECAR)),
            ("host-probe.log", read_anchor(PROBE_LOG)),
        ] {
            assert!(
                wire_has_d || !s.contains("frk d="),
                "F-W25CS-REV-2 unhealed: {name} attributes a d= \
                 value to frk that the wire does not carry"
            );
            assert!(
                !s.contains("frk d=3"),
                "F-W25CS-REV-2 unhealed: {name} still carries \
                 the fabricated 'frk d=3'"
            );
        }
    }

    /// F-W25CS-REV-3 (m): sidecar CARRIER PROOF claims "guest
    /// iterates twice -> each appears 2x" -- falsified: every
    /// mark is a singleton on the single-boot wire (cmd.txt
    /// `iteration=1 of 1`; census all =1s).
    /// FIXED: the sidecar no longer claims a 2x/iterates-twice
    /// wire multiplicity.
    #[test]
    fn defect_F_w25cs_rev3_mark_multiplicity_2x() {
        let sc = read_anchor(IMPL_SIDECAR);
        for falsified in ["appears 2x", "iterates twice"] {
            assert!(
                !sc.contains(falsified),
                "F-W25CS-REV-3 unhealed: sidecar still claims \
                 '{falsified}'"
            );
        }
    }

    /// F-W25CS-REV-4 (nn): the denial record is mislabeled on
    /// two surfaces -- sidecar GOAL EVIDENCE and
    /// host-probe.log cite carrier-release.host-smp1-m768.log
    /// for the loader's verbatim denial, which lives in
    /// carrier-denied-at-tip.log (omitted from GOAL EVIDENCE).
    /// FIXED: the release log is no longer labeled the denial
    /// record on either surface, AND the denied log is named
    /// in the sidecar's evidence list.
    #[test]
    fn defect_F_w25cs_rev4_denial_record_mislabel() {
        let sc = read_anchor(IMPL_SIDECAR);
        assert!(
            sc.contains("carrier-denied-at-tip.log"),
            "F-W25CS-REV-4 unhealed: sidecar still omits \
             carrier-denied-at-tip.log"
        );
        let mut at = 0usize;
        while let Some(o) = sc[at..].find("carrier-release.host-smp1-m768.log") {
            let abs = at + o;
            let window = &sc[abs..(abs + 240).min(sc.len())];
            assert!(
                !window.contains("denial record"),
                "F-W25CS-REV-4 unhealed: sidecar labels the \
                 release log a 'denial record'"
            );
            at = abs + 1;
        }
        let probe = read_anchor(PROBE_LOG);
        assert!(
            !probe.contains("; denied\n  -- kernel/logs/w25-cachestat/carrier-release"),
            "F-W25CS-REV-4 unhealed: host-probe.log still cites \
             the release log for the denial text"
        );
    }
}
