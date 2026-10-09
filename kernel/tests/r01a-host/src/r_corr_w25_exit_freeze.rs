//! CORRECTIVE leg -- lane `corr-w25-exit-freeze` closing the six
//! findings of the hostile review `rev-w25-exit-freeze` (verdict
//! REVISE -- 0c/1M/1m/4n, report
//! `docs/reviews/REVIEW-W25-EXIT-FREEZE.md`). The
//! `defect_*_w25ef_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w25_exit_freeze.rs assert the
//! corrected states and flip green on this tree with zero edits to
//! the review file and zero edits to the review doc's findings
//! (append-only corrective addendum). The findings:
//!
//!  F-W25EF-REV-1 (M) -- the lane doc, impl sidecar, and TRACK-U
//!      impl row all claimed `timer_tick`'s contended
//!      `CORE_QUEUES[cpu].try_lock()` bail leaves "the next tick
//!      ... never armed", killing the sched clock and the timer
//!      IRQ together. The merged bail branch re-arms via
//!      `TimerImpl::set_oneshot(10)` (scheduler.rs:2315-2336);
//!      a frozen clock needs a SUSTAINED contention streak, not
//!      one contended tick. CLOSED by naming the re-arm and the
//!      sustained-contention scope on all three surfaces.
//!  F-W25EF-REV-2 (m) -- the postfix carrier demonstrates no
//!      surviving sentinel: every watchdog-side line ends at
//!      :24495 (last `IPC_TIMEOUT_LAPSED`, sched `now=8.984s`),
//!      the single `w25 alive` (:12635) is byte-interleaved and
//!      never lands the exits count, so zero `w25 stall` past
//!      :24495 is dual-read. The watchdog still strands on the
//!      blocking `CORE_QUEUES[cpu].lock()` in `yield_now`
//!      (:2588) and `arm_ipc_timeout` (:2806). CLOSED by naming
//!      the :24495 silence bound, the dual-read, and the
//!      bounded guarantee in the lane doc, the impl sidecar,
//!      and the TRACK-U impl row.
//!  F-W25EF-REV-3 (n) -- "This lane reproduces it on the
//!      verbatim release carrier": the prefix carrier ran
//!      1,202,637 lines to clean `exiting; teardown`. CLOSED by
//!      the instruments-wording.
//!  F-W25EF-REV-4 (n) -- "~200,030 VM exits" prefix census:
//!      the committed prefix log carries 218,429 `VM-exit
//!      reason` lines and its last `w25 enter` reads 218,368.
//!      CLOSED by the true count on doc + sidecar.
//!  F-W25EF-REV-5 (n) -- "43 fires": `IPC_TIMEOUT_FIRED idx=8`
//!      is 42x in the w24 carrier and 42x in the prefix carrier.
//!      CLOSED by 42 verbatim on doc + sidecar (the prefix
//!      window is also corrected to :12751-:24619).
//!  F-W25EF-REV-6 (n) -- the doc numbered the frozen w24 tail
//!      :607133-:607135; the real triple is :607131 VM-exit ->
//!      :607132 `VM-entry returned` -> :607133 `CPUID VMX` (EOF).
//!      CLOSED by the real line numbers.
//!
//! No corrective carrier re-run is owed: every finding is a
//! claim-surface defect (wording, census, mechanism naming) --
//! the committed carriers and the merged scheduler code stay the
//! evidence, and each fix is re-derived host-side below against
//! the verbatim log bytes and the live source. Zero
//! kernel/src/shared/init/libveridian/vmm_smoke/tools bytes.
//!
//! Corr doc `docs/tracku/CORR_W25_EXIT_FREEZE.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-exit-freeze.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-exit-freeze/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_exit_freeze.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_exit_freeze.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-EXIT-FREEZE.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_EXIT_FREEZE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-exit-freeze.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_EXIT_FREEZE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-exit-freeze.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const W24_LOG: &str = "kernel/logs/w24-post-exec-io/carrier-release.host-smp1-m768.log";
    const PREFIX_LOG: &str =
        "kernel/logs/w25-exit-freeze/carrier-release.prefix.host-smp1-m768.log";
    const POSTFIX_LOG: &str =
        "kernel/logs/w25-exit-freeze/carrier-release.postfix.host-smp1-m768.log";
    const MARK: &str = "corr-w25-exit-freeze";

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// The committed log's lines that contain `prefix`.
    fn log_lines<'a>(log: &'a str, prefix: &str) -> Vec<&'a str> {
        log.lines().filter(|l| l.contains(prefix)).collect()
    }

    /// 1-based line number -> that line's text.
    fn at_line(log: &str, n: usize) -> &str {
        log.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
    }

    /// The lane's own window is pinned literally (the
    /// head-relative class): `git merge-base HEAD
    /// origin/wave1/integration` resolves to HEAD itself
    /// once this corr branch is merged, which would empty
    /// every `base..HEAD` delta these guards re-derive.
    /// Base = the integration tip this lane branched off
    /// (`4743cfa20`); head = this lane's last authored commit
    /// `LANE_HEAD` (the second parent of the lane's
    /// integration merge `6841cad71`).
    /// heal (w25-heal-ambient20, verbatim-admit-drift): the
    /// live `base..HEAD` window admitted the merged
    /// corr-wave-25 heal legs' production bytes -- frozen
    /// to `BASE..LANE_HEAD`.
    const LANE_HEAD: &str = "465aa11f24161fa3e9da729345825bf6163e20ef";
    fn merge_base() -> String {
        "4743cfa20564382e84d18890abf45ebede62a222".to_string()
    }
    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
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

    // === F-W25EF-REV-1: the bail re-arms; the freeze needs
    //     SUSTAINED contention ===

    /// Re-derived: the merged `timer_tick` bail branch carries
    /// `TimerImpl::set_oneshot(10)` under the comment naming the
    /// exact death mode prevented, so a single contended tick
    /// cannot kill the tick chain -- and all three claim surfaces
    /// now name the re-arm and the sustained-contention scope.
    #[test]
    fn corr_rev1_bail_rearm_named() {
        // Re-anchor (stays green): the merged code re-arms.
        let sched = read_anchor(SCHED_RS);
        let bail = sched
            .lines()
            .position(|l| l.contains("If we couldn't acquire the lock, we MUST re-arm"))
            .expect("bail comment present");
        let window: Vec<&str> = sched
            .lines()
            .skip(bail.saturating_sub(3))
            .take(10)
            .collect();
        assert!(
            window.iter().any(|l| l.contains("set_oneshot")),
            "bail-branch re-arm drifted"
        );
        // The three corrected surfaces re-read.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("the next tick is never armed"),
            "lane doc still claims a single bail leaves the tick unarmed"
        );
        assert!(
            doc.contains("set_oneshot") && doc.contains("SUSTAINED"),
            "lane doc never named the re-arm / sustained-contention scope"
        );
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-exit-freeze");
        assert!(!row.is_empty(), "TRACK-U impl row gone");
        assert!(
            !row.contains("AND the LAPIC oneshot re-arm"),
            "impl row still claims the bail skips the re-arm"
        );
        assert!(
            row.contains("set_oneshot") && row.contains("SUSTAINED"),
            "impl row never named the re-arm / sustained scope"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("set_oneshot") && sidecar.contains("SUSTAINED"),
            "impl sidecar never named the re-arm / sustained scope"
        );
    }

    // === F-W25EF-REV-2: the postfix silence is scoped honestly ==

    /// Re-derived: the postfix carrier's watchdog-side evidence
    /// ends at :24495 (last `IPC_TIMEOUT_LAPSED`, the only
    /// `w25 alive` is byte-interleaved), and the corrected
    /// surfaces name that bound, the dual-read of zero-stall, and
    /// the blocking-lock stranding that bounds the guarantee.
    #[test]
    fn corr_rev2_sentinel_silence_scoped() {
        // Re-anchor (stays green): the silence bound is real.
        let log = read_anchor(POSTFIX_LOG);
        assert_eq!(log_lines(&log, "IPC_TIMEOUT_LAPSED").len(), 53);
        assert!(at_line(&log, 24_495).contains("IPC_TIMEOUT_LAPSED"));
        assert_eq!(log_lines(&log, "w25 alive").len(), 1);
        assert!(
            !log.lines()
                .skip(24_496)
                .any(|l| l.contains("IPC_TIMEOUT_LAPSED")),
            "LAPSED stream continued past :24495"
        );
        // Re-anchor: the watchdog helpers still take the
        // blocking CORE_QUEUES lock.
        let sched = read_anchor(SCHED_RS);
        let yn = sched
            .lines()
            .position(|l| l.contains("pub fn yield_now"))
            .expect("yield_now present");
        let ynw: Vec<&str> = sched.lines().skip(yn).take(12).collect();
        assert!(
            ynw.iter().any(|l| l.contains("CORE_QUEUES[cpu].lock()")),
            "yield_now lock shape drifted"
        );
        let arm = sched
            .lines()
            .position(|l| l.contains("fn arm_ipc_timeout"))
            .expect("arm_ipc_timeout present");
        let armw: Vec<&str> = sched.lines().skip(arm).take(16).collect();
        assert!(
            armw.iter().any(|l| l.contains("CORE_QUEUES[cpu].lock()")),
            "arm_ipc_timeout lock shape drifted"
        );
        // The corrected surfaces name the bound and scope the
        // guarantee to the deadline-lapse class.
        let doc = read_anchor(LANE_DOC);
        for needle in [":24495", "dual-read", "unproven"] {
            assert!(
                doc.contains(needle),
                "lane doc missing honest silence scope {needle}"
            );
        }
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-exit-freeze");
        assert!(
            !row.contains("can no longer be killed") && row.contains(":24495"),
            "impl row still over-claims the sentinel's survivability"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains(":24495") && sidecar.contains("dual-read"),
            "impl sidecar never scoped the postfix silence"
        );
    }

    // === F-W25EF-REV-3: instruments, not reproduces ===========

    /// Re-derived: the verbatim prefix carrier completed clean
    /// (1,202,637 lines to `exiting; teardown`), and the lane doc
    /// no longer claims the carrier reproduces the freeze.
    #[test]
    fn corr_rev3_instruments_not_reproduces() {
        // Re-anchor (stays green).
        let log = read_anchor(PREFIX_LOG);
        assert_eq!(log.lines().count(), 1_202_637);
        assert!(at_line(&log, 1_202_637).contains("exiting; teardown via SYS_PROCESS_EXIT"));
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("This lane reproduces it on"),
            "lane doc still claims the verbatim carrier reproduces it"
        );
        assert!(
            doc.contains("instruments the\nverbatim release carrier")
                || doc.contains("instruments the verbatim release carrier"),
            "lane doc never named the instrumented-pass scope"
        );
    }

    // === F-W25EF-REV-4: the true prefix exit census ===========

    /// Re-derived live off the committed prefix log: 218,429
    /// `VM-exit reason` lines and the last `w25 enter` marker
    /// reads 218,368; both surfaces carry the true count and the
    /// ~200,030 figure is gone.
    #[test]
    fn corr_rev4_true_prefix_census() {
        // Re-derive the census live.
        let log = read_anchor(PREFIX_LOG);
        assert_eq!(
            log_lines(&log, "VM-exit reason").len(),
            218_429,
            "prefix exit census drifted"
        );
        let last_enter = log
            .lines()
            .filter(|l| l.contains("w25 enter"))
            .last()
            .expect("enter markers present");
        assert!(
            last_enter.contains("218368"),
            "last enter marker drifted: {last_enter}"
        );
        // The corrected surfaces.
        let doc = read_anchor(LANE_DOC);
        assert!(!doc.contains("200,030"), "lane doc still cites ~200,030");
        assert!(
            doc.contains("218,429"),
            "lane doc never cited the true census"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("200,030"),
            "impl sidecar still cites ~200,030"
        );
        assert!(
            sidecar.contains("218,429"),
            "impl sidecar never cited the true census"
        );
    }

    // === F-W25EF-REV-5: 42 fires verbatim ====================

    /// Re-derived live: `IPC_TIMEOUT_FIRED idx=8` is exactly 42x
    /// in BOTH pre-fix carriers (prefix window :12751-:24619),
    /// and neither surface still says 43.
    #[test]
    fn corr_rev5_forty_two_fires() {
        let w24 = read_anchor(W24_LOG);
        assert_eq!(log_lines(&w24, "IPC_TIMEOUT_FIRED idx=8").len(), 42);
        let pre = read_anchor(PREFIX_LOG);
        let fires = log_lines(&pre, "IPC_TIMEOUT_FIRED idx=8");
        assert_eq!(fires.len(), 42, "prefix FIRE census drifted");
        // The window edges land on FIRE lines.
        assert!(at_line(&pre, 12_751).contains("IPC_TIMEOUT_FIRED idx=8"));
        assert!(at_line(&pre, 24_619).contains("IPC_TIMEOUT_FIRED idx=8"));
        // The corrected surfaces.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("43 fires") && !doc.contains("43 `IPC_TIMEOUT_FIRED`"),
            "lane doc still cites 43 FIREs"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("43 times") && sidecar.contains("42 times"),
            "impl sidecar still cites 43 FIREs"
        );
    }

    // === F-W25EF-REV-6: the real w24 tail numbering ==========

    /// Re-derived: the committed w24 carrier's frozen triple is
    /// :607131 VM-exit -> :607132 `VM-entry returned` -> :607133
    /// `CPUID VMX` at EOF; the lane doc cites the real numbers.
    #[test]
    fn corr_rev6_real_tail_numbering() {
        // Re-anchor (stays green).
        let log = read_anchor(W24_LOG);
        assert_eq!(log.lines().count(), 607_133);
        assert!(at_line(&log, 607_131)
            .contains("VM-exit reason=0x1e qual=0x3f80000 rip=0x401667 -> stop"));
        assert!(at_line(&log, 607_132).contains("VM-entry returned status=0x0"));
        assert!(at_line(&log, 607_133).contains("CPUID VMX"));
        // The corrected surface cites the real triple and not
        // the off-by-two numbering.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("607134:") && !doc.contains("607135:"),
            "lane doc still cites nonexistent w24 tail lines"
        );
        assert!(
            doc.contains("607131:") && doc.contains("607132:"),
            "lane doc never cited the real tail numbering"
        );
    }

    // === defect pins + addendum ===

    /// The six `defect_*_w25ef_rev*` pins are present verbatim in
    /// the frozen review file, the six finding ids are named in
    /// the review doc, and the corrective addendum closes exactly
    /// the six findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_M_w25ef_rev1_tick_bail_rearms",
            "defect_m_w25ef_rev2_sentinel_silence",
            "defect_n_w25ef_rev3_reproduce_wording",
            "defect_n_w25ef_rev4_prefix_exit_census",
            "defect_n_w25ef_rev5_fire_count",
            "defect_n_w25ef_rev6_w24_tail_numbering",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        for id in [
            "F-W25EF-REV-1",
            "F-W25EF-REV-2",
            "F-W25EF-REV-3",
            "F-W25EF-REV-4",
            "F-W25EF-REV-5",
            "F-W25EF-REV-6",
        ] {
            assert!(doc.contains(id), "finding {id} absent from review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-exit-freeze)")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            6,
            "addendum must close exactly the six findings"
        );
    }

    // === scope ===

    /// The lane's delta vs the integration base carries zero
    /// `kernel/src`/`shared`/`init`/`libveridian`/`vmm_smoke`/
    /// `tools` bytes, and the frozen review pin file carries
    /// zero bytes in the delta.
    #[test]
    fn corr_scope_zero_production_bytes() {
        // healed by w25-heal-ambient20 (verbatim-admit-drift):
        // the live `merge_base()..HEAD` window admitted the
        // merged corr-wave-25 heal legs' production bytes;
        // this guard now diffs the frozen lane window
        // `BASE..LANE_HEAD`.
        let base = merge_base();
        assert!(!base.is_empty(), "merge-base empty");
        let names = diff_names(
            &base,
            &[
                "kernel/src",
                "shared",
                "init",
                "libveridian",
                "vmm_smoke",
                "tools",
            ],
        );
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar + gate-log .gitignore negations all
    /// present; US-ASCII on this file, the corr doc, the review
    /// doc, and the corrected lane surfaces.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-exit-freeze |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-exit-freeze |"));
        assert!(
            tracker_row(&ledger, "w25-exit-freeze").is_ascii(),
            "the corrected impl ledger row is non-ASCII"
        );
        assert!(
            tracker_row(&ledger, "corr-w25-exit-freeze").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_exit_freeze;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_exit_freeze;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_exit_freeze\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-exit-freeze |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25EF-REV-1",
            "F-W25EF-REV-2",
            "F-W25EF-REV-3",
            "F-W25EF-REV-4",
            "F-W25EF-REV-5",
            "F-W25EF-REV-6",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            SIDECAR,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-exit-freeze/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-exit-freeze/**/*.log",
            "!kernel/logs/corr-w25-exit-freeze/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
