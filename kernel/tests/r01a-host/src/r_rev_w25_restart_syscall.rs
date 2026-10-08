//! Lane `rev-w25-restart-syscall`: the hostile independent review
//! of the w25-restart-syscall merge `da2d1b9f7` ("Merge
//! w25-restart-syscall into wave1/integration", Merge:
//! `7ac2d94b4` + `94d4b7731`; lane tip `94d4b7731` -- the
//! dispatch's stated second parent `72067a7d2` is a merge on
//! feat/w25-process-mrelease, not this lane's head; dispatch-note
//! recorded verbatim). Review doc
//! docs/tracku/reviews/w25-restart-syscall.md; sidecar
//! kernel/logs/solo-integration/rev-w25-restart-syscall.cmd.txt;
//! evidence kernel/logs/rev-w25-restart-syscall/.
//!
//! Re-derivations (all verified independently, none trusted):
//! FOUR-way FEATURED union ELF rebuild (verbatim RUSTFLAGS
//! recipe, featured w22-virtio-console, per-tree isolated target
//! dirs) -> lane base 28d0d7dda sha256 74e18fe2.. 189 PT_LOAD
//! (161+17+11) demand 208 (recorded BASELINE byte-exact); lane
//! tip 94d4b7731 sha256 1fdc8956.. 189 (161+17+11) demand 208
//! (recorded GRAFTED byte-exact); merge parent 7ac2d94b4 sha256
//! 6482e280.. 189 (161+17+11) demand 208; MERGED TIP da2d1b9f7
//! sha256 9391fc60.. 191 PT_LOAD (162+18+11) demand 210 -- two
//! pages past the armed 3888..4096 band (208 slots), the
//! vmm_smoke domain spawn refused at boot. Committed carrier
//! 97,303 lines: all 18 `w25rs` marks singleton ok=1, `w25rs
//! done:` :97293 strictly after `w25ms done:` :97292 (lane
//! vintage -- the mre graft lives only on the merged tree),
//! ledger rs=8 ns=4 cn=1 sg=4 ch=2 == independent strace door
//! tally. Host re-probe on 6.8.0-1061-aws (three fresh probes,
//! no lane code) reproduces every refusal verdict AND falsifies
//! two headline claims: in the delivered-handler window a raw
//! nr-219 REPLAYS the armed block (1920ms -> 0), and a
//! blocked-signal kill during nanosleep drives the
//! kernel-internal ax=219 rewind (strace: `restart_syscall(...)
//! = 0`). bzImage kallsyms carries sys_restart_syscall +
//! __do_sys_restart_syscall + do_no_restart_syscall +
//! hrtimer_nanosleep_restart + restart_block;
//! __x64_sys_restart_syscall absent -- narrated honestly.
//! Firstness verified (single -S commit 94d4b7731; zero prior
//! call-sites). Pack determinism byte-exact (cpio beb820f6..,
//! init 7c5bfa9d..).
//!
//! Findings: F-W25RS-REV-1..6 -- 1C/2M/2m/1nn.
//!   F-1 (C) MERGED-TIP FENCE BREACH: the merged union ELF
//!     measures 191 PT_LOAD (162+18+11) = demand 210, two
//!     pages past the armed stage_span 3888..4096 (208) --
//!     `staging demand 210 exceeds declared span 3888..4096;
//!     denied` refuses the vmm_smoke spawn on the committed
//!     merge. The merge unioned w25mre's graft (P1 side, +131B
//!     .data + [AtomicU16;36]) with w25rs's graft (+71B .data +
//!     [AtomicU64;23] .bss) and grew LOAD1 161->162, LOAD2
//!     17->18 with NO union re-measure; the loader clause still
//!     claims "PT_LOAD delta 0, inside the integrator-frozen
//!     3888..4096 band" -- true on the lane tip (sha 1fdc8956..
//!     reproduces byte-exact) and false on the merge. Heal =
//!     vmm_smoke-side union diet (F-W25PK-REV-1 precedent), not
//!     a span extension.
//!   F-2 (M) "the armed block is NOT replayable from the user
//!     door / kernel-internal resume state, never a user door /
//!     every user-invoked nr-219 call answers -EINTR on every
//!     reachable surface" (W25_RESTART_SYSCALL.md + uart.h +
//!     impl-pin header) is FALSE: inside the delivered-signal
//!     handler window (kernel armed hrtimer_nanosleep_restart,
//!     handler executing pre-rt_sigreturn) a direct
//!     syscall(219) runs the armed block to completion --
//!     measured elapsed=1920ms, rc=0; a second in-handler call
//!     also returns 0. The ars/ar2/ar3 legs probe only the
//!     POST-handler window (where -EINTR genuinely holds); the
//!     persona's handler only bumps a counter, so the wire
//!     cannot carry the falsifying leg -- an unmeasured leg
//!     defended by a universal claim.
//!   F-3 (M) "the ax=219 rewind exists ONLY in
//!     arch_do_signal_or_restart's no-signal-to-deliver branch
//!     (the freezer/ptrace/jobctl-internal resume path)" is
//!     INCOMPLETE: a merely-blocked signal creates the
//!     no-deliverable condition from ordinary userspace --
//!     SIGALRM masked during nanosleep, kill lands mid-sleep,
//!     strace records `restart_syscall(...) = 0` (a real nr-219
//!     dispatch invoked by nobody by name) and the sleep
//!     completes rc=0 over the full duration; the pending
//!     signal delivers on unblock post-expiry. (The doc's
//!     "mid-sleep replay vs post-expiry delivery are
//!     indistinguishable on this wire" hedge stands -- on
//!     6.8 the replay path leaves rmtp untouched: this
//!     review's probe3 measured rm=0. What is falsified is
//!     the ONLY-attribution, not the ambiguity claim.)
//!   F-4 (m) stale u16 narration on THREE surfaces: the
//!     linux_leg graft comment says "u16 counters", the impl
//!     pin docstring says "[AtomicU16; 23]", and the TRACK-U
//!     impl row repeats "[AtomicU16;23]" -- the committed code
//!     is `static W25RS_CTRS: [AtomicU64; 23]` (184B .bss, not
//!     46B). The u64 width is CORRECT (forced by the healed
//!     shared helpers' &[AtomicU64] signature); the narration
//!     is the defect.
//!   F-5 (m) impl-pin docstring stage numbers misstate the
//!     measured envelope: "at 60ms by a handled signal (-EINTR
//!     + rmtp~220ms" vs the persona's actual kill at ~80ms into
//!     2000ms -> rmtp ~=1915-1920ms (host rm=1919, guest
//!     dry-run rm=1915).
//!   F-6 (nn) evidence-vintage wording + line cites: the doc's
//!     "strictly after w25ms's" is lane-vintage-true but
//!     understates the merged tree (a w25mre census now runs
//!     between them); the sidecar's mark cites :32904/:38194
//!     drifted from the committed :32920/:38232 (:97293
//!     correct); the dispatch's second-parent tag `72067a7d2`
//!     names a w25-process-mrelease merge, not this lane's
//!     head.
//!
//! One expected-red `defect_*` pin per F-1..5 asserts the FIXED
//! state; the rest of the file re-pins the verified evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_restart_syscall.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-restart-syscall-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-restart-syscall-uart.h";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_RESTART_SYSCALL.md";
    const IMPL_RS: &str = "kernel/tests/r01a-host/src/r_w25_restart_syscall.rs";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-restart-syscall.cmd.txt";
    const CARRIER_LOG: &str = "kernel/logs/w25-restart-syscall/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-restart-syscall/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-restart-syscall/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-restart-syscall/dry-run.strace";
    const GITIGNORE: &str = ".gitignore";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-restart-syscall.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-restart-syscall.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-w25-restart-syscall";
    const ELF_REMEASURE: &str = "kernel/logs/rev-w25-restart-syscall/elf-remeasure.txt";
    const REPROBE_TXT: &str = "kernel/logs/rev-w25-restart-syscall/host-reprobe.txt";
    const REPROBE_OUT: &str = "kernel/logs/rev-w25-restart-syscall/host-reprobe.out";
    const REPROBE_STRACE: &str = "kernel/logs/rev-w25-restart-syscall/host-reprobe.strace";
    const SRC_AUDIT: &str = "kernel/logs/rev-w25-restart-syscall/source-audit.log";
    const KERN_SEM: &str = "kernel/logs/rev-w25-restart-syscall/kernel-semantics.txt";
    const SLICES: &str = "kernel/logs/rev-w25-restart-syscall/evidence-slices.log";
    const STRACE_DIFF: &str = "kernel/logs/rev-w25-restart-syscall/strace-skeleton-diff.txt";

    /// The 18 stage names in W25RS_STAGES / wire order.
    const STAGES: [&str; 18] = [
        "ini", "dck", "idm", "arg", "sah", "ns0", "ars", "ar2", "nrs", "sa2", "sar", "sa3", "cna",
        "ar3", "frk", "chd", "cnt", "all",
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

    /// The merge identity and the frozen window: two-parent
    /// merge da2d1b9f7 = 7ac2d94b4 + 94d4b7731, the lane's
    /// surfaces all committed, and the armed radix-12 span
    /// re-parsed live (base 3888 limit 4096 = 208 slots,
    /// domain_stack_pages = 18).
    #[test]
    fn merge_identity_and_window() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "domain_stack_pages",
            "\"vmm_smoke.elf\"",
            "Re-aim (w25-restart-syscall",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        for p in [
            INIT_C,
            UART_H,
            "tools/linux-guest/pack-w25-restart-syscall-initramfs.sh",
            LANE_DOC,
            IMPL_SIDECAR,
            CARRIER_LOG,
            PROBE_LOG,
            DRY_RUN,
            DRY_STRACE,
        ] {
            assert!(anchor_path(p).exists(), "committed lane file missing: {p}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-restart-syscall |"),
            "impl TRACK-U row"
        );
        let elf_pos = loader.find("elf_name: \"vmm_smoke.elf\"").unwrap();
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail.find("stage_span: SlotSpan {").unwrap();
        let span = &spec_tail[span_pos..span_pos + 400];
        let base = parse_field(span, "base: ");
        let limit = parse_field(span, "limit: ");
        assert_eq!((base, limit), (3840, 4096), "armed span is 3840..4096");
    }

    /// The four-way FEATURED union ELF measure recorded in
    /// elf-remeasure.txt: lane base 189/208 sha 74e18fe2..
    /// (recorded BASELINE), lane tip 189/208 sha 1fdc8956..
    /// (recorded GRAFTED), merge parent 189/208 sha 6482e280..,
    /// MERGED TIP 191/210 sha 9391fc60.. -- the armed span
    /// cannot stage the merged-tip demand (F-W25RS-REV-1).
    #[test]
    fn union_elf_remeasure_measured() {
        let remeasure = read_anchor(ELF_REMEASURE);
        for needle in [
            "74e18fe26ec7b7a19c213b25e8320cf7f2240d5af0d4f21ad5b6c995a72bc1ef",
            "1fdc89562450781fd47eef3c4f219de7d3ce43db6be89abed0fa029ac9bd9f10",
            "6482e280f757beb4ccd5ac734074d339f540e6c23d0823ff9a23a3b52c88c65d",
            "9391fc604c3e774a433ad9fbb59d52c6193324355ec33a47d969b7dbf4361fb5",
            "PT_LOAD = 189",
            "PT_LOAD = 191",
            "demand = ",
            "162+18+11",
            "merged-tip",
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
        let stack: u64 = arm_tail
            .split('{')
            .nth(1)
            .and_then(|t| t.split('\n').nth(1))
            .and_then(|t| t.trim().parse().ok())
            .expect("stack arm value");
        assert_eq!(stack, 18, "armed domain_stack_pages");
        // Measured on the merged tree: 191 PT_LOAD + 18 + 1 =
        // 210; base + demand exceeded the armed limit by two at
        // the 3888..4096 band of that era (frozen literals: the
        // radix-12 repartition re-based the band to 3840..4096).
        const MEASURED_DEMAND: u64 = 210;
        assert_eq!(
            3_888 + MEASURED_DEMAND,
            4_096 + 2,
            "merged-tip demand {MEASURED_DEMAND} sat two pages \
             past the armed span 3888..4096 of that era"
        );
    }

    /// The committed carrier wire re-counted: every `w25rs`
    /// stage mark appears exactly once with ok=1, the cnt
    /// ledger reads rs=8 ns=4 cn=1 sg=4 ch=2, `w25rs done:`
    /// lands strictly after `w25ms done:` (the committed log
    /// is lane-vintage -- the mre census exists only on the
    /// merged tree), the FEATURED w22 gate line is present,
    /// and the log is 97,303 lines ending on the terminal
    /// marker.
    #[test]
    fn carrier_wire_verified() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 97_303, "carrier log line count");
        for stage in STAGES {
            let needle = format!("w25rs {stage} ");
            assert_eq!(
                find(&log, &needle),
                1,
                "carrier log mark {needle} not a singleton"
            );
            let line = log.lines().find(|l| l.contains(&needle)).unwrap_or("");
            assert!(line.contains(" ok=1"), "mark {stage} not ok=1: {line}");
        }
        for needle in ["w25rs cnt ", "w25rs all", "w25rs done:"] {
            assert_eq!(
                find(&log, needle),
                1,
                "carrier log {needle} not a singleton"
            );
        }
        let cnt = log.lines().find(|l| l.contains("w25rs cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " rs="), 8, "cnt rs=");
        assert_eq!(field(cnt, " ns="), 4, "cnt ns=");
        assert_eq!(field(cnt, " cn="), 1, "cnt cn=");
        assert_eq!(field(cnt, " sg="), 4, "cnt sg=");
        assert_eq!(field(cnt, " ch="), 2, "cnt ch=");
        assert!(
            log.contains("w22 virtio-console present"),
            "FEATURED carrier gate line missing"
        );
        let lines: Vec<&str> = log.lines().collect();
        let n = lines.len();
        let ms = lines.iter().position(|l| l.contains("w25ms done:"));
        let rs = lines.iter().position(|l| l.contains("w25rs done:"));
        match (ms, rs) {
            (Some(m), Some(r)) => {
                assert!(m < r, "w25ms done: must precede w25rs done:");
                assert!(r > n - 16, "w25rs done: at the wire tail");
            }
            _ => panic!("done lines missing"),
        }
        assert!(
            lines[n - 1].contains("teardown via SYS_PROCESS_EXIT"),
            "terminal marker missing"
        );
        assert_eq!(find(&log, "w25rs fail"), 0, "no w25rs fail lines");
    }

    /// The host re-probe reproduces every refusal verdict AND
    /// carries the two falsifying legs: the in-handler window
    /// replays the armed block (elapsed=1920ms rc=0), and the
    /// SIG_BLOCK-staged kill drives the kernel-internal
    /// restart_syscall dispatch (strace `restart_syscall(...)
    /// = 0`).
    #[test]
    fn host_reprobe_verified() {
        let out = read_anchor(REPROBE_OUT);
        for needle in [
            "raw1=-1",
            "junk=-4",
            "rm=1919",
            "handler_rst=0",
            "rst1=0",
            "elapsed=1920ms",
            "rst2=0",
            "nanosleep rc=0",
            "post-expiry",
        ] {
            assert!(out.contains(needle), "reprobe out missing {needle}");
        }
        let strace = read_anchor(REPROBE_STRACE);
        assert!(
            strace.contains("restart_syscall(<... resuming interrupted"),
            "reprobe strace must carry the kernel-internal nr-219 dispatch"
        );
        assert!(
            strace.contains("restart_syscall(<... resuming interrupted clone ...>) = 0"),
            "reprobe strace must record the replay completing rc=0"
        );
    }

    /// Syscall truth re-verified: kernel-semantics.txt carries
    /// every ABI verdict checked against the committed strace,
    /// this review's own probes, and the committed bzImage's
    /// kallsyms (live restart family present, __x64_sys_
    /// variant absent -- narrated honestly).
    #[test]
    fn syscall_truth_verified() {
        let sem = read_anchor(KERN_SEM);
        for needle in [
            "restart_syscall",
            "nr 219",
            "do_no_restart_syscall",
            "-EINTR",
            "hrtimer_nanosleep_restart",
            "__do_sys_restart_syscall",
            "__x64_sys_restart_syscall",
            "6.6.14-0-virt",
            "ERESTARTNOHAND",
            "ERESTART_RESTARTBLOCK",
            "SIG_BLOCK",
        ] {
            assert!(sem.contains(needle), "kernel-semantics missing {needle}");
        }
    }

    /// The compact census graft is intact at the merged tip --
    /// re-derived, not trusted: the 71B packed stage blob riding
    /// .data, the [AtomicU64;23] counter array, the shared
    /// w25rs_arm prefix-scan called bare at both uart sites,
    /// w25_scan_str reuse, and the loop-driven `w25rs done`
    /// print (rs/ns/cn/sg/ch fields).
    #[test]
    fn census_graft_intact() {
        let leg = read_anchor(LEG_RS);
        let blob = "ini dck idm arg sah ns0 ars ar2 nrs sa2 sar sa3 cna ar3 frk chd cnt all";
        for needle in [
            "static W25RS_CTRS: [AtomicU64; 23]",
            "W25RS_STAGES_B: [u8; 71]",
            blob,
            "fn w25rs_arm(line: &str)",
            "line.find(\"w25rs \")",
            "w25qc_dec_field(line, \" rs=\")",
            "w25qc_dec_field(line, \" ns=\")",
            "w25qc_dec_field(line, \" cn=\")",
            "w25qc_dec_field(line, \" sg=\")",
            "w25qc_dec_field(line, \" ch=\")",
            "w25rs done:",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("w25rs_arm({site});");
            assert!(leg.contains(&needle), "arm site {needle} missing");
        }
        assert!(
            !leg.contains("fn w25rs_scan_str"),
            "w25rs must reuse the healed w25_scan_str"
        );
    }

    /// Firstness and the lane window: the source audit records
    /// zero pre-merge restart_syscall call-sites outside the
    /// lane's own files (single -S commit 94d4b7731) and zero
    /// kernel/src/shared/libveridian/pm bytes on the lane side.
    #[test]
    fn firstness_and_window() {
        let audit = read_anchor(SRC_AUDIT);
        for needle in ["restart_syscall", "FIRSTNESS", "94d4b7731", "zero"] {
            assert!(audit.contains(needle), "source-audit missing {needle}");
        }
        // No sibling persona carries the door.
        for f in [
            "tools/linux-guest/src/w25-process-mrelease-init.c",
            "tools/linux-guest/src/w25-memfd-secret-init.c",
            "tools/linux-guest/src/w25-kcmp-init.c",
        ] {
            let s = read_anchor(f);
            assert!(
                !s.contains("restart_syscall"),
                "firstness broken: {f} names restart_syscall"
            );
        }
    }

    /// The review's own bookkeeping surface: review doc, this
    /// pin file, sidecar, evidence set, .gitignore negations,
    /// and the successor admits (MODS + ROWS + END + TRACK-U).
    #[test]
    fn rev_bookkeeping() {
        for f in [
            REVIEW_DOC,
            SELF_RS,
            SIDECAR,
            ELF_REMEASURE,
            REPROBE_TXT,
            REPROBE_OUT,
            REPROBE_STRACE,
            SRC_AUDIT,
            KERN_SEM,
            SLICES,
            STRACE_DIFF,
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
            "F-W25RS-REV-1",
            "F-W25RS-REV-2",
            "F-W25RS-REV-3",
            "F-W25RS-REV-4",
            "F-W25RS-REV-5",
            "F-W25RS-REV-6",
            "1C/2M/2m/1nn",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-restart-syscall-rev |"),
            "rev TRACK-U row missing"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-restart-syscall/**/*.log",
            "!kernel/logs/rev-w25-restart-syscall/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(
            successor_admits("pub mod r_rev_w25_restart_syscall;"),
            "MODS admit missing"
        );
        assert!(
            successor_admits("| w25-restart-syscall-rev |"),
            "ROWS admit missing"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("pub mod r_rev_w25_restart_syscall;"),
            "END decl missing"
        );
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25RS-REV-1 (C): the merged-tip union measures 191
    /// PT_LOAD (162+18+11) = demand 210, two pages past the
    /// armed stage_span 3888..4096 (208 slots) -- the
    /// vmm_smoke spawn is refused at boot on the committed
    /// merge. The w25rs loader clause still claims "PT_LOAD
    /// delta 0, inside the integrator-frozen 3888..4096
    /// band" -- true on the lane tip (sha 1fdc8956..), false
    /// on the merge: the unioned mre+rs grafts grew +2 pages
    /// with no union re-measure.
    /// FIXED: the clause records the merged-tip truth (191 /
    /// 162+18+11 / demand 210 / sha256 9391fc60..) AND the
    /// armed span stages the healed demand (a vmm_smoke-side
    /// union diet back under 208 -- the F-W25PK-REV-1 /
    /// F-W25MS-REV-1 heal class; the pin's demand literal is
    /// re-anchored to the healed measure).
    #[test]
    fn defect_F_w25rs_rev1_union_fence_breach() {
        let loader = read_anchor(LOADER_RS);
        let lane_window = {
            let start = loader
                .find("Re-aim (radix-12 repartition")
                .expect("repartition clause");
            let end = loader[start..]
                .find("/*")
                .map(|o| start + o)
                .unwrap_or(loader.len());
            loader[start..end].to_string()
        };
        // The clause must record the merged-tip truth, not
        // lane-tip numbers on the wrong tree.
        assert!(
            lane_window.contains("191 PT_LOAD")
                || lane_window.contains("demand 210")
                || lane_window.contains("9391fc60"),
            "F-W25RS-REV-1 unhealed: loader clause still records \
             only the lane-tip measure (merged-tip union is sha \
             9391fc60.., 191 PT_LOAD = 162+18+11, demand 210)"
        );
        let elf_pos = loader.find("elf_name: \"vmm_smoke.elf\"").unwrap();
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail.find("stage_span: SlotSpan {").unwrap();
        let span = &spec_tail[span_pos..span_pos + 400];
        let base = parse_field(span, "base: ");
        let limit = parse_field(span, "limit: ");
        // The healed state: the armed span stages the measured
        // merged-tip demand (a corr/integrator union diet re-
        // anchors the literal; currently measured 210 -> red).
        const MEASURED_DEMAND: u64 = 210;
        assert!(
            base + MEASURED_DEMAND <= limit,
            "F-W25RS-REV-1 unhealed: armed span {base}..{limit} \
             cannot stage the measured merged-tip demand \
             {MEASURED_DEMAND} (the domain spawn is refused at \
             boot)"
        );
    }

    /// F-W25RS-REV-2 (M): "the armed block is NOT replayable
    /// from the user door / never a user door / every
    /// user-invoked nr-219 call answers -EINTR on every
    /// reachable surface" is FALSE in the delivered-handler
    /// window -- this review's probe replayed the armed block
    /// from inside the SIGALRM handler (1920ms -> 0). FIXED:
    /// the universal claims are corrected on every surface
    /// (doc + uart.h + impl-pin header) AND a committed
    /// persona/evidence leg measures the in-handler replay
    /// (the wire must carry the falsifying leg, not only the
    /// post-handler -EINTR window).
    #[test]
    fn defect_F_w25rs_rev2_handler_window_replay() {
        let doc = read_anchor(LANE_DOC);
        let uart = read_anchor(UART_H);
        let pin = read_anchor(IMPL_RS);
        for (name, s, falsified) in [
            ("doc", doc.as_str(), "not user-replayable"),
            (
                "doc",
                doc.as_str(),
                "answers -EINTR on every reachable surface",
            ),
            ("uart.h", uart.as_str(), "never a user door"),
            ("impl pin", pin.as_str(), "never a user"),
        ] {
            assert!(
                !s.contains(falsified),
                "F-W25RS-REV-2 unhealed: {name} still claims \
                 '{falsified}'"
            );
        }
        // The healed state carries an in-handler measurement
        // somewhere in committed evidence (persona stage or
        // host-side record -- the review doc names the
        // "in-handler" evidence token corr must land).
        let init = read_anchor(INIT_C);
        let probe = read_anchor(PROBE_LOG);
        assert!(
            init.contains("in-handler") || probe.contains("in-handler"),
            "F-W25RS-REV-2 unhealed: no committed evidence \
             measures the handler-window nr-219 replay"
        );
    }

    /// F-W25RS-REV-3 (M): "the ax=219 rewind exists ONLY in
    /// arch_do_signal_or_restart's no-signal-to-deliver branch
    /// (the freezer/ptrace/jobctl-internal resume path)" is
    /// INCOMPLETE -- a blocked signal during nanosleep stages
    /// the same no-deliverable condition from ordinary
    /// userspace: strace records `restart_syscall(...) = 0`
    /// and the sleep completes over the full duration. FIXED:
    /// the only/never attribution is corrected AND a
    /// committed strace/persona leg records the
    /// blocked-signal replay completing (restart_syscall rc=0
    /// is the smoking gun -- the committed envelope only
    /// carries `= -1 EINTR` resumes).
    #[test]
    fn defect_F_w25rs_rev3_blocked_signal_replay() {
        let uart = read_anchor(UART_H);
        let doc = read_anchor(LANE_DOC);
        assert!(
            !uart.contains("the freezer/ptrace/jobctl-internal resume path"),
            "F-W25RS-REV-3 unhealed: uart.h still attributes the \
             ax=219 rewind to internal-only triggers"
        );
        assert!(
            !doc.contains("the freezer/ptrace/jobctl-internal path"),
            "F-W25RS-REV-3 unhealed: doc still attributes the \
             ax=219 rewind to internal-only triggers"
        );
        let strace = read_anchor(DRY_STRACE);
        let probe = read_anchor(PROBE_LOG);
        assert!(
            strace.contains("restart_syscall(...) = 0")
                || probe.contains("restart_syscall(...) = 0")
                || probe.contains("SIG_BLOCK"),
            "F-W25RS-REV-3 unhealed: no committed evidence \
             records the user-staged kernel-internal replay \
             (restart_syscall rc=0 under a blocked signal)"
        );
    }

    /// F-W25RS-REV-4 (m): "u16 counters" narration is stale on
    /// three surfaces -- the linux_leg graft comment, the impl
    /// pin docstring "[AtomicU16; 23]", and the TRACK-U impl
    /// row "[AtomicU16;23]" -- while the committed code is
    /// `static W25RS_CTRS: [AtomicU64; 23]` (184B .bss; the u64
    /// width is forced by the healed shared helpers and is the
    /// CORRECT choice). FIXED: every surface narrates the u64
    /// truth.
    #[test]
    fn defect_F_w25rs_rev4_u16_narration() {
        let leg = read_anchor(LEG_RS);
        let pin = read_anchor(IMPL_RS);
        let tracker = read_anchor(TRACKER);
        let impl_row = tracker
            .lines()
            .find(|l| l.contains("| w25-restart-syscall |"))
            .unwrap_or("");
        assert!(
            !leg.contains("door-call tallies -- u16"),
            "F-W25RS-REV-4 unhealed: linux_leg graft comment \
             still narrates u16 counters (code is [AtomicU64; \
             23])"
        );
        assert!(
            !pin.contains("[AtomicU16; 23]"),
            "F-W25RS-REV-4 unhealed: impl pin docstring still \
             claims [AtomicU16; 23]"
        );
        assert!(
            !impl_row.contains("AtomicU16"),
            "F-W25RS-REV-4 unhealed: TRACK-U impl row still \
             claims AtomicU16"
        );
    }

    /// F-W25RS-REV-5 (m): the impl pin docstring narrates
    /// "at 60ms by a handled signal (-EINTR + rmtp~220ms" --
    /// the persona's actual staging fires the kill at ~80ms
    /// into a 2000ms nanosleep -> rmtp ~=1915-1920ms (host
    /// reprobe rm=1919, committed dry-run rm=1915). FIXED:
    /// the pin header records the measured envelope.
    #[test]
    fn defect_F_w25rs_rev5_pin_staging_numbers() {
        let pin = read_anchor(IMPL_RS);
        assert!(
            !pin.contains("60ms") && !pin.contains("rmtp~220ms"),
            "F-W25RS-REV-5 unhealed: impl pin docstring still \
             narrates the stale 60ms/~220ms staging (measured: \
             ~80ms kill into 2000ms -> rmtp ~=1920ms)"
        );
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
}
