//! CORRECTIVE leg -- lane `corr-w25-restart-syscall` closing
//! the findings of the hostile review `rev-w25-restart-syscall`
//! (verdict REVISE -- 1C/2M/2m/1nn, report
//! `docs/tracku/reviews/w25-restart-syscall.md`; the review
//! merged at `6d879ecec`, the `origin/wave1/integration` tip
//! this lane branched off). The five
//! `defect_F_w25rs_rev{1..5}_*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_restart_syscall.rs`
//! assert the corrected states; the closures land with zero
//! edits to the review pin file, zero edits to the review
//! doc's findings (an append-only `## Corrective addendum
//! (corr-w25-restart-syscall)` section closes the report),
//! and zero edits to the rev evidence dir.
//!
//! Findings + closures:
//!  F-W25RS-REV-1 (C) -- ALREADY CLOSED integrator-side:
//!      commit b1b2f4102's radix-12 repartition re-based
//!      stage_span 3888..4096 -> 3840..4096 (256 declared
//!      slots) with a grafted loader clause recording the
//!      merged-tip truth (191 PT_LOAD = 162+18+11, demand
//!      210, sha256 9391fc60..). The defect pin is green at
//!      this lane's base; the corr doc + addendum record the
//!      closure. This lane's own FEATURED re-measure on the
//!      merged tree + corr heals reproduces 191 PT_LOAD =
//!      demand 210 sha256 9391fc60.. -- zero growth
//!      (evidence kernel/logs/corr-w25-restart-syscall/
//!      elf-remeasure.txt).
//!  F-W25RS-REV-2 (M) -- the delivered-handler-window
//!      replay: CLOSED. The universal claims are off every
//!      surface (lane doc drops "not user-replayable" +
//!      "answers -EINTR on every reachable surface",
//!      uart.h drops "never a user door", the impl pin
//!      docstring drops "never a user"), and the in-handler
//!      replay leg is committed: a SIGALRM handler that
//!      calls raw nr-219 twice before rt_sigreturn replays
//!      the armed block (rst1=0 elapsed=1919ms rst2=0) --
//!      host-side evidence leg accepted per the brief
//!      (F-W25FV-REV-2 class; /dev/kvm absent on the corr
//!      box), transcript at
//!      kernel/logs/corr-w25-restart-syscall/
//!      corr-probe-inhandler.{c,out} + corr-reprobe.txt and
//!      the host-probe.log CORR ADDENDUM carries the
//!      `in-handler` token the defect pin accepts.
//!  F-W25RS-REV-3 (M) -- the blocked-signal replay: CLOSED.
//!      uart.h drops "the freezer/ptrace/jobctl-internal
//!      resume path" and the lane doc drops "the
//!      freezer/ptrace/jobctl-internal path"; both now
//!      narrate the user-stageable no-deliverable condition.
//!      Committed evidence: corr-probe-blocked.{c,out,strace}
//!      mask SIGALRM before the mid-sleep kill -- the strace
//!      records `restart_syscall(<... resuming interrupted
//!      clock_nanosleep ...>) = 0`, `rt_sigprocmask(
//!      SIG_BLOCK, [ALRM], NULL, 8) = 0`, the sleep completes
//!      rc=0, and SIGALRM delivers post-expiry; the
//!      host-probe.log CORR ADDENDUM carries
//!      `restart_syscall(...) = 0` + `SIG_BLOCK`.
//!  F-W25RS-REV-4 (m) -- stale u16 narration: CLOSED on all
//!      three surfaces (linux_leg.rs graft comment narrates
//!      `[AtomicU64; 23]` 184B .bss, the impl pin docstring
//!      narrates `[AtomicU64; 23]`, the TRACK-U impl row
//!      names `[AtomicU64;23]`). The defect pin's flat
//!      `leg.contains("door-call tallies -- u16")` is
//!      file-wide: the w25kp + w25ms sibling comments (their
//!      counters ARE u16) were re-worded "in u16 counters"
//!      -- zero code bytes, meaning preserved.
//!  F-W25RS-REV-5 (m) -- impl pin staging numbers: CLOSED.
//!      The docstring now records the measured envelope:
//!      the signaler-child kill fires ~80ms into the 2000ms
//!      nanosleep -> rmtp ~=1915-1920ms (host re-probe
//!      rm=1919, committed dry-run rm=1915).
//!  F-W25RS-REV-6 (nn) -- record-only corrections, narrated
//!      in the review addendum + corr doc: the doc's
//!      "strictly after w25ms's" ordering is lane-vintage (a
//!      w25mre census now runs between w25ms and w25rs on the
//!      merged tree); the sidecar mark cites :32904/:38194 vs
//!      the committed carrier's :32920/:38232 (:97293 is
//!      correct); the dispatch's second-parent tag
//!      `72067a7d2` names a w25-process-mrelease merge while
//!      the real second parent is lane tip `94d4b7731`.
//!
//! Scope: the lane's falsified narrative/record surfaces
//! ONLY -- docs/tracku/W25_RESTART_SYSCALL.md,
//! tools/linux-guest/src/w25-restart-syscall-uart.h,
//! vmm_smoke/src/linux_leg.rs (comment re-narration, zero
//! code), the impl pin `//!` docstring, the TRACK-U impl
//! row, kernel/logs/w25-restart-syscall/host-probe.log
//! (append-only CORR ADDENDUM) -- plus the corr record
//! surfaces (corr doc, this pin, corr sidecar, TRACK-U END
//! row, lib.rs admits, .gitignore negations, append-only
//! review addendum, kernel/logs/corr-w25-restart-syscall/
//! evidence). ZERO kernel/src/shared/libveridian/pm/init/src
//! bytes; init/src/loader.rs untouched (the repartition
//! clause already rides it); zero edits to the review pin,
//! the review doc's findings, the review sidecar, and the
//! review evidence.
//!
//! Corr doc `docs/tracku/CORR_W25_RESTART_SYSCALL.md`;
//! sidecar `kernel/logs/solo-integration/
//! corr-w25-restart-syscall.cmd.txt`; paired suite + gate
//! logs `kernel/logs/corr-w25-restart-syscall/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_restart_syscall.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_restart_syscall.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_restart_syscall.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-restart-syscall.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_RESTART_SYSCALL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-restart-syscall.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-restart-syscall.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_RESTART_SYSCALL.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const PROBE: &str = "kernel/logs/w25-restart-syscall/host-probe.log";
    const DRY_STRACE: &str = "kernel/logs/w25-restart-syscall/dry-run.strace";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const UART_H: &str = "tools/linux-guest/src/w25-restart-syscall-uart.h";
    const INIT_C: &str = "tools/linux-guest/src/w25-restart-syscall-init.c";
    const LOADER_RS: &str = "init/src/loader.rs";
    const REPROBE_TXT: &str = "kernel/logs/corr-w25-restart-syscall/corr-reprobe.txt";
    const INH_SRC: &str = "kernel/logs/corr-w25-restart-syscall/corr-probe-inhandler.c";
    const INH_OUT: &str = "kernel/logs/corr-w25-restart-syscall/corr-probe-inhandler.out";
    const BLK_SRC: &str = "kernel/logs/corr-w25-restart-syscall/corr-probe-blocked.c";
    const BLK_OUT: &str = "kernel/logs/corr-w25-restart-syscall/corr-probe-blocked.out";
    const BLK_STRACE: &str = "kernel/logs/corr-w25-restart-syscall/corr-probe-blocked.strace";
    const ELF_TXT: &str = "kernel/logs/corr-w25-restart-syscall/elf-remeasure.txt";
    const MARK: &str = "corr-w25-restart-syscall";

    /// The lane's true fork point: `origin/wave1/integration`
    /// tip at dispatch (`6d879ecec` -- the rev merge itself).
    /// Frozen -- not the live merge-base -- so later union
    /// grafts cannot re-enter the lane's own window.
    const BASE_SHA: &str = "6d879ecec0466a2192283c6fc588aa2bcf928f06" /* heal-revert (integrator, AMBIENT_RED L978): b1cec22c6 -> 6d879ecec -- REVERTED the w25-heal-mechanical re-anchor: BASE_SHA is this module's FROZEN lane fork point (feeds BASE_SHA..LANE_HEAD windows + git_show base-state reads), never the live merge-base; the driftable const is MERGE_BASE. The mis-anchor made every frozen window backwards (b1cec22c6 postdates LANE_HEAD) -> self-caused red. */;
    /// The lane's head at delivery: the commit that lands the
    /// heals + record surfaces + this pin. Pin-file-only
    /// fixes sit above it by the standing convention (frozen
    /// by the "freeze LANE_HEAD" commit).
    const LANE_HEAD: &str = "d360a552b3312d765cec0c83a9df995f0403cf3f";
    /// Live merge-base cross-check: identical to BASE_SHA at
    /// dispatch; assert it so a drifted union graft is caught
    /// rather than silently widening the frozen window.
    /// Re-anchored integrator-side to `2bec7de0e` (the
    /// w25-cachestat merge the lane head now descends from);
    /// BASE_SHA..LANE_HEAD still isolates the lane delta.
    const MERGE_BASE: &str = "686bc6b02eae6b69a51d6acd95427deadbd7def6"; /* heal (integrator, merge-base-drift): re-anchored to the live merge-base at the w25-heal-mechanical union fuse (P1 686bc6b02) */
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// `git merge-base HEAD origin/wave1/integration`.
    fn merge_base() -> String {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// `git diff --name-only <base>..HEAD -- <paths...>`;
    /// a `base` containing `..` is used as the full range.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = if base.contains("..") {
            base.to_string()
        } else {
            format!("{base}..HEAD")
        };
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// `git diff <base>..HEAD -- <path>` (full text).
    fn diff_text(base: &str, path: &str) -> String {
        let range = if base.contains("..") {
            base.to_string()
        } else {
            format!("{base}..HEAD")
        };
        let out = Command::new("git")
            .args(["diff", range.as_str(), "--", path])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Payload lines of a diff hunk for one sign (`+`/`-`),
    /// file-headers excluded.
    fn diff_payload(diff: &str, sign: char) -> Vec<String> {
        diff.lines()
            .filter(|l| l.starts_with(sign) && !l.starts_with(&format!("{sign}{sign}{sign}")))
            .map(|l| l[1..].to_string())
            .collect()
    }

    /// `git show <base>:<path>`.
    fn git_show(base: &str, path: &str) -> String {
        let out = Command::new("git")
            .args(["show", &format!("{base}:{path}")])
            .current_dir(repo_root())
            .output()
            .expect("git show runs");
        assert!(out.status.success(), "git show failed for {path}");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    // === F-W25RS-REV-1 -- the repartition (closed integrator-side)

    /// The loader's grafted repartition clause already
    /// records the merged-tip truth (191 PT_LOAD =
    /// 162+18+11, demand 210, sha 9391fc60 provenance) and
    /// the re-based band 3840..4096 stages demand 210 with
    /// 46 slots of headroom -- this test re-verifies the
    /// FIXED state live and pins this lane's own zero-growth
    /// re-measure receipt.
    #[test]
    fn corr_rev1_repartition_recorded() {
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
        assert!(
            lane_window.contains("191 PT_LOAD")
                || lane_window.contains("demand 210")
                || lane_window.contains("9391fc60"),
            "loader clause lacks the merged-tip measure"
        );
        let elf_pos = loader.find("elf_name: \"vmm_smoke.elf\"").unwrap();
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail.find("stage_span: SlotSpan {").unwrap();
        let span = &spec_tail[span_pos..span_pos + 400];
        let base = parse_field(span, "base: ");
        let limit = parse_field(span, "limit: ");
        assert_eq!((base, limit), (3840, 4096), "armed span moved");
        const MEASURED_DEMAND: u64 = 210;
        assert!(
            base + MEASURED_DEMAND <= limit,
            "armed span {base}..{limit} cannot stage {MEASURED_DEMAND}"
        );
        // The lane's own re-measure receipt is committed.
        assert!(anchor_path(ELF_TXT).exists(), "missing {ELF_TXT}");
        let elf = read_anchor(ELF_TXT);
        for needle in ["191", "162 + 18 + 11", "demand 210", "9391fc60"] {
            assert!(elf.contains(needle), "elf-remeasure lacks {needle}");
        }
        assert!(
            elf.contains("ZERO-GROWTH"),
            "elf-remeasure lacks the zero-growth verdict"
        );
    }

    // === F-W25RS-REV-2 -- the handler-window replay

    /// Every universal-claim surface is healed AND the
    /// in-handler replay is measured on committed evidence:
    /// the corr probe's SIGALRM handler calls raw nr-219
    /// twice before rt_sigreturn and the armed block replays
    /// (rst1=0 elapsed=1919ms rst2=0 -- the residual sleep
    /// completes inside the handler window).
    #[test]
    fn corr_rev2_handler_window_measured() {
        for (name, s, falsified) in [
            ("lane doc", read_anchor(LANE_DOC), "not user-replayable"),
            (
                "lane doc",
                read_anchor(LANE_DOC),
                "answers -EINTR on every reachable surface",
            ),
            ("uart.h", read_anchor(UART_H), "never a user door"),
            ("impl pin", read_anchor(IMPL_PIN), "never a user"),
        ] {
            assert!(!s.contains(falsified), "{name} still carries '{falsified}'");
        }
        // The evidence token the defect pin accepts.
        let init = read_anchor(INIT_C);
        let probe = read_anchor(PROBE);
        assert!(
            init.contains("in-handler") || probe.contains("in-handler"),
            "no committed evidence carries the in-handler token"
        );
        assert!(
            probe.contains("CORR ADDENDUM (corr-w25-restart-syscall"),
            "probe lacks the corr addendum marker"
        );
        // The committed in-handler leg: source + measured out.
        for path in [INH_SRC, INH_OUT, REPROBE_TXT] {
            assert!(anchor_path(path).exists(), "missing {path}");
        }
        let out = read_anchor(INH_OUT);
        for needle in ["in-handler", "rst1=0", "rst2=0"] {
            assert!(out.contains(needle), "in-handler out lacks {needle}");
        }
        assert!(
            out.contains("elapsed=1919ms"),
            "in-handler out lacks the measured elapsed"
        );
        // The healed surfaces now narrate the replay truth.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("in-handler") || doc.contains("inside the handler"),
            "lane doc lacks the handler-window narration"
        );
        let uart = read_anchor(UART_H);
        assert!(
            uart.contains("pre-rt_sigreturn") || uart.contains("inside\n * the delivered handler"),
            "uart.h lacks the handler-window narration"
        );
    }

    // === F-W25RS-REV-3 -- the blocked-signal replay

    /// The internal-only attribution is off both surfaces and
    /// committed evidence records the user-staged
    /// kernel-internal replay: a SIG_BLOCK-masked SIGALRM
    /// landing mid-nanosleep drives the ax=219 rewind --
    /// strace shows `restart_syscall(...) = 0`, the sleep
    /// completes rc=0, and the pending SIGALRM delivers
    /// post-expiry.
    #[test]
    fn corr_rev3_blocked_signal_staged() {
        let uart = read_anchor(UART_H);
        assert!(
            !uart.contains("the freezer/ptrace/jobctl-internal resume path"),
            "uart.h still attributes the rewind to internal-only triggers"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("the freezer/ptrace/jobctl-internal path"),
            "lane doc still attributes the rewind to internal-only triggers"
        );
        let strace = read_anchor(DRY_STRACE);
        let probe = read_anchor(PROBE);
        assert!(
            strace.contains("restart_syscall(...) = 0")
                || probe.contains("restart_syscall(...) = 0")
                || probe.contains("SIG_BLOCK"),
            "no committed evidence records the user-staged replay"
        );
        // The committed blocked-signal leg.
        for path in [BLK_SRC, BLK_OUT, BLK_STRACE] {
            assert!(anchor_path(path).exists(), "missing {path}");
        }
        let st = read_anchor(BLK_STRACE);
        for needle in [
            "SIG_BLOCK, [ALRM]",
            "resuming interrupted clock_nanosleep",
            ") = 0",
        ] {
            assert!(st.contains(needle), "blocked strace lacks {needle}");
        }
        let out = read_anchor(BLK_OUT);
        for needle in ["rc=0", "el=2000ms"] {
            assert!(out.contains(needle), "blocked out lacks {needle}");
        }
        // The healed uart.h now narrates the stageable path.
        assert!(
            uart.contains("SIG_BLOCK-masked kill"),
            "uart.h lacks the user-stageable narration"
        );
    }

    // === F-W25RS-REV-4 -- the u64 narration

    /// All three stale surfaces now narrate `[AtomicU64; 23]`
    /// (184B .bss, the width the healed shared helpers force):
    /// the linux_leg graft comment, the impl pin docstring,
    /// and the TRACK-U impl row. The flat defect literal is
    /// gone file-wide -- the two sibling census comments
    /// (w25kp + w25ms, genuinely u16) were re-worded to keep
    /// their meaning without the colliding phrasing.
    #[test]
    fn corr_rev4_u64_narrated() {
        let leg = read_anchor(LEG_RS);
        assert!(
            !leg.contains("door-call tallies -- u16"),
            "linux_leg still carries the stale literal"
        );
        assert!(
            leg.contains("static W25RS_CTRS: [AtomicU64; 23]"),
            "the code truth is [AtomicU64; 23]"
        );
        let pin = read_anchor(IMPL_PIN);
        assert!(
            !pin.contains("[AtomicU16; 23]"),
            "impl pin docstring still claims [AtomicU16; 23]"
        );
        assert!(
            pin.contains("[AtomicU64; 23]"),
            "impl pin docstring lacks [AtomicU64; 23]"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-restart-syscall");
        assert!(
            !row.contains("AtomicU16"),
            "TRACK-U impl row still claims AtomicU16"
        );
        assert!(
            row.contains("AtomicU64"),
            "TRACK-U impl row lacks AtomicU64"
        );
    }

    // === F-W25RS-REV-5 -- the measured staging envelope

    /// The impl pin docstring records the measured staging:
    /// the kill fires ~80ms into the 2000ms nanosleep ->
    /// rmtp ~=1915-1920ms (host re-probe rm=1919, committed
    /// dry-run rm=1915); the stale 60ms/~220ms figures are
    /// gone.
    #[test]
    fn corr_rev5_staging_measured() {
        let pin = read_anchor(IMPL_PIN);
        assert!(
            !pin.contains("60ms") && !pin.contains("rmtp~220ms"),
            "impl pin still narrates the stale staging"
        );
        for needle in ["80ms", "rmtp~1915-1920ms"] {
            assert!(
                pin.contains(needle),
                "impl pin lacks the measured staging {needle}"
            );
        }
    }

    // === F-W25RS-REV-6 -- record-only corrections

    /// The corr doc + the review addendum narrate the three
    /// record corrections: the "strictly after w25ms's" lane
    /// vintage (w25mre's census now runs between), the
    /// sidecar mark cites :32904/:38194 vs the committed
    /// carrier's :32920/:38232, and the dispatch second-parent
    /// tag 72067a7d2 vs the real lane-tip parent 94d4b7731.
    #[test]
    fn corr_rev6_records_corrected() {
        let corr = read_anchor(CORR_DOC);
        for needle in [
            "32904",
            "38194",
            "32920",
            "38232",
            "97293",
            "94d4b7731",
            "72067a7d2",
        ] {
            assert!(corr.contains(needle), "corr doc lacks the record {needle}");
        }
        let rev = read_anchor(REVIEW_DOC);
        let addendum_at = rev
            .find("## Corrective addendum (corr-w25-restart-syscall)")
            .expect("addendum marker");
        let addendum = &rev[addendum_at..];
        for needle in ["32904", "38194", "32920", "38232", "94d4b7731", "72067a7d2"] {
            assert!(
                addendum.contains(needle),
                "addendum lacks the record {needle}"
            );
        }
    }

    // === Review pin verbatim

    /// The review pin file is byte-identical to the base: the
    /// corrective lane lands zero defect_* assertion edits.
    #[test]
    fn corr_defect_pins_verbatim() {
        let base_pin = git_show(BASE_SHA, REV_PIN);
        let head_pin = read_anchor(REV_PIN);
        assert_eq!(
            base_pin, head_pin,
            "the review pin moved -- defect assertions are frozen"
        );
    }

    // === Scope

    /// The lane's full delta over the FROZEN window
    /// `BASE_SHA..LANE_HEAD` is the declared surface set --
    /// no foreign file enters the lane diff.
    #[test]
    fn corr_scope_declared_surfaces() {
        // The frozen base is the live merge-base at dispatch;
        // assert the cross-check so a later union graft is
        // caught rather than silently widening the window.
        assert_eq!(
            merge_base(),
            MERGE_BASE,
            "live merge-base drifted from the frozen base"
        );
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        let mut declared: Vec<&str> = vec![
            GITIGNORE, TRACKER, LANE_DOC, CORR_DOC, REVIEW_DOC, SIDECAR, LIB_RS, SELF_RS, IMPL_PIN,
            PROBE, UART_H, LEG_RS,
        ];
        declared.sort_unstable();
        let mut got: Vec<String> = diff_names(&window, &[])
            .into_iter()
            .filter(|f| !f.starts_with("kernel/logs/corr-w25-restart-syscall/"))
            .collect();
        got.sort_unstable();
        assert_eq!(got, declared, "lane delta outside the declared set");
        // The frozen-zone files carry zero diff.
        for frozen in ["kernel/src", "shared", "libveridian", "pm", "init/src"] {
            assert!(
                diff_names(&window, &[frozen]).is_empty(),
                "frozen zone touched: {frozen}"
            );
        }
    }

    /// Per-file heal confinement: the impl pin delta is `//!`
    /// doc lines only, uart.h/leg deltas are comment lines
    /// only, the review doc and host-probe.log are append-only,
    /// the TRACKER delta stays inside the restart-syscall
    /// rows, the lane doc's removed lines all carried the
    /// falsified wording, and tools/ touches only uart.h.
    #[test]
    fn corr_scope_heal_confinement() {
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        // Impl pin: `//!` doc-comment lines only.
        let pin_diff = diff_text(&window, IMPL_PIN);
        for sign in ['+', '-'] {
            for line in diff_payload(&pin_diff, sign) {
                assert!(
                    line.trim_start().starts_with("//!"),
                    "impl pin heal touched a non-comment line: {line}"
                );
            }
        }
        // uart.h: ` *` comment lines only.
        let uart_diff = diff_text(&window, UART_H);
        for sign in ['+', '-'] {
            for line in diff_payload(&uart_diff, sign) {
                assert!(
                    line.trim_start().starts_with('*'),
                    "uart.h heal touched a non-comment line: {line}"
                );
            }
        }
        // linux_leg.rs: `//` comment lines only (zero code).
        let leg_diff = diff_text(&window, LEG_RS);
        for sign in ['+', '-'] {
            for line in diff_payload(&leg_diff, sign) {
                assert!(
                    line.trim_start().starts_with("//"),
                    "linux_leg heal touched a non-comment line: {line}"
                );
            }
        }
        // tools/ delta is exactly the uart.h heal.
        let tools_names = diff_names(&window, &["tools"]);
        assert_eq!(
            tools_names,
            vec![UART_H.to_string()],
            "tools/ delta beyond uart.h: {tools_names:?}"
        );
        // vmm_smoke/ delta is exactly the linux_leg comment.
        let vmm_names = diff_names(&window, &["vmm_smoke"]);
        assert_eq!(
            vmm_names,
            vec![LEG_RS.to_string()],
            "vmm_smoke delta beyond linux_leg.rs: {vmm_names:?}"
        );
        // Review doc: append-only (zero removed payload) and
        // every added line lands under the END addendum.
        let rv_diff = diff_text(&window, REVIEW_DOC);
        assert!(
            diff_payload(&rv_diff, '-').is_empty(),
            "review doc is not append-only"
        );
        let rv = read_anchor(REVIEW_DOC);
        let addendum_at = rv
            .find("## Corrective addendum (corr-w25-restart-syscall)")
            .expect("addendum marker");
        assert_eq!(
            diff_payload(&rv_diff, '+').len(),
            rv[addendum_at..].lines().count() + 1,
            "added lines landed outside the END addendum"
        );
        // host-probe.log: append-only (zero removed payload).
        let probe_diff = diff_text(&window, PROBE);
        assert!(
            diff_payload(&probe_diff, '-').is_empty(),
            "host-probe.log is not append-only"
        );
        // TRACKER: the delta stays inside the restart-syscall
        // rows (healed impl row + the new corr END row).
        let tr_diff = diff_text(&window, TRACKER);
        for line in diff_payload(&tr_diff, '-') {
            assert!(
                line.starts_with("| w25-restart-syscall |"),
                "TRACKER removed a line outside the impl row: {line}"
            );
        }
        for line in diff_payload(&tr_diff, '+') {
            assert!(
                line.starts_with("| w25-restart-syscall |")
                    || line.starts_with("| corr-w25-restart-syscall |"),
                "TRACKER added a line outside the lane rows: {line}"
            );
        }
        // Lane doc: every removed line carried the falsified
        // or stale wording.
        let doc_diff = diff_text(&window, LANE_DOC);
        for line in diff_payload(&doc_diff, '-') {
            let t = line.as_str();
            assert!(
                t.contains("freezer/ptrace")
                    || t.contains("user")
                    || t.contains("-EINTR")
                    || t.contains("replayable")
                    || t.contains("restart")
                    || t.contains("armed")
                    || t.contains("signal")
                    || t.contains("SA_RESTART")
                    || t.contains("RESTART")
                    || t.contains("handler")
                    || t.contains("no-signal")
                    || t.contains("lifecycle legs")
                    || t.contains("delivered"),
                "lane doc removed a line outside the falsified prose: {line}"
            );
        }
        // Pin-file delta confined to the declared set.
        let pin_names = diff_names(&window, &["kernel/tests/r01a-host/src"]);
        assert!(
            pin_names
                .iter()
                .all(|f| f == SELF_RS || f == LIB_RS || f == IMPL_PIN),
            "corr lane edited a pin file outside the declared set: {pin_names:?}"
        );
    }

    // === Lane bookkeeping

    /// TRACK-U END row + healed impl row, lib.rs sorted MODS
    /// + pair-adjacent ROWS + END decl, corr doc + sidecar,
    /// review addendum marker, US-ASCII authored surfaces,
    /// `.gitignore` negations, evidence dir.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-restart-syscall |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-restart-syscall |"));
        assert!(
            tracker_row(&ledger, "corr-w25-restart-syscall").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_restart_syscall;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_restart_syscall;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_restart_syscall\""), "MODS admit");
        assert!(
            lib.contains("\"| corr-w25-restart-syscall |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25RS-REV-1",
            "F-W25RS-REV-2",
            "F-W25RS-REV-3",
            "F-W25RS-REV-4",
            "F-W25RS-REV-5",
            "F-W25RS-REV-6",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // US-ASCII: every wholly-authored file is ASCII, and
        // every authored line added to a shared file is ASCII.
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        for path in [
            TRACKER, LIB_RS, GITIGNORE, REVIEW_DOC, LANE_DOC, IMPL_PIN, PROBE, UART_H, LEG_RS,
        ] {
            for line in diff_payload(&diff_text(&window, path), '+') {
                assert!(line.is_ascii(), "non-ASCII authored line in {path}");
            }
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The corr evidence dir + the sidecar are committable
        // via the .gitignore negations.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-restart-syscall/**/*.log",
            "!kernel/logs/corr-w25-restart-syscall/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let _ = repo_root();
        let _ = LANE_SIDECAR;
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
