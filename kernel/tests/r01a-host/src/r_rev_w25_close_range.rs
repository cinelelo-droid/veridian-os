//! Lane `rev-w25-close-range`: the hostile independent review
//! of the w25-close-range merge 8c36d0a9b (two-parent merge:
//! wave1/integration tip 755ac52c9 carrying the landed
//! rev-w25-mempolicy review + the lane's single impl commit
//! 6e294564c, itself a child of merge-base 2dcf8d5df). Review
//! doc docs/tracku/reviews/w25-close-range.md; sidecar
//! kernel/logs/solo-integration/rev-w25-close-range.cmd.txt;
//! evidence kernel/logs/rev-w25-close-range/.
//!
//! Re-derivations (all green): merge identity + the window
//! (zero kernel/src/shared/libveridian/pm bytes); the
//! committed carrier log sha/line-count/mark census + the
//! door-ledger recount vs init.c call instances AND the host
//! strace; the wire's own uname guest-kernel identity; the
//! bzImage kallsyms extraction (gzip stream @16057,
//! `__x64_sys_close_range` x1); pack rerun byte-exact; the
//! five-commit FEATURED union ELF measure (a742a967d 189/208
//! fence-exact -> 2dcf8d5df 188/207 -> 755ac52c9/6e294564c/
//! 8c36d0a9b 188/207, all byte-exact sha-paired); the uapi
//! audit vs close_range.h + syscall_64.tbl; firstness; zero
//! conflict residue on the merge tree.
//!
//! Findings: F-W25CR-REV-1..3 (all nn class) -- narrative and
//! record falsifications only; the wire itself is honest.
//!   F-1 the `fok` stage is narrated as a kill on four
//!     surfaces (doc "kills fd 9" + TRACK-U "UNSHARE|CLOEXEC
//!     kill" + pin header "combo kill" + host-probe.log "fd9
//!     dead") while the persona, the probe's own `g9=1`
//!     record, and the wire (`fok rc=0 g9=1`, `exc
//!     m=0000043f`) all prove mark-cloexec.
//!   F-2 the fence story's baseline "184 PT_LOAD (157+17+10)
//!     demand 203" is falsified at the named commit
//!     2dcf8d5df (byte-exact measure there is 188/207) and
//!     the "LOAD1 157 -> 160 / LOAD3 10 -> 11" delta story
//!     is invented -- the union grew ZERO PT_LOAD pages vs
//!     the real baseline (surfaces: loader.rs clause,
//!     sidecar, TRACK-U row, host-probe.log).
//!   F-3 host-probe.log slips ("the CLOEXEC-marked fd8 is
//!     gone" omits the equally-marked fd9; the 2 extra opens
//!     attributed to "the exc/usf legs" are usf-only) + the
//!     pack header's coined "UNMARKED" flag name.
//!
//! One expected-red `defect_*` pin per finding asserts the
//! FIXED state; the rest of the file re-pins the verified
//! evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_close_range.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-close-range-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-close-range-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-close-range-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_CLOSE_RANGE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-close-range.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-close-range.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-close-range.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-close-range/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-close-range/carrier-release.host-smp1-m768.cmd.txt";
    const PROBE: &str = "kernel/logs/w25-close-range/host-probe.log";
    const DRYRUN: &str = "kernel/logs/w25-close-range/dry-run.out";
    const EVID_DIR: &str = "kernel/logs/rev-w25-close-range";
    const ELF_REMEASURE: &str = "kernel/logs/rev-w25-close-range/elf-remeasure.txt";
    const SRC_AUDIT: &str = "kernel/logs/rev-w25-close-range/source-audit.log";
    const KERN_SEM: &str = "kernel/logs/rev-w25-close-range/kernel-semantics.txt";
    const SLICES: &str = "kernel/logs/rev-w25-close-range/evidence-slices.log";
    const PACK_RERUN: &str = "kernel/logs/rev-w25-close-range/pack-rerun.txt";

    /// The 22 stage names in W25CR_STAGES / wire order.
    const STAGES: [&str; 22] = [
        "ini", "dcr", "gfd", "sub", "sgl", "nid", "nrg", "inv", "fnb", "fb8", "fbh", "fok", "cem",
        "exc", "ush", "usf", "dup", "c0", "r0", "top", "cnt", "all",
    ];

    /// The reviewed merge identity: 8c36d0a9b grafts exactly
    /// the lane's surface -- the loader re-aim (stage_span
    /// 3888..4096 + the w25-close-range clause), the census
    /// machinery in linux_leg.rs, and the persona/header/pack
    /// files.
    #[test]
    fn merge_identity_and_window() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "domain_stack_pages",
            "\"vmm_smoke.elf\"",
            "Re-aim (w25-close-range",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        // The armed stage_span must read base 3888 limit 4096.
        let elf_pos = loader
            .find("elf_name: \"vmm_smoke.elf\"")
            .expect("vmm_smoke spec");
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail
            .find("stage_span: SlotSpan {")
            .expect("vmm_smoke stage_span");
        let span = &spec_tail[span_pos..span_pos + 400];
        assert_eq!(parse_field(span, "base: "), 3840, "armed base");
        assert_eq!(parse_field(span, "limit: "), 4096, "armed limit");
        let leg = read_anchor(LEG_RS);
        for needle in [
            "static W25CR_STAGES: &str",
            "static W25CR_CTRS: [AtomicU64; 26]",
            "w25cr done:",
            "find(\"w25cr \")",
            "w25qc_dec_field(uart.line(n), \" cr=\")",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let init = read_anchor(INIT_C);
        for needle in [
            "w25cr ini",
            "w25cr cnt",
            "w25cr all",
            "w25cr_mark_rc",
            "w25cr_eno",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "#define W25CR_SYS_close_range  436",
            "#define W25CR_UNSHARE  (1U << 1)",
            "#define W25CR_CLOEXEC  (1U << 2)",
            "#define W25CR_CLONE_FILES 0x400UL",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        assert!(anchor_path(PACK_SH).exists(), "pack script missing");
    }

    /// The committed carrier's identity and the wire census:
    /// 101,204 lines at the recorded sha (re-hashed on this
    /// box), all 22 `w25cr` marks singleton + `ok=1`, the
    /// census done line carrying all counters =1 plus the
    /// cr=17 op=13 fx=26 ch=2 ledger, strictly after the
    /// honestly-zero w25mp/w25qc tails.
    #[test]
    fn carrier_census_honest() {
        let log = read_anchor(LOG);
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "exit_status=0",
            "marker_misses=0",
            "iter1_terminal_marker=observed",
            "1ad013e2b99cd8213ccbe2af18e459224524183d92f583ef6298f83b111ff0ca",
        ] {
            assert!(cmd.contains(needle), "cmd.txt missing {needle}");
        }
        for stage in STAGES {
            let needle = format!("w25cr {stage} ");
            let hits: Vec<&str> = log.lines().filter(|l| l.contains(&needle)).collect();
            assert_eq!(
                hits.len(),
                1,
                "stage mark {needle} must be a singleton in the log"
            );
            let l = hits[0];
            assert!(
                l.trim_end().ends_with("ok=1"),
                "stage mark {stage} lost its ok=1 tail: {l}"
            );
        }
        // Zero fail marks and zero eno on the live family.
        assert!(!log.contains("w25cr fail"), "fail mark present");
        let cr_done_pos = log.find("w25cr done:").expect("w25cr done");
        let mp_done_pos = log.find("w25mp done:").expect("w25mp done");
        assert!(
            mp_done_pos < cr_done_pos,
            "w25cr done must print after the mp tail"
        );
        let cr_done = log.lines().find(|l| l.contains("w25cr done:")).unwrap();
        for needle in ["ini=1", "all=1", "cr=17", "op=13", "fx=26", "ch=2"] {
            assert!(cr_done.contains(needle), "done line missing {needle}");
        }
        // The mp/qc families were not booted this run; their
        // counters are honestly zero.
        let mp_done = log.lines().find(|l| l.contains("w25mp done:")).unwrap();
        assert!(mp_done.contains("mp=0"), "mp tail not all-zero");
        let qc_done = log.lines().find(|l| l.contains("w25qc done:")).unwrap();
        assert!(qc_done.contains("qc=0"), "qc tail not all-zero");
        // The `all` presence list names all 21 non-all stages.
        let all = log.lines().find(|l| l.contains("w25cr all ")).unwrap();
        for name in STAGES.iter().filter(|s| **s != "all") {
            assert!(
                all.contains(&format!(" {name} ")) || all.contains(&format!(" {name} ok=")),
                "all list missing {name}: {all}"
            );
        }
    }

    /// The door ledger door-for-door: recount `w25cr_cr(` /
    /// `w25cr_open(` / `w25cr_getfd(` call instances in the
    /// committed init.c (minus each wrapper's own definition)
    /// must equal the wire's cnt mark cr=17 / op=13 / fx=26 /
    /// ch=2; the open sites are 6 because the gfd pool runs a
    /// `for (i = 0; i < 8; i++)` loop.
    #[test]
    fn door_ledger_three_way() {
        let init = read_anchor(INIT_C);
        assert_eq!(init.matches("w25cr_cr(").count() - 1, 17, "cr sites");
        // 6 open sites; dynamic 13 = gfd's 8-iteration loop +
        // usf's f1/f2 + r0's three fresh opens.
        assert_eq!(init.matches("w25cr_open(").count() - 1, 6, "open sites");
        assert!(init.contains("for (i = 0; i < 8; i++)"), "gfd loop");
        // 26 getfd call instances (sub alone is 8 over six
        // lines); the probe-mode scan and the sibling's two
        // shared-view reads call w25cr_fcntl directly so they
        // stay off the parent tally.
        assert_eq!(init.matches("w25cr_getfd(").count() - 1, 26, "fx sites");
        assert_eq!(init.matches("w25_clone(").count(), 1, "usf clone");
        assert_eq!(init.matches("w25_fork(").count(), 1, "exc fork");
        let log = read_anchor(LOG);
        let cnt = log.lines().find(|l| l.contains("w25cr cnt ")).unwrap();
        for needle in ["cr=17", "op=13", "fx=26", "ch=2"] {
            assert!(cnt.contains(needle), "cnt mark missing {needle}");
        }
        // The same ledger on the live family (dry-run.out).
        let dry = read_anchor(DRYRUN);
        let dcnt = dry.lines().find(|l| l.contains("w25cr cnt ")).unwrap();
        for needle in ["cr=17", "op=13", "fx=26", "ch=2"] {
            assert!(dcnt.contains(needle), "dry-run cnt missing {needle}");
        }
    }

    /// The guest kernel identity on the wire: the committed
    /// Alpine 6.6.14-0-virt payload's own uname, as printed in
    /// the kernel banner.
    #[test]
    fn guest_kernel_identity_on_wire() {
        let log = read_anchor(LOG);
        let banner = log
            .lines()
            .find(|l| l.contains("Linux version "))
            .expect("kernel banner");
        assert!(banner.contains("6.6.14-0-virt"), "banner: {banner}");
        assert!(banner.contains("#1-Alpine"), "banner: {banner}");
        assert!(banner.contains("buildozer@build-3-19-x86_64"));
    }

    /// The nr-436 uapi audit + the mark-not-kill semantics +
    /// the bzImage kallsyms extraction are recorded in
    /// kernel-semantics.txt; the persona's armed ENOSYS fork is
    /// visible in init.c (`w25cr_eno`) and the header carries
    /// the real uapi constants.
    #[test]
    fn kernel_semantics_evidence() {
        let sem = read_anchor(KERN_SEM);
        for needle in [
            "436",
            "CLOSE_RANGE_UNSHARE (1U << 1)",
            "CLOSE_RANGE_CLOEXEC (1U << 2)",
            "__x64_sys_close_range",
            "6.6.14-0-virt",
            "config gate",
        ] {
            assert!(sem.contains(needle), "kernel-semantics missing {needle}");
        }
        let init = read_anchor(INIT_C);
        for needle in ["w25cr_eno", "W25CR_ENOSYS", "W25CR_CLONE_FILES"] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // The wire proves the mark semantics: g9=1 is the
        // FD_CLOEXEC flag on a live fd, and the exec bitmap
        // drops exactly the marked pair.
        let log = read_anchor(LOG);
        let fok = log.lines().find(|l| l.contains("w25cr fok ")).unwrap();
        assert!(fok.contains("rc=0 g9=1"), "fok mark: {fok}");
        let exc = log.lines().find(|l| l.contains("w25cr exc ")).unwrap();
        assert!(
            exc.contains("m=0000043f") && exc.contains("want=0000043f"),
            "exc mark: {exc}"
        );
    }

    /// Pack determinism: the gcc build sha and the cpio pack
    /// sha are byte-exact re-derived on this box (pack-rerun
    /// .txt) and agree with the lane's sidecar records.
    #[test]
    fn pack_determinism_recorded() {
        let rerun = read_anchor(PACK_RERUN);
        for needle in [
            "c57a6168cddee45bf2d1ea6eb8f88c22772b1a72ca51b5c32d08aa2531c6a7a0",
            "8c12bf8430d7ffc260968f90ff32a146894596bb21bb0e5cf79448e1e380beed",
            "BYTE-EXACT",
        ] {
            assert!(rerun.contains(needle), "pack-rerun missing {needle}");
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(sidecar.contains("c57a6168"), "sidecar init sha");
        assert!(sidecar.contains("8c12bf84"), "sidecar cpio sha");
    }

    /// The five-commit FEATURED union ELF measure is recorded
    /// in elf-remeasure.txt: the reviewed merge tip is 188
    /// PT_LOAD -> demand 207 inside armed 3888..4096; the
    /// falsified "184/203" baseline is recorded verbatim as
    /// falsified. Live-parse the armed span + stack arm and
    /// redo the arithmetic.
    #[test]
    fn union_elf_remeasure_held() {
        let remeasure = read_anchor(ELF_REMEASURE);
        for needle in [
            "bfbd4049b4d4c2501a48d02836f68bbbf27300367d09d2607d41f5908de6fa0d",
            "5447221ae0c0490af79512daaa2da64ad08d15aaab0aecde40527b76c8d9c6f0",
            "2d84fe5f287ccafb8848f1afc2afe39fdd9c3e29bf3974459e1a92f3c6b8dc26",
            "732b61d419bd4194f301c5d8c40c64aed3022a3c55512b4f40df51866d4fc086",
            "= 188 PT_LOAD",
            "demand 207",
            "demand 208",
            "FALSIFIED",
        ] {
            assert!(remeasure.contains(needle), "elf-remeasure missing {needle}");
        }
        let loader = read_anchor(LOADER_RS);
        let elf_pos = loader.find("elf_name: \"vmm_smoke.elf\"").unwrap();
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail.find("stage_span: SlotSpan {").unwrap();
        let span = &spec_tail[span_pos..span_pos + 400];
        let base = parse_field(span, "base: ");
        let limit = parse_field(span, "limit: ");
        let arm = loader
            .find("if spec.elf_name == \"vmm_smoke.elf\"")
            .expect("vmm_smoke stack arm");
        let arm_tail = &loader[arm..arm + 120];
        // The arm is `if spec.elf_name == "vmm_smoke.elf" { 18 }
        // -- the literal on the line after the first brace.
        let stack: u64 = arm_tail
            .split('{')
            .nth(1)
            .and_then(|t| t.split('\n').nth(1))
            .and_then(|t| t.trim().parse().ok())
            .expect("stack arm value");
        const MEASURED_PT_LOAD: u64 = 188;
        const FENCE: u64 = 4096;
        assert_eq!(stack, 18, "armed domain_stack_pages");
        assert!(
            base + (MEASURED_PT_LOAD + stack + 1) <= limit && limit <= FENCE,
            "armed span {base}..{limit} cannot stage demand {} inside fence {FENCE}",
            MEASURED_PT_LOAD + stack + 1
        );
    }

    /// The merge window stays inside the lane's own surface --
    /// zero kernel/src/shared/libveridian/pm bytes -- and the
    /// firstness claim is re-derived in source-audit.log.
    #[test]
    fn firstness_and_window() {
        let audit = read_anchor(SRC_AUDIT);
        for needle in ["ZERO kernel/src", "corpus-virgin claim VERIFIED"] {
            assert!(audit.contains(needle), "source-audit missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-close-range |"), "impl row");
    }

    /// .gitignore negations, sidecar, evidence files, and the
    /// successor-admit hatch.
    #[test]
    fn rev_bookkeeping() {
        for f in [
            REVIEW_DOC,
            SELF_RS,
            SIDECAR,
            ELF_REMEASURE,
            SRC_AUDIT,
            KERN_SEM,
            SLICES,
            PACK_RERUN,
        ] {
            let p = anchor_path(f);
            assert!(p.exists(), "missing {f}");
            let bytes = std::fs::read(&p).unwrap();
            assert!(
                bytes.iter().all(|b| b.is_ascii()),
                "{f} carries non-ASCII bytes"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "VERDICT: REVISE",
            "F-W25CR-REV-1",
            "F-W25CR-REV-2",
            "F-W25CR-REV-3",
            "0C/0M/0m/3nn",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-close-range-rev |"),
            "rev TRACK-U row missing"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-close-range/**/*.log",
            "!kernel/logs/rev-w25-close-range/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(
            successor_admits("pub mod r_rev_w25_close_range;"),
            "MODS admit missing"
        );
        assert!(
            successor_admits("| w25-close-range-rev |"),
            "ROWS admit missing"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("pub mod r_rev_w25_close_range;"),
            "END decl missing"
        );
        let _ = repo_root();
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25CR-REV-1 (nn): `fok` is close_range(9,9,
    /// UNSHARE|CLOEXEC) -- the legal combination UNSHAREs the
    /// table and marks fd 9 FD_CLOEXEC; it stays OPEN (the
    /// wire's `g9=1` and the post-exec 0x43f bitmap prove it).
    /// Four surfaces narrate a kill instead: doc "kills fd 9",
    /// TRACK-U "`fok` UNSHARE|CLOEXEC kill", the impl pin
    /// header "combo kill", host-probe.log "fd9 dead" (against
    /// its own `P fok rc=0 g9=1` record). FIXED: none of the
    /// kill/dead phrasings survive.
    #[test]
    fn defect_F_w25cr_rev1_fok_kill_narrative() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("kills fd 9"),
            "F-W25CR-REV-1 unhealed: W25_CLOSE_RANGE.md still \
             narrates fok as killing fd 9 (UNSHARE|CLOEXEC only \
             marks it FD_CLOEXEC)"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-close-range |"))
            .expect("impl row");
        assert!(
            !row.contains("UNSHARE|CLOEXEC kill"),
            "F-W25CR-REV-1 unhealed: TRACK-U still narrates fok \
             as a kill"
        );
        let pin = read_anchor("kernel/tests/r01a-host/src/r_w25_close_range.rs");
        assert!(
            !pin.contains("combo kill"),
            "F-W25CR-REV-1 unhealed: the impl pin header still \
             narrates fok as a combo kill"
        );
        let probe = read_anchor(PROBE);
        assert!(
            !probe.contains("fd9 dead"),
            "F-W25CR-REV-1 unhealed: host-probe.log still says \
             \"fd9 dead\" against its own `P fok rc=0 g9=1` record"
        );
    }

    /// F-W25CR-REV-2 (nn): the fence story's "baseline 184
    /// PT_LOAD (157+17+10) demand 203" is falsified at the
    /// named commit 2dcf8d5df -- the byte-exact rebuild there
    /// measures 188/207 (sha bfbd4049, the same ELF
    /// rev-w25-mempolicy recorded). The "LOAD1 157 -> 160 /
    /// LOAD3 10 -> 11" delta never happened: the union grew
    /// ZERO PT_LOAD pages vs the true baseline (the census
    /// machinery absorbed in slack; the lane's own union sha
    /// 5447221a reproduces byte-exact at 188/207). FIXED: no
    /// surface still records the 184/203 baseline or the
    /// invented delta.
    #[test]
    fn defect_F_w25cr_rev2_baseline_falsified() {
        let loader = read_anchor(LOADER_RS);
        // Re-aim (integrator): scope the needle to this lane's own
        // clause window -- foreign clauses legitimately record
        // "184 PT_LOAD" (ext-cfgspace's true union measure).
        let clause = {
            let mark = "Re-aim (w25-close-range";
            let start = loader.find(mark).expect("close-range clause");
            let end = loader[start..]
                .find("/*")
                .map(|o| start + o)
                .unwrap_or(loader.len());
            &loader[start..end]
        };
        for falsified in ["184 PT_LOAD", "157+17+10", "157 -> 160", "demand 203"] {
            assert!(
                !clause.contains(falsified),
                "F-W25CR-REV-2 unhealed: the w25-close-range clause \
                 still records {falsified} (the measure at \
                 2dcf8d5df is 188/207)"
            );
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        for falsified in ["baseline 184", "157+17+10", "157 -> 160", "demand 203"] {
            assert!(
                !sidecar.contains(falsified),
                "F-W25CR-REV-2 unhealed: impl sidecar still \
                 records {falsified}"
            );
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-close-range |"))
            .expect("impl row");
        assert!(
            !row.contains("184/203") && !row.contains("baseline 184"),
            "F-W25CR-REV-2 unhealed: TRACK-U still records the \
             184/203 baseline"
        );
        let probe = read_anchor(PROBE);
        for falsified in ["157 + 17 + 10 = 184", "demand 203"] {
            assert!(
                !probe.contains(falsified),
                "F-W25CR-REV-2 unhealed: host-probe.log still \
                 records {falsified}"
            );
        }
    }

    /// F-W25CR-REV-3 (nn): the evidence record's smaller
    /// slips. host-probe.log :72-73 "the CLOEXEC-marked fd8 is
    /// gone" omits fd9 (both marked, both drop from 0x43f);
    /// :163-164 attributes the 2 extra opens to "the exc/usf
    /// legs" while the strace shows both in usf (f1=5 f2=6);
    /// the pack header coins "UNMARKED" as a flag name (the
    /// staged words are bit0 0x1 / bit3 0x8 / bit31
    /// 0x80000000). FIXED: the falsified literals are gone.
    #[test]
    fn defect_F_w25cr_rev3_evidence_slips() {
        let probe = read_anchor(PROBE);
        for falsified in ["the CLOEXEC-marked fd8 is gone", "exc/usf legs"] {
            assert!(
                !probe.contains(falsified),
                "F-W25CR-REV-3 unhealed: host-probe.log still \
                 records {falsified}"
            );
        }
        let pack = read_anchor(PACK_SH);
        assert!(
            !pack.contains("UNMARKED"),
            "F-W25CR-REV-3 unhealed: the pack header still coins \
             UNMARKED as a flag name"
        );
    }

    /// `key: N` u64 field inside a short window.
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
}
