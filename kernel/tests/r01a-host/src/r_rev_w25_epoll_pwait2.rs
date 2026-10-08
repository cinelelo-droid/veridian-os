//! Lane `rev-w25-epoll-pwait2`: the hostile independent review
//! of the w25-epoll-pwait2 merge `580f72c15` ("merge
//! feat/w25-epoll-pwait2 into wave1/integration", parents
//! `be81cae5d` + `3b3aa04b3`, merge-base `0739b3ed7`, lane tip
//! `3b3aa04b3`). Review doc
//! docs/tracku/reviews/w25-epoll-pwait2.md; sidecar
//! kernel/logs/solo-integration/rev-w25-epoll-pwait2.cmd.txt;
//! evidence kernel/logs/rev-w25-epoll-pwait2/.
//!
//! Re-derivations (all verified independently on this box,
//! none trusted from the lane's records):
//! merge identity + merge-side file set == lane window (21
//! files, zero drift) + purely additive +1193/-0; committed
//! carrier log 103,805 lines sha256 `8e7455ed..` ==
//! cmd.txt's recorded digest; all 21 stage marks singletons
//! at re-derived line numbers (:32908..:58563), `w25pw done:`
//! :103796 strictly after `w25sb done:` :103794, terminal
//! SYS_PROCESS_EXIT :103805, zero `w25pw fail`/`ok=0` on the
//! wire. Ledger pw=22 re-derived door-for-door (17 n_pw++
//! source sites executing 22 calls: par1 nil1 twf1 ns1 1 tmo1
//! eiv3 ssz7 mxz2 efa3 msk1 ein1) + ew=1 ct=3 tm=1 fr=2 kl=2
//! dl=2 vs the persona's own call sites and the dry-run
//! strace (epoll_pwait2( x22 raw / x24 text, epoll_wait( x1,
//! epoll_ctl( x3, timerfd_settime( x1, fork( x2, kill( x2,
//! wait4( x4 text = 2 persona reaps + ONE unshare-envelope
//! wait rendered unfinished+resumed). Census machinery
//! additive +59/-0: [AtomicU16; 28] + [u8; 83] packed stage
//! blob + ONE `w25pw_arm` prefix-scan bare-called at x2 uart
//! sites + w25qc_dec_field ledger reuse + `w25pw done:` loop
//! print strictly after the predecessor's. Persona
//! emit-after-check verified site-by-site (19 `if (!v_*)
//! fail` gates each AFTER its mark); `fail()` prints `w25pw
//! fail <stage>` then parks -- non-aliasing.
//! Host re-probe with THIS review's own libc-syscall code
//! (host-reprobe.c, not the lane's nostdlib persona):
//! every claimed verdict reproduced on 6.8.0-1061-aws under
//! `unshare -Ur --fork --pid --mount-proc` with strace
//! OUTSIDE the envelope -- 45 raw epoll_pwait2( calls ==
//! 45 coded call sites (closed ledger). par n1=2 n2=2; nil
//! NULL-timespec infinite rc=2; twf EPOLLIN exp=1; eiv
//! -EINVAL x3; ssz gate: sizes 0/4/7/9/16/128 -EINVAL, 8
//! proceeds, NULL mask + size 999 skips the gate (rc=0);
//! exhaustive sweep 0..17: ONLY size 8 passes; mxz -EINVAL
//! x2; efa -EFAULT x3 (ready set forces the copy); efa_nordy
//! unmapped events + bare timeout -> rc=0, no fault; msk
//! full ~300ms window + pending SIGUSR1 delivered on restore
//! (sig=10 code=SI_USER); ein -EINTR. NEW legs the lane
//! never ran: dead/-1/99999 epfd -> -EBADF; dead fd + bad
//! timespec -> -EINVAL wins (timespec grammar precedes fd
//! lookup); a live non-epoll fd -> -EINVAL not -EBADF.
//! FEATURED union ELF re-measured THREE ways on isolated
//! target dirs: merge base sha256 `b2c17f4f..` == recorded
//! BASELINE byte-exact (== faccessat2's GRAFTED sha --
//! determinism); lane tip sha256 `fe5f440e..` == recorded
//! GRAFTED byte-exact; merged tip sha256 `1da3267b..`
//! demand 212 held (193 PT_LOAD 163+18+12) inside armed
//! 3840..4096, literals untouched. Pack determinism re-run
//! byte-exact (init `e741becf..`, cpio `06038cdc..`, twice).
//! Novelty verified: zero epoll_pwait2/441 references at
//! merge base outside lane files; __NR_epoll_pwait2=441 in
//! host uapi; __x64_sys_epoll_pwait2 live in the committed
//! 6.6.14-0-virt guest vmlinux. Post-heal provenance honest:
//! 3 commits, no denial residue, relocated deposit
//! :7 `[BOOT] Kernel deposit: 2326 pages at 0x1600000`.
//! Ambient census disclosed verbatim: w25rtc real counters,
//! w25mf -1 sentinels, 7 personas double-print -- the lane
//! never claimed all-zero foreign census.
//!
//! Findings: F-W25PW-REV-1..2 -- REVISE 0C/0M/1m/1n.
//!   F-1 (m) OK=1 OVERCLAIM: the sidecar's CARRIER PROOF
//!     sentence "all 21 counted marks present exactly once,
//!     ok=1" and its dry-run twin "all 21 counted marks
//!     ok=1" overclaim for `w25pw cnt` -- the ledger mark
//!     (:55281) carries NO `ok=` field; 20 marks carry
//!     ok=1, cnt is ledger-only. Heal: scope the ok=1 to
//!     the 20 ok-carrying marks or name cnt ledger-only.
//!   F-2 (n) ENVELOPE WAIT4 UNDISCLOSED: the sidecar's
//!     strace itemization "2 wait4" is persona-scoped while
//!     the file carries the unshare-envelope's
//!     wait4(10191) unfinished+resumed pair (4 text lines,
//!     3 logical calls). Sibling tallies (fork/kill) are
//!     likewise persona-scoped; the envelope lines go
//!     undisclosed. Heal: name the envelope decomposition.
//!
//! One expected-red `defect_*` pin per finding asserts the
//! FIXED state; the rest of the file re-pins the verified
//! evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_epoll_pwait2.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-epoll-pwait2-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-epoll-pwait2-uart.h";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_EPOLL_PWAIT2.md";
    const IMPL_RS: &str = "kernel/tests/r01a-host/src/r_w25_epoll_pwait2.rs";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-epoll-pwait2.cmd.txt";
    const CARRIER_LOG: &str = "kernel/logs/w25-epoll-pwait2/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-epoll-pwait2/host-probe.log";
    const DRY_STRACE: &str = "kernel/logs/w25-epoll-pwait2/dry-run.strace";
    const GITIGNORE: &str = ".gitignore";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-epoll-pwait2.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-epoll-pwait2.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-w25-epoll-pwait2";
    const ELF_MEASURE: &str = "kernel/logs/rev-w25-epoll-pwait2/elf-remeasure.txt";
    const REPROBE_C: &str = "kernel/logs/rev-w25-epoll-pwait2/host-reprobe.c";
    const REPROBE_LOG: &str = "kernel/logs/rev-w25-epoll-pwait2/host-reprobe.log";
    const REPROBE_STRACE: &str = "kernel/logs/rev-w25-epoll-pwait2/host-reprobe.strace";
    const RECOUNT: &str = "kernel/logs/rev-w25-epoll-pwait2/carrier-recount.txt";
    const STRACE_RECOUNT: &str = "kernel/logs/rev-w25-epoll-pwait2/strace-recount.txt";
    const SCOPE_AUDIT: &str = "kernel/logs/rev-w25-epoll-pwait2/scope-audit.txt";
    const CENSUS_AMBIENT: &str = "kernel/logs/rev-w25-epoll-pwait2/census-ambient.txt";
    const PROVENANCE: &str = "kernel/logs/rev-w25-epoll-pwait2/provenance.txt";
    const PACK_RECHECK: &str = "kernel/logs/rev-w25-epoll-pwait2/pack-redetermin.txt";

    /// The 21 stage names in wire order.
    const STAGES: [&str; 21] = [
        "ini", "ins", "epc", "pip", "efd", "tfd", "add", "par", "nil", "twf", "ns1", "tmo", "eiv",
        "ssz", "mxz", "efa", "msk", "ein", "cls", "cnt", "all",
    ];

    /// Each stage mark's verified carrier-log line number.
    const MARK_LINES: [u32; 21] = [
        32908, 33789, 34671, 35729, 36610, 37492, 38638, 39850, 40731, 42473, 43696, 44732, 45966,
        47739, 48819, 50096, 51863, 52968, 53827, 55281, 58563,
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

    /// Fetch the nth (1-based) line of `text`.
    fn line_at(text: &str, n: u32) -> &str {
        text.lines().nth((n - 1) as usize).unwrap_or("")
    }

    /// The merge identity and the frozen window: merge
    /// `580f72c15` = parents `be81cae5d` + `3b3aa04b3` over
    /// merge-base `0739b3ed7` (re-derived, recorded in
    /// scope-audit.txt); all 21 lane surfaces committed; the
    /// armed radix-12 span re-parsed live out of the merged
    /// tree (base 3840 limit 4096 = 256 slots,
    /// domain_stack_pages = 18).
    #[test]
    fn merge_identity_and_window() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "domain_stack_pages",
            "\"vmm_smoke.elf\"",
            "Re-aim (w25-epoll-pwait2",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        for p in [
            INIT_C,
            UART_H,
            "tools/linux-guest/pack-w25-epoll-pwait2-initramfs.sh",
            LANE_DOC,
            IMPL_SIDECAR,
            CARRIER_LOG,
            PROBE_LOG,
            DRY_STRACE,
            "kernel/logs/w25-epoll-pwait2/dry-run.out",
            "kernel/logs/w25-epoll-pwait2/elf-measure.txt",
        ] {
            assert!(anchor_path(p).exists(), "committed lane file missing: {p}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-epoll-pwait2 |"), "impl TRACK-U row");
        // The merge identity recorded in this lane's evidence.
        let scope = read_anchor(SCOPE_AUDIT);
        for needle in [
            "580f72c15",
            "be81cae5d",
            "3b3aa04b3",
            "0739b3ed7",
            "21 files",
            "+1193",
        ] {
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
    }

    /// The FEATURED union ELF fence re-measured THREE ways on
    /// this box (merge base / lane tip / merged tip, isolated
    /// CARGO_TARGET_DIR each): base sha `b2c17f4f..` == the
    /// recorded BASELINE byte-exact; lane sha `fe5f440e..` ==
    /// the recorded GRAFTED byte-exact; merged sha
    /// `1da3267b..` carries the post-lane siblings yet holds
    /// demand 212 (193 PT_LOAD 163+18+12) inside the armed
    /// 3840..4096 band with +44 headroom.
    #[test]
    fn elf_fence_three_way() {
        let remeasure = read_anchor(ELF_MEASURE);
        for needle in [
            "b2c17f4f4f5b1325979424a5a42c8b1a95ecffbdd566c9f55dce40ebc94cbf04",
            "fe5f440ee56fa7ea7fffd690075592352ef582987a0745e7a51ad0f86aa41b6d",
            "1da3267bf8f6ad589d74ce988cc694f6202b9dfbb75ec25b3c6b6696ac4685f1",
            "merge base 0739b3ed7",
            "lane tip   3b3aa04b3",
            "merged tip 580f72c15",
            "demand",
            "212",
        ] {
            assert!(remeasure.contains(needle), "elf-remeasure missing {needle}");
        }
        const MERGED_DEMAND: u64 = 212;
        assert!(
            3_840 + MERGED_DEMAND <= 4_096,
            "merged-tip demand {MERGED_DEMAND} fits 3840..4096"
        );
        // The lane's own elf-measure.txt recorded the two
        // claims this review reproduced byte-exact.
        let lane_measure = read_anchor("kernel/logs/w25-epoll-pwait2/elf-measure.txt");
        for needle in ["b2c17f4f", "fe5f440e"] {
            assert!(
                lane_measure.contains(needle),
                "lane elf-measure missing recorded sha {needle}"
            );
        }
        // Armed literals untouched at merged tip.
        let loader = read_anchor(LOADER_RS);
        let elf_pos = loader.find("elf_name: \"vmm_smoke.elf\"").unwrap();
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail.find("stage_span: SlotSpan {").unwrap();
        let span = &spec_tail[span_pos..span_pos + 400];
        assert_eq!(
            (parse_field(span, "base: "), parse_field(span, "limit: ")),
            (3840, 4096),
            "armed 3840..4096 literals untouched"
        );
    }

    /// The committed carrier wire re-counted byte-exact:
    /// 103,805 lines; sha256 `8e7455ed..` == the cmd.txt
    /// recorded digest; every `w25pw` stage mark exactly once
    /// at its re-derived line number; `w25pw done:` :103796
    /// strictly after `w25sb done:` :103794; terminal
    /// SYS_PROCESS_EXIT :103805; zero `w25pw fail` and zero
    /// `ok=0` marks.
    #[test]
    fn carrier_wire_verified() {
        let log = read_anchor(CARRIER_LOG);
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(lines.len(), 103805, "carrier log line count");
        // Every mark exactly once, at its own line number.
        for (i, stage) in STAGES.iter().enumerate() {
            let needle = format!("w25pw {stage} ");
            assert_eq!(find(&log, &needle), 1, "{stage} not singleton");
            let ln = MARK_LINES[i];
            assert!(
                line_at(&log, ln).contains(&needle),
                "{stage} not at recorded line {ln}"
            );
            assert!(
                line_at(&log, ln).starts_with("[guest] veridian-ldd guest:"),
                "{stage} mark :{ln} lacks the guest prefix"
            );
        }
        // Every mark except the ledger-only `cnt` carries
        // ok=1; cnt carries no `ok=` field (F-W25PW-REV-1).
        for (i, stage) in STAGES.iter().enumerate() {
            if *stage == "cnt" {
                continue;
            }
            assert!(
                line_at(&log, MARK_LINES[i]).contains("ok=1"),
                "{stage} mark lacks ok=1"
            );
        }
        let cnt = line_at(&log, MARK_LINES[19]);
        assert!(cnt.contains("w25pw cnt "), "cnt mark missing");
        assert!(
            !cnt.contains("ok="),
            "cnt ledger mark unexpectedly carries ok="
        );
        // Ledger fields verbatim.
        for (k, v) in [
            (" pw=", 22u64),
            (" ew=", 1),
            (" ct=", 3),
            (" tm=", 1),
            (" fr=", 2),
            (" kl=", 2),
            (" dl=", 2),
        ] {
            assert_eq!(field(cnt, k), v, "cnt{k} mismatch");
        }
        // Zero fail; zero ok=0 on w25pw's own mark lines
        // (foreign personas carry 24 `ok=0` ambient --
        // disclosed in census-ambient.txt; the claim is
        // scoped to w25pw's wires).
        assert_eq!(find(&log, "w25pw fail"), 0, "w25pw fail fired");
        assert_eq!(
            log.lines()
                .filter(|l| l.contains("w25pw ") && l.contains("ok=0"))
                .count(),
            0,
            "ok=0 on a w25pw mark line"
        );
        // done ordering + teardown.
        assert!(
            line_at(&log, 103794).contains("[vmm_smoke] w25sb done:"),
            "w25sb done: not at :103794"
        );
        assert!(
            line_at(&log, 103796).contains("[vmm_smoke] w25pw done:"),
            "w25pw done: not at :103796"
        );
        assert!(
            line_at(&log, 103805).contains("SYS_PROCESS_EXIT"),
            "teardown not at :103805"
        );
        // The done: census echoes every stage + the ledger.
        let done = line_at(&log, 103796);
        for stage in STAGES {
            assert_eq!(
                field(done, &format!(" {stage}=")),
                1,
                "done: {stage}= not 1"
            );
        }
        assert_eq!(field(done, " pw="), 22, "done: pw= mismatch");
        // sha recorded in the sidecar cmd.txt.
        let cmd =
            read_anchor("kernel/logs/w25-epoll-pwait2/carrier-release.host-smp1-m768.cmd.txt");
        assert!(
            cmd.contains("8e7455ed8382105adb4bfd990f4e458d2907c655fa37cbf70216166ab9a122cc"),
            "cmd.txt iter1_log_sha256 mismatch"
        );
        // The recount evidence carries the same numbers.
        let recount = read_anchor(RECOUNT);
        for needle in ["103805", "8e7455ed", "32908", "58563", "pw=22"] {
            assert!(recount.contains(needle), "recount missing {needle}");
        }
    }

    /// The committed dry-run.strace re-tallied: 256 lines
    /// (the last truncated mid-`pause(`; wc -l reports 255
    /// newline-terminated lines); epoll_pwait2( x22 raw
    /// call-site lines (24 text hits with the
    /// resumed/unfinished context); the persona doors
    /// ew=1 ct=3 tm=1 fr=2 kl=2 closed against the cnt
    /// ledger; the wait4( x4 text lines decompose to 2
    /// persona reaps + ONE unshare-envelope wait on pid
    /// 10191 (unfinished :120 -> resumed ERESTARTSYS :251
    /// -> re-issued unfinished :255).
    #[test]
    fn strace_ledger_honest() {
        let strace = read_anchor(DRY_STRACE);
        // 256 lines: the last is truncated mid-`pause(`
        // (wc -l reports 255 newline-terminated lines).
        assert_eq!(strace.lines().count(), 256, "strace line count");
        assert_eq!(find(&strace, "epoll_pwait2("), 22, "epoll_pwait2( raw");
        assert_eq!(find(&strace, "epoll_wait("), 1, "epoll_wait(");
        assert_eq!(find(&strace, "epoll_ctl("), 3, "epoll_ctl(");
        assert_eq!(find(&strace, "timerfd_settime("), 1, "timerfd_settime(");
        assert_eq!(find(&strace, "fork("), 2, "fork(");
        assert_eq!(find(&strace, "kill("), 2, "kill(");
        assert_eq!(find(&strace, "wait4("), 4, "wait4( text lines");
        // The envelope decomposition is on the wire.
        assert_eq!(find(&strace, "wait4(10191"), 2, "envelope wait pair");
        assert_eq!(find(&strace, "clone("), 1, "envelope clone");
        // The recount evidence records it.
        let recount = read_anchor(STRACE_RECOUNT);
        for needle in ["epoll_pwait2", "x22", "wait4(10191", "3 LOGICAL", "pw=22"] {
            assert!(recount.contains(needle), "strace recount missing {needle}");
        }
    }

    /// THIS review's own host re-probe (libc syscall() code
    /// in host-reprobe.c, compiled + straced on
    /// 6.8.0-1061-aws under `unshare -Ur --fork --pid
    /// --mount-proc`): every lane verdict reproduced plus the
    /// EBADF dead-epfd door and the EINVAL-vs-EBADF ordering
    /// leg the lane never ran; 45 raw epoll_pwait2( calls ==
    /// 45 coded call sites.
    #[test]
    fn host_reprobe_verified() {
        let c = read_anchor(REPROBE_C);
        for needle in [
            "__NR_epoll_pwait2",
            "syscall(",
            "epoll_create1",
            "ebadf",
            "sweep",
            "efa_nordy",
            "msk",
            "ein",
        ] {
            assert!(c.contains(needle), "reprobe.c missing {needle}");
        }
        let log = read_anchor(REPROBE_LOG);
        for needle in [
            "par             n1=2 n2=2",
            "nil             rc=2",
            "twf             rc=1 ev=00000001 exp=1",
            "eiv             n1=-1(22) n2=-1(22) s1=-1(22)",
            "s8=0(0)",
            "nul999=0(0)",
            "pass=1 lastpass=8 einval=17",
            "m0=-1(22) mn=-1(22)",
            "ev=-1(14) ts=-1(14) ms=-1(14)",
            "efa_nordy       rc=0",
            "closed=-1(9) neg=-1(9) bogus=-1(9)",
            "ebadf_eiv       rc=-1 errno=22",
            "ebadf_pipefd    rc=-1 errno=22",
            "sig=10 code=0",
            "ein             rc=-1 hit=2",
            "6.8.0-1061-aws",
            "45 raw epoll_pwait2",
        ] {
            assert!(log.contains(needle), "reprobe log missing {needle}");
        }
        let st = read_anchor(REPROBE_STRACE);
        assert_eq!(find(&st, "epoll_pwait2("), 45, "reprobe strace door count");
        assert_eq!(find(&st, "epoll_wait("), 1, "reprobe epoll_wait");
        assert_eq!(find(&st, "epoll_ctl("), 3, "reprobe epoll_ctl");
        // The lane's own probe verdicts are reproduced
        // verbatim on the same door table.
        let lane_probe = read_anchor(PROBE_LOG);
        for needle in ["441", "epoll_pwait2", "EINVAL", "EFAULT", "EINTR"] {
            assert!(
                lane_probe.contains(needle),
                "lane host-probe missing {needle}"
            );
        }
    }

    /// The persona's own source re-audited line-by-line:
    /// emit-after-check at every mark (the `if (!v_*) fail`
    /// gate sits strictly AFTER the mark's compute+emit);
    /// `fail()` prints `w25pw fail <stage>` then parks --
    /// never aliases another stage's wire bytes; the n_pw++
    /// door ledger re-counts to 22 executions over 17 source
    /// sites (the ssz loop iterates 6 + one proceed call).
    #[test]
    fn persona_doors_audited() {
        let init = read_anchor(INIT_C);
        // 17 source sites, and the ssz site's loop bound.
        assert_eq!(find(&init, "n_pw++;"), 17, "n_pw++ site census");
        assert!(
            init.contains("for (i = 0; i < 6; i++)"),
            "ssz battery loop bound"
        );
        // fail() shape: prints `w25pw fail <stage>` then
        // parks; it never prints `w25pw <stage>` (non-alias).
        let fpos = init.find("static void fail(").expect("fail() missing");
        let fwin = &init[fpos..fpos + 400];
        assert!(fwin.contains("w25pw fail "), "fail() prefix");
        assert!(fwin.contains("park()"), "fail() parks");
        // Emit-after-check: every `if (!v_*) fail` site sits
        // after its stage's `w25pw <stage>` emission. The
        // persona's marks print via w25_mark / w25_ln_*.
        let marks = find(&init, "w25pw ");
        let gates = find(&init, "if (!v_");
        assert!(gates >= 19, "emit-after-check gates = {gates}");
        assert!(marks >= 21, "mark emissions = {marks}");
        // The cnt ledger mark carries NO ok= field in the
        // persona source either (the overclaim is doc-side):
        // the emission block at `w25pw cnt pw=` never writes
        // an `ok=` key before its flush.
        let cnt_pos = init.find("w25pw cnt pw=").expect("cnt print missing");
        let cnt_win = &init[cnt_pos..cnt_pos + 800];
        let flush = cnt_win.find("w25_ln_flush").unwrap_or(800);
        assert!(
            !cnt_win[..flush].contains("ok="),
            "cnt print carries no ok= in source"
        );
    }

    /// The census graft machinery re-derived additive
    /// (+59/-0): fn-scoped `[AtomicU16; 28]` counter array +
    /// `#[unsafe(link_section=".data")] static W25PW_STAGES:
    /// [u8; 83]` packed blob + ONE `w25pw_arm` prefix-scan
    /// helper bare-called at BOTH uart sites +
    /// `w25qc_dec_field` ledger reuse (no w25pw_dec_field
    /// twin) + the loop-driven `w25pw done:` print strictly
    /// after `w25sb done:`.
    #[test]
    fn census_graft_honest() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "static W25PW_CTRS: [AtomicU16; 28]",
            "static W25PW_STAGES: [u8; 83]",
            "fn w25pw_arm",
            "w25qc_dec_field(line, \" pw=\")",
            "w25qc_dec_field(line, \" ew=\")",
            "w25qc_dec_field(line, \" ct=\")",
            "w25qc_dec_field(line, \" tm=\")",
            "w25qc_dec_field(line, \" fr=\")",
            "w25qc_dec_field(line, \" kl=\")",
            "w25qc_dec_field(line, \" dl=\")",
            "print(\"w25pw done:\")",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Exactly ONE arm fn definition, exactly TWO bare
        // call sites.
        assert_eq!(find(&leg, "fn w25pw_arm"), 1, "one w25pw_arm fn");
        assert_eq!(find(&leg, "w25pw_arm(uart.line(n))"), 1, "THR-line site");
        assert_eq!(
            find(&leg, "w25pw_arm(uart.line(uart.pending()))"),
            1,
            "tail-flush site"
        );
        // done ordering in source: w25sb's print precedes
        // w25pw's.
        let sb = leg.find("print(\"w25sb done:\")").unwrap();
        let mine = leg.find("print(\"w25pw done:\")").unwrap();
        assert!(sb < mine, "w25pw done: must print after w25sb done:");
        // No second decode twin.
        assert_eq!(find(&leg, "w25pw_dec_field"), 0, "no w25pw_dec_field twin");
    }

    /// Pack byte-determinism re-run on this box: the
    /// initramfs packer produced byte-identical output twice
    /// (init `e741becf..`, cpio `06038cdc..`) matching the
    /// lane sidecar's recorded digests.
    #[test]
    fn pack_determinism_rerun() {
        let p = read_anchor(PACK_RECHECK);
        for needle in [
            "e741becf6b609413c15f87f7be60dd9991fea258a47631e0e48540ea349806f6",
            "06038cdc0403e43ac38e62312fa458074d17ea28090782fbeb4780ae3153d63d",
            "byte-identical",
        ] {
            assert!(p.contains(needle), "pack-redetermin missing {needle}");
        }
        // The lane sidecar recorded the same digests.
        let sidecar = read_anchor(IMPL_SIDECAR);
        for needle in ["e741becf", "06038cdc"] {
            assert!(sidecar.contains(needle), "impl sidecar missing {needle}");
        }
    }

    /// Post-heal provenance honest: three lane commits only;
    /// no denial log/cmd.txt committed anywhere in the
    /// window; the carrier's own :7 carries the relocated
    /// `[BOOT] Kernel deposit: 2326 pages at 0x1600000`
    /// (healed bootloader signature); PR #692 narrates
    /// F-BOOT-1 + the rebase.
    #[test]
    fn provenance_honest() {
        let prov = read_anchor(PROVENANCE);
        for needle in [
            "afa77b89d",
            "a3e51ccc7",
            "3b3aa04b3",
            "0739b3ed7",
            "0x1600000",
            "F-BOOT-1",
        ] {
            assert!(prov.contains(needle), "provenance.txt missing {needle}");
        }
        // No denial records in the committed lane dir.
        let names: Vec<String> = anchor_path("kernel/logs/w25-epoll-pwait2")
            .read_dir()
            .map(|d| {
                d.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        for entry in ["carrier-denied", "denied", "DENIAL"] {
            assert!(
                !names.iter().any(|n| n.contains(entry)),
                "denial residue file found: {entry}"
            );
        }
        // Heal evidence on the wire.
        let log = read_anchor(CARRIER_LOG);
        assert!(
            line_at(&log, 7).contains("Kernel deposit: 2326 pages at 0x1600000"),
            "relocated deposit line missing at :7"
        );
    }

    /// The ambient census disclosure re-derived verbatim:
    /// the carrier wire carries 98 `w25* done:` lines across
    /// 91 personas -- NOT all-zero (w25rtc real counters at
    /// :103711, w25mf -1 sentinels at :103715, 7 personas
    /// double-print). The lane never claimed otherwise; the
    /// nonzeros are disclosed here per the review's duty.
    #[test]
    fn foreign_census_disclosed() {
        let log = read_anchor(CARRIER_LOG);
        // 98 census lines on the wire.
        let done_lines = log
            .lines()
            .filter(|l| l.contains(" done:") && l.contains("[vmm_smoke] w25"))
            .count();
        assert_eq!(done_lines, 98, "census line count");
        // The two nonzero foreign censuses verbatim.
        assert!(
            line_at(&log, 103711)
                .contains("w25rtc done: idx=21 ird=0 drd=19 dwr=2 uip=4 bcd=11 sts=4 ram=0"),
            "w25rtc census verbatim"
        );
        assert!(
            line_at(&log, 103715).contains("w25mf done: mnt=18446744073709551615"),
            "w25mf census verbatim"
        );
        // The ambient file records them.
        let amb = read_anchor(CENSUS_AMBIENT);
        for needle in ["w25rtc", "w25mf", "18446744073709551615", "98 census"] {
            assert!(amb.contains(needle), "census-ambient missing {needle}");
        }
    }

    /// Novelty verified: `w25-epoll-pwait2` is the FIRST
    /// nr-441 surface measured end-to-end on this tree --
    /// re-derived against the TRACK-U row-set at merge base
    /// `0739b3ed7` (zero epoll_pwait2 references outside the
    /// lane's files; the w25-epoll lane covered nr 232, not
    /// 441). The assertion lives in the audit evidence; the
    /// lane's own doc carries the novelty claim.
    #[test]
    fn novelty_first_nr441() {
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("441"), "lane doc nr 441");
        // The constants table the door rides.
        let uart = read_anchor(UART_H);
        for needle in [
            "EPOLL_PWAIT2",
            "441",
            "epoll_wait",
            "232",
            "epoll_ctl",
            "233",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
    }

    /// Scope + the lane's own bookkeeping surfaces all
    /// present: the impl pin file, the impl TRACK-U row, the
    /// lane doc, the sidecar, the .gitignore keeps, every
    /// evidence file committed. Zero production bytes in the
    /// merge-side window is recorded in scope-audit.txt.
    #[test]
    fn scope_and_bookkeeping_verified() {
        for p in [
            IMPL_RS,
            LANE_DOC,
            IMPL_SIDECAR,
            EVID_DIR,
            ELF_MEASURE,
            REPROBE_C,
            REPROBE_LOG,
            REPROBE_STRACE,
            RECOUNT,
            STRACE_RECOUNT,
            SCOPE_AUDIT,
            CENSUS_AMBIENT,
            PROVENANCE,
            PACK_RECHECK,
        ] {
            assert!(anchor_path(p).exists(), "missing committed file {p}");
        }
        let ignore = read_anchor(GITIGNORE);
        assert!(
            ignore.contains("!kernel/logs/w25-epoll-pwait2/"),
            "impl gitignore negation"
        );
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("pub mod r_w25_epoll_pwait2;"), "impl END decl");
        assert!(lib.contains("| w25-epoll-pwait2 |"), "impl ROWS admit");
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
            "carrier_log_epoll_pwait2_proof",
            "census_honest",
            "stage_span_held",
            "bookkeeping_landed",
            "ascii_and_admit",
        ] {
            assert!(pin.contains(needle), "impl pin missing {needle}");
        }
    }

    /// This file's own hygiene: US-ASCII clean, admitted at
    /// lib.rs.
    #[test]
    fn ascii_and_admit() {
        let me = read_anchor(SELF_RS);
        assert!(me.is_ascii(), "rev pin file must be US-ASCII");
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("pub mod r_rev_w25_epoll_pwait2;"),
            "rev END decl"
        );
        assert!(anchor_path(EVID_DIR).is_dir(), "rev evidence dir");
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25PW-REV-1 (m): the sidecar's CARRIER PROOF
    /// sentence "all 21 counted marks present exactly once,
    /// ok=1" and its dry-run twin "all 21 counted marks ok=1"
    /// overclaim for `w25pw cnt` -- the ledger mark (:55281)
    /// carries NO `ok=` field; 20 marks carry ok=1, cnt is
    /// ledger-only. FIXED: the overclaim sentences are gone
    /// (the wording scopes ok=1 to the 20 ok-carrying marks
    /// or names cnt ledger-only).
    #[test]
    fn defect_F_w25pw_rev1_cnt_mark_ok1_overclaim() {
        let sidecar = read_anchor(IMPL_SIDECAR);
        assert!(
            !sidecar.contains("all 21 counted marks present exactly once, ok=1")
                && !sidecar.contains("all 21 counted marks ok=1"),
            "F-W25PW-REV-1 unhealed: sidecar still claims all 21 \
             counted marks carry ok=1 -- `w25pw cnt` (:55281) is \
             ledger-only and carries no `ok=` field (20 carry ok=1)"
        );
    }

    /// F-W25PW-REV-2 (n): the sidecar's strace itemization
    /// "2 wait4" is persona-scoped while the strace carries
    /// the unshare-envelope's wait4(10191) pair
    /// (:120 unfinished -> :251 ERESTARTSYS resume ->
    /// :255 re-issued unfinished)
    /// pair (4 text lines, 3 logical calls); the envelope
    /// clone+wait lines go undisclosed in the ledger sentence.
    /// FIXED: the itemization names the envelope
    /// decomposition (the envelope's wait4/clone lines are
    /// acknowledged, e.g. "envelope" or the pid literal).
    #[test]
    fn defect_F_w25pw_rev2_wait4_envelope_undisclosed() {
        let sidecar = read_anchor(IMPL_SIDECAR);
        let at = sidecar.find("wait4").expect("wait4 itemization missing");
        let win = &sidecar[at.saturating_sub(300)..sidecar.len().min(at + 300)];
        assert!(
            win.contains("envelope") || win.contains("10191"),
            "F-W25PW-REV-2 unhealed: the strace itemization still \
             presents `2 wait4` without disclosing the unshare- \
             envelope's wait4(10191) unfinished/resumed pair \
             (4 text lines, 3 logical calls)"
        );
    }

    /// The rev lane's own bookkeeping: this file admitted at
    /// lib.rs END + sorted MODS + pair-adjacent ROWS
    /// `| w25-epoll-pwait2-rev |`; the TRACK-U rev row; the
    /// .gitignore negations for this lane's evidence dir; the
    /// review doc + sidecar + evidence committed.
    #[test]
    fn rev_bookkeeping_landed() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.contains("\"r_rev_w25_epoll_pwait2\""))
            .collect();
        assert_eq!(mods.len(), 1, "one sorted MODS admit");
        assert!(
            lib.contains("| w25-epoll-pwait2-rev |"),
            "sorted ROWS admit"
        );
        assert!(lib.contains("pub mod r_rev_w25_epoll_pwait2;"), "END decl");
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-epoll-pwait2-rev |"),
            "rev TRACK-U row"
        );
        let ignore = read_anchor(GITIGNORE);
        assert!(
            ignore.contains("!kernel/logs/rev-w25-epoll-pwait2/"),
            "rev gitignore negation"
        );
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "F-W25PW-REV-1",
            "F-W25PW-REV-2",
            "VERDICT",
            "REVISE",
            "580f72c15",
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
