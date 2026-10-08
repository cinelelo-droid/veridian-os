//! Lane `rev-w25-faccessat2`: the hostile independent review
//! of the w25-faccessat2 merge `6d1955153` ("merge
//! feat/w25-faccessat2 into wave1/integration", parents
//! `e9059b8fe` + `762b86572`, merge-base `fe41b3c0f`, lane
//! tip `762b86572`). Review doc
//! docs/tracku/reviews/w25-faccessat2.md; sidecar
//! kernel/logs/solo-integration/rev-w25-faccessat2.cmd.txt;
//! evidence kernel/logs/rev-w25-faccessat2/.
//!
//! Re-derivations (all verified independently, none trusted):
//! FEATURED union ELF rebuild (verbatim RUSTFLAGS
//! `-Tagent.ld` recipe, `--features w22-virtio-console`,
//! per-tree isolated target dirs): merged tip sha256
//! `b2c17f4f..` 193 PT_LOAD (163+18+12) demand 212 (recorded
//! GRAFTED byte-exact); baseline (linux_leg.rs reverted to
//! merge-base bytes) sha256 `7e520db4..` 192 PT_LOAD
//! (162+18+12) demand 211 (recorded BASELINE byte-exact);
//! band 3840..4096 (256 slots) HELD +44, armed literal
//! untouched. Committed carrier 126,786 lines: all 43
//! `w25ft` marks singleton ok=1, `w25ft done:` :126774
//! strictly after `w25sb done:` :126773, ledger
//! fa=45 lg=3 ac=1 ch=6 == independent dry-run.strace door
//! tally (faccessat2( x73 = 45 parent + 28 child; faccessat(
//! x3; access( x2 with 1 tracer ld.so.preload; fork( x6).
//! Host re-probe with THIS review's own code
//! (host-reprobe.c, libc syscall() + an asm stuffed-r10 leg
//! -- not the lane's nostdlib probe) reproduces every
//! claimed verdict: flag grammar (-EINVAL before the walk on
//! illegal bits AND on a missing path), mode battery, dirfd
//! grammar, link taxonomy (dangling NOFOLLOW 0 vs follow
//! -ENOENT), empty-path fd/CWD door, AT_EACCESS
//! real-vs-effective splits both directions + group leg,
//! noexec -EACCES, remount-ro -EROFS, NULL -EFAULT, and the
//! nr-269 stuffed-r10 silent drop (the dishonest legacy
//! contract). nr 439 re-verified against host uapi AND the
//! committed guest payload's kallsyms
//! (__x64_sys_faccessat2 live on 6.6.14-0-virt). Pack
//! determinism byte-exact (init d4d3fc38.., cpio
//! 515d5726.., twice); abi-freeze PASS; zero production
//! bytes; US-ASCII clean; firstness verified.
//!
//! Findings: F-W25FT-REV-1..2 -- 0C/0M/2m/0nn.
//!   F-1 (m) COMMENT MISLABEL: the graft comment at
//!     vmm_smoke/src/linux_leg.rs:15405 says "the 47B of u16
//!     counters ride .bss" -- `[AtomicU16; 47]` is 94 bytes.
//!     The lane's own elf-measure.txt + loader.rs clause
//!     record the correct 94B; only the comment understates
//!     the .bss cost by 2x. Heal: fix the wording.
//!   F-2 (m) DOC EXPECTED-COLUMN MISMATCH: the init.c doc
//!     table's `msk` row lists `0` while the wire
//!     legitimately emits `rc=18` (umask(0) returns the
//!     PREVIOUS mask; the kernel default is 022; code
//!     accepts 0||022 -- wire honest, doc column not).
//!     Heal: narrate the measured value in the row.
//!
//! One expected-red `defect_*` pin per F-1..2 asserts the
//! FIXED state; the rest of the file re-pins the verified
//! evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_faccessat2.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-faccessat2-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-faccessat2-uart.h";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FACCESSAT2.md";
    const IMPL_RS: &str = "kernel/tests/r01a-host/src/r_w25_faccessat2.rs";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-faccessat2.cmd.txt";
    const CARRIER_LOG: &str = "kernel/logs/w25-faccessat2/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-faccessat2/host-probe.log";
    const DRY_STRACE: &str = "kernel/logs/w25-faccessat2/dry-run.strace";
    const GITIGNORE: &str = ".gitignore";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-faccessat2.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-faccessat2.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-w25-faccessat2";
    const ELF_MEASURE: &str = "kernel/logs/rev-w25-faccessat2/elf-remeasure.txt";
    const REPROBE_LOG: &str = "kernel/logs/rev-w25-faccessat2/host-reprobe.log";
    const RECOUNT: &str = "kernel/logs/rev-w25-faccessat2/carrier-recount.txt";
    const STRACE_RECOUNT: &str = "kernel/logs/rev-w25-faccessat2/strace-recount.txt";
    const SCOPE_AUDIT: &str = "kernel/logs/rev-w25-faccessat2/scope-audit.txt";

    /// The 43 stage names in W25FT_STAGES_B / wire order.
    const STAGES: [&str; 43] = [
        "ini", "gpd", "msk", "mnt", "dmd", "fcr", "apl", "awf", "axf", "fok", "rtf", "dfd", "ndf",
        "bad", "abs", "f20", "f80", "f4x", "mx", "sln", "slf", "slp", "slv", "cfw", "pfl", "emp",
        "epf", "epg", "epn", "epc", "eac", "eb2", "nbd", "lnk", "dtr", "nul", "nxe", "rom", "lgc",
        "lgw", "cnt", "all", "all+",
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

    /// Parse `key=value` from a clause window.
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
    /// `6d1955153` = parents `e9059b8fe` + `762b86572` over
    /// base `fe41b3c0f` (recorded in the evidence files);
    /// every lane surface committed; the armed radix-12 span
    /// re-parsed live (base 3840 limit 4096 = 256 slots,
    /// domain_stack_pages = 18).
    #[test]
    fn merge_identity_and_window() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "domain_stack_pages",
            "\"vmm_smoke.elf\"",
            "Re-aim (w25-faccessat2",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        for p in [
            INIT_C,
            UART_H,
            "tools/linux-guest/pack-w25-faccessat2-initramfs.sh",
            LANE_DOC,
            IMPL_SIDECAR,
            CARRIER_LOG,
            PROBE_LOG,
            DRY_STRACE,
            "kernel/logs/w25-faccessat2/dry-run.out",
            "kernel/logs/w25-faccessat2/elf-measure.txt",
        ] {
            assert!(anchor_path(p).exists(), "committed lane file missing: {p}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-faccessat2 |"), "impl TRACK-U row");
        assert!(
            tracker.contains("w25-faccessat2: first faccessat2 surface"),
            "TRACK-U row summary"
        );
        // The merge identity recorded in this lane's evidence.
        let scope = read_anchor(SCOPE_AUDIT);
        for needle in ["6d1955153", "e9059b8fe", "762b86572", "fe41b3c0f"] {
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

    /// The FEATURED union ELF fence re-measure this review
    /// rebuilt on isolated target dirs: merged tip sha
    /// `b2c17f4f..` 193 PT_LOAD demand 212 (recorded GRAFTED
    /// byte-exact); baseline sha `7e520db4..` 192/211
    /// (recorded BASELINE byte-exact); demand 212 fits the
    /// armed 3840..4096 band with +44 headroom.
    #[test]
    fn elf_fence_remeasured() {
        let remeasure = read_anchor(ELF_MEASURE);
        for needle in [
            "b2c17f4f4f5b1325979424a5a42c8b1a95ecffbdd566c9f55dce40ebc94cbf04",
            "7e520db465205976deab322bcb9ee0d951d00915d190ea944ad8227daab2e83e",
            "193 PT_LOAD",
            "192 PT_LOAD",
            "demand 212",
            "demand 211",
            "163 + 18 + 12",
            "162 + 18 + 12",
            "BYTE-EXACT",
        ] {
            assert!(remeasure.contains(needle), "elf-remeasure missing {needle}");
        }
        // The merged-tip demand fits the armed band.
        const MERGED_DEMAND: u64 = 212;
        assert!(
            3_840 + MERGED_DEMAND <= 4_096,
            "merged-tip demand {MERGED_DEMAND} fits 3840..4096"
        );
        // The lane's own elf-measure.txt recorded the two
        // claims this review reproduced byte-exact.
        let lane_measure = read_anchor("kernel/logs/w25-faccessat2/elf-measure.txt");
        for needle in ["7e520db4", "b2c17f4f"] {
            assert!(
                lane_measure.contains(needle),
                "lane elf-measure missing recorded sha {needle}"
            );
        }
    }

    /// The committed carrier wire re-counted: 126,786 lines;
    /// every `w25ft` stage mark exactly once with ok=1; the
    /// cnt ledger fa=45 lg=3 ac=1 ch=6; `w25ft done:` :126774
    /// strictly after `w25sb done:` :126773; zero `w25ft fail`
    /// and zero ok=0 marks; terminal SYS_PROCESS_EXIT; the
    /// w18 door watcher caught nr=439 in flight.
    #[test]
    fn carrier_wire_verified() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 126_786, "carrier log line count");
        for stage in STAGES {
            let needle = format!("w25ft {stage} ");
            assert_eq!(
                find(&log, &needle),
                1,
                "carrier log mark {needle} not a singleton"
            );
            let line = log.lines().find(|l| l.contains(&needle)).unwrap_or("");
            assert!(line.contains(" ok=1"), "mark {stage} not ok=1: {line}");
        }
        let cnt = log.lines().find(|l| l.contains("w25ft cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " fa="), 45, "cnt fa=");
        assert_eq!(field(cnt, " lg="), 3, "cnt lg=");
        assert_eq!(field(cnt, " ac="), 1, "cnt ac=");
        assert_eq!(field(cnt, " ch="), 6, "cnt ch=");
        assert_eq!(find(&log, "w25ft fail"), 0, "no w25ft fail lines");
        let w25ft_ok0 = log
            .lines()
            .filter(|l| l.contains("w25ft ") && l.contains(" ok=0"))
            .count();
        assert_eq!(w25ft_ok0, 0, "no w25ft ok=0 marks");
        let lines: Vec<&str> = log.lines().collect();
        let n = lines.len();
        let sb = lines.iter().position(|l| l.contains("w25sb done:"));
        let ft = lines.iter().position(|l| l.contains("w25ft done:"));
        match (sb, ft) {
            (Some(s), Some(f)) => {
                assert!(s < f, "w25sb done: must precede w25ft done:");
                assert!(f > n - 16, "w25ft done: at the wire tail");
            }
            _ => panic!("done lines missing"),
        }
        // The census echo counts every stage once.
        let done = lines[ft.unwrap()];
        for stage in STAGES {
            assert!(
                done.contains(&format!("{stage}=1")),
                "w25ft done: missing {stage}=1"
            );
        }
        // The w18 door watcher caught real nr-439 calls.
        assert!(
            log.contains("w18 nr=439 seen="),
            "w18 watcher saw nr=439 in flight"
        );
        assert!(
            lines[n - 1].contains("teardown via SYS_PROCESS_EXIT"),
            "terminal marker missing"
        );
    }

    /// The strace ledger re-tallied door-for-door: 73
    /// `faccessat2(` (45 parent + 28 child across the six
    /// boxed children) + 3 `faccessat(` (the lg door) + 2
    /// `access(` (1 persona + 1 tracer ld.so.preload, not
    /// counted) + 6 `fork(` (the ch door) -- the cnt mark's
    /// fa=45 lg=3 ac=1 ch=6 matches.
    #[test]
    fn strace_ledger_honest() {
        let strace = read_anchor(DRY_STRACE);
        assert_eq!(
            find(&strace, "faccessat2("),
            73,
            "73 faccessat2 raw syscalls"
        );
        assert_eq!(find(&strace, "faccessat("), 3, "3 legacy faccessat doors");
        assert_eq!(find(&strace, "access("), 2, "2 access( lines");
        assert_eq!(find(&strace, "fork("), 6, "6 boxed children");
        assert!(strace.contains("unshare"), "dry-run envelope narrated");
        let recount = read_anchor(STRACE_RECOUNT);
        for needle in ["45 parent", "28 child", "HONEST"] {
            assert!(recount.contains(needle), "strace-recount missing {needle}");
        }
    }

    /// The host re-probe with this review's OWN code
    /// (host-reprobe.c: libc syscall() + an asm stuffed-r10
    /// leg, run under `sudo -n unshare --fork --pid
    /// --mount-proc`; the lane's persona never ran on this
    /// host): every claimed verdict reproduced.
    #[test]
    fn host_reprobe_verified() {
        let out = read_anchor(REPROBE_LOG);
        for (leg, want) in [
            ("gpd_missing      -2", "missing path ENOENT"),
            ("eaccess_legal    0", "AT_EACCESS 0x200 legal"),
            ("nofollow_legal   0", "AT_SYMLINK_NOFOLLOW 0x100 legal"),
            ("noautomount_800  -22", "AT_NO_AUTOMOUNT EINVAL"),
            ("badflag_4        -22", "0x4 EINVAL"),
            ("badflag_4000     -22", "0x4000 EINVAL"),
            ("badflag_ff       -22", "0xffffffff EINVAL"),
            ("alllegal_1300    0", "all-legal flags land"),
            ("mode8            -22", "mode>7 EINVAL"),
            ("modeffff         -22", "mode 0xffff EINVAL"),
            ("mode7_xmiss      -13", "mode 7 missing x EACCES"),
            ("MISSING+badflag  -22", "EINVAL before the walk"),
            ("MISSING+mode8    -22", "mode check before the walk"),
            ("MISSING+flag0    -2", "flags=0 missing ENOENT"),
            ("dl_nofollow      0", "dangling NOFOLLOW checks link"),
            ("dl_follow        -2", "dangling follow ENOENT"),
            ("l2_nofollow      0", "chain NOFOLLOW ok"),
            ("dfd_f            0", "dirfd-relative resolves"),
            ("filefd_rel       -20", "filefd+rel ENOTDIR"),
            ("badfd            -9", "bad fd EBADF"),
            ("badfd_abs        0", "abs path ignores bad dirfd"),
            ("empty_noEMPTY    -2", "\"\" without EMPTY ENOENT"),
            ("ofd_empty_R      0", "O_PATH fd+\"\"+EMPTY ok"),
            ("ofd_empty_X      -13", "O_PATH fd+\"\"+EMPTY X EACCES"),
            ("ofd_nonempty     -20", "EMPTY never rescues non-empty"),
            ("dl_nf_empty      0", "NOFOLLOW|EMPTY on dangling"),
            ("lg269_dl         -2", "legacy 269 dangling follow"),
            ("lg269_stuffed    -2", "stuffed r10 dropped, follows"),
            ("lg269_lx_W       0", "legacy 269 W on valid link"),
            ("access21_dl      -2", "nr-21 access dangling ENOENT"),
            ("root_g_F         0", "root F on 0600"),
            ("root_g_X         -13", "root X on no-x-bit EACCES"),
            ("nul_path         -14", "NULL path EFAULT"),
        ] {
            assert!(out.contains(leg), "reprobe missing {leg} ({want})");
        }
        // The boxed-child verdict batteries.
        for needle in [
            "childA r0/e65534: gR0=0 gRe=-13",
            "childB r65534/e0: gR0=-13 gRe=0",
            "nobody lnk: follow=-13 nf=0 nfW=0 dlF=0",
            "dtr nobody: -13",
            "noexec_X         -13",
            "noexec_R         0",
            "erofs_W          -30",
            "erofs_R          0",
        ] {
            assert!(out.contains(needle), "reprobe missing {needle}");
        }
    }

    /// The compact census graft verified additive + honest:
    /// W25FT_CTRS [AtomicU16;47] + W25FT_STAGES_B [u8;171]
    /// .data + the shared `w25ft_arm` prefix-scan fn called at
    /// BOTH existing uart drains + the loop-driven `w25ft
    /// done:` print strictly after the w25sb block; the cnt
    /// arm decodes fa/lg/ac/ch via w25qc_dec_field.
    #[test]
    fn census_graft_honest() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "W25FT_CTRS",
            "W25FT_STAGES_B",
            "fn w25ft_arm",
            "w25ft_arm(uart.line(n))",
            "w25ft_arm(uart.line(uart.pending()))",
            "w25ft done:",
            "AtomicU16; 47",
            "w25qc_dec_field",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
        // The graft is additive: exactly one arm fn
        // definition and exactly two call sites.
        assert_eq!(find(&leg, "fn w25ft_arm"), 1, "one arm fn");
        assert_eq!(find(&leg, "w25ft_arm(uart.line"), 2, "two arm call sites");
        // The stage blob carries all 43 names in wire order.
        for stage in STAGES {
            assert!(leg.contains(stage), "stage blob missing {stage}");
        }
    }

    /// Scope + bookkeeping: the lane delta touches only lane
    /// surfaces (zero production bytes), US-ASCII clean on
    /// authored surfaces, pack determinism byte-exact,
    /// .gitignore negations, TRACK-U + lib.rs admits,
    /// firstness re-verified.
    #[test]
    fn scope_and_bookkeeping_verified() {
        let audit = read_anchor(SCOPE_AUDIT);
        for needle in [
            "ZERO kernel/src",
            "US-ASCII",
            "byte-exact",
            "TRACK-U",
            "lib.rs",
            ".gitignore",
            "fe41b3c0f",
            "zero faccessat2 call-sites",
            "__x64_sys_faccessat2",
        ] {
            assert!(audit.contains(needle), "scope-audit missing {needle}");
        }
        let ignore = read_anchor(GITIGNORE);
        assert!(
            ignore.contains("!kernel/logs/w25-faccessat2/**/*.log"),
            "gitignore log negation"
        );
        assert!(
            ignore.contains("!kernel/logs/solo-integration/w25-faccessat2.cmd.txt"),
            "gitignore sidecar negation"
        );
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_faccessat2\""), "lib.rs MODS admit");
        assert!(lib.contains("pub mod r_w25_faccessat2;"), "lib.rs END decl");
        assert!(
            lib.contains("\"r_rev_w25_faccessat2\""),
            "lib.rs MODS admit (rev)"
        );
        for p in [REVIEW_DOC, SIDECAR, ELF_MEASURE, REPROBE_LOG, RECOUNT] {
            assert!(anchor_path(p).exists(), "rev deliverable missing: {p}");
        }
        assert!(anchor_path(EVID_DIR).is_dir(), "rev evidence dir");
        // This file is US-ASCII clean.
        let me = read_anchor(SELF_RS);
        assert!(me.is_ascii(), "rev pin file must be US-ASCII");
    }

    /// The impl pin file keeps its own re-derivations intact
    /// on this tree (machinery intact + guest wired + host
    /// probe + carrier proof + census + stage-span +
    /// bookkeeping + ASCII admits -- 8 tests).
    #[test]
    fn impl_pins_present() {
        let pin = read_anchor(IMPL_RS);
        for needle in [
            "machinery_intact_at_tip",
            "guest_init_wired",
            "host_probe_verdicts",
            "carrier_log_faccessat2_proof",
            "census_honest",
            "stage_span_held",
            "bookkeeping_landed",
            "ascii_and_admit",
        ] {
            assert!(pin.contains(needle), "impl pin missing {needle}");
        }
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25FT-REV-1 (m): the graft comment at
    /// `vmm_smoke/src/linux_leg.rs` :15405 says "the 47B of
    /// u16 counters ride .bss" -- `[AtomicU16; 47]` is 94
    /// bytes. The lane's own elf-measure.txt and the
    /// loader.rs clause record the correct 94B; only the
    /// in-source comment understates the .bss cost by 2x.
    /// FIXED: the mislabel is gone (corrected to 94B or to a
    /// count-of-counters phrasing without the byte claim).
    #[test]
    fn defect_F_w25ft_rev1_leg_comment_47b() {
        let leg = read_anchor(LEG_RS);
        assert!(
            !leg.contains("47B of u16 counters"),
            "F-W25FT-REV-1 unhealed: linux_leg.rs still claims \
             `47B of u16 counters` -- [AtomicU16; 47] is 94 \
             bytes (the lane's own elf-measure.txt records \
             the correct 94B)"
        );
    }

    /// F-W25FT-REV-2 (m): the init.c doc table's `msk` row
    /// (:60) lists `0` as the expected value while the wire
    /// legitimately emits `rc=18` (umask(0) returns the
    /// PREVIOUS mask; the initramfs default is 022; the code
    /// accepts rc==0 || rc==022 -- the mark is honest, the
    /// doc column is not). FIXED: the row narrates the
    /// measured value (e.g. `0/022` or `18`).
    #[test]
    fn defect_F_w25ft_rev2_msk_doc_understates() {
        let init = read_anchor(INIT_C);
        let at = init.find("msk  umask(000)").expect("msk doc row missing");
        let win = &init[at..init.len().min(at + 140)];
        assert!(
            win.contains("022") || win.contains("18"),
            "F-W25FT-REV-2 unhealed: the `msk` doc row still \
             lists a bare `0` while the wire emits rc=18 \
             (= old umask 022)"
        );
    }

    /// The rev lane's own bookkeeping: this file admitted at
    /// lib.rs END + sorted MODS + pair-adjacent ROWS
    /// `| w25-faccessat2-rev |`; the TRACK-U rev row; the
    /// .gitignore negations for this lane's evidence dir;
    /// the review doc + sidecar + evidence committed.
    #[test]
    fn rev_bookkeeping_landed() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.contains("\"r_rev_w25_faccessat2\""))
            .collect();
        assert_eq!(mods.len(), 1, "one sorted MODS admit");
        assert!(lib.contains("| w25-faccessat2-rev |"), "sorted ROWS admit");
        assert!(lib.contains("pub mod r_rev_w25_faccessat2;"), "END decl");
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-faccessat2-rev |"),
            "rev TRACK-U row"
        );
        let ignore = read_anchor(GITIGNORE);
        assert!(
            ignore.contains("!kernel/logs/rev-w25-faccessat2/"),
            "rev gitignore negation"
        );
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "F-W25FT-REV-1",
            "F-W25FT-REV-2",
            "VERDICT",
            "REVISE",
            "6d1955153",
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
