//! CORRECTIVE leg -- lane `corr-w25-timer-genkey` closing
//! finding F-ISWR-2 (n) of the hostile review
//! `rev-w25-fix-ipc-signal-wake` (verdict MERGE SOUND --
//! 0c/0M/0m/2n, report
//! `docs/tracku/reviews/rev-w25-fix-ipc-signal-wake.md`,
//! merged PR #751). This lane branched off the
//! `wave1/integration` tip `56c15b9c9`, which already
//! carries the review merge `d20298084` plus the
//! integrator follow-up recording F-ISWR-1 MERGED
//! (healed inline) and F-ISWR-2 OPEN queued to this
//! lane. The `defect_n_iswr2_timer_event_generation`
//! pin in
//! `kernel/tests/r01a-host/src/r_rev_w25_fix_ipc_signal_wake.rs`
//! asserts the corrected shape; this module re-derives
//! the healed state host-side. Zero edits to the review
//! pin's defect asserts and zero edits to the review
//! doc's findings -- the integrator flips the ledger row
//! and re-aims the defect pin post-merge.
//!
//! Finding + closure (the one open n-class finding;
//! F-ISWR-1's union-junction comment dedup was already
//! healed inline by the integrator and is untouched):
//!
//!  F-ISWR-2 (n) -- `TimerEvent` was keyed
//!     (deadline, thread_idx, wait_seq) with no
//!     generation, and `drain_expired_timer_events`
//!     revalidated per-incarnation wait-instance fields
//!     only (`ipc_deadline == evt_deadline &&
//!     ipc_wait_seq == evt_wait_seq`) before marking
//!     TIMEOUT + Ready; the stale-occupant liveness
//!     check `timer_event_live` carried the same blind
//!     pair. A slot recycled and re-armed to the same
//!     (deadline, wait_seq) inside one frozen tick could
//!     absorb a stale expiry on the new incarnation --
//!     the F-IE-1 gen-checked-wake defect family on the
//!     timer path. CLOSED by adding `pub generation: u64`
//!     to `TimerEvent`, stamping it at the arm from
//!     `entry.tcb.generation`, conjuncting it in the
//!     drain's survivor guard (`entry.tcb.generation ==
//!     evt_generation`) and in `timer_event_live`
//!     (`entry.tcb.generation == evt.generation`), and
//!     carrying it through the deferred re-push and the
//!     three `sched/mod.rs` self-test constructions.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_timer_genkey.rs";
    /// The corr lane's own content head -- pins diff the
    /// literal lane window `LANE_FORK..LANE_HEAD`, never a
    /// moving HEAD or a merge-base. Sentinel until the
    /// records commit lands, then frozen to its sha.
    const LANE_HEAD: &str = "cf3cad0dc8346fe6d7b9a66aa85010e0b8df79f2";
    /// The integration tip this lane branched off --
    /// `wave1/integration` at dispatch (`56c15b9c9`, the
    /// rev-w25-fix-ipc-signal-wake merge + integrator
    /// ledger follow-up).
    const LANE_FORK: &str = "56c15b9c9";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const SCHED_MOD_RS: &str = "kernel/src/sched/mod.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_ipc_signal_wake.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/rev-w25-fix-ipc-signal-wake.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_TIMER_GENKEY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-timer-genkey.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fix-ipc-signal-wake.cmd.txt";
    const FIX_SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-ipc-signal-wake.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const MARK: &str = "corr-w25-timer-genkey";

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// Window from `open` to the `next` marker (loose bound).
    fn window<'a>(src: &'a str, open: &str, next: &str) -> &'a str {
        let a = pos(src, open);
        assert_ne!(a, usize::MAX, "window open absent: {open}");
        let b = match src[a..].find(next) {
            Some(x) => a + x,
            None => src.len(),
        };
        &src[a..b]
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git merge-base <a> <b>` -- the frozen endpoint pair's
    /// own merge-base; durable, no live resolution.
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim().to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// Whitespace-insensitive substring check.
    fn flat_has(text: &str, needle: &str) -> bool {
        let f = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        f(text).contains(&f(needle))
    }

    // === F-ISWR-2 (n): `TimerEvent` carries the arming
    //        incarnation's generation; both wait-instance
    //        revalidators conjunct it; every literal
    //        construction carries the field.

    /// The `TimerEvent` decl window must declare
    /// `pub generation: u64` alongside the existing
    /// (deadline, thread_idx, wait_seq) key.
    #[test]
    fn corr_iswr2_decl_carries_generation() {
        let sched = read_anchor(SCHED_RS);
        let decl = window(&sched, "pub struct TimerEvent {", "\n}");
        for field in [
            "pub deadline: u64",
            "pub thread_idx: usize",
            "pub wait_seq: u64",
            "pub generation: u64",
        ] {
            assert!(decl.contains(field), "TimerEvent decl lost {field}");
        }
    }

    /// The drain's survivor guard revalidates the wait
    /// instance AND the arming incarnation:
    /// `ipc_deadline == evt_deadline &&
    ///  ipc_wait_seq == evt_wait_seq &&
    ///  generation == evt_generation`. The captured local
    /// and the deferred re-push both carry the event's own
    /// generation verbatim.
    #[test]
    fn corr_iswr2_drain_conjuncts_generation() {
        let sched = read_anchor(SCHED_RS);
        let drain = window(
            &sched,
            "pub(crate) fn drain_expired_timer_events(",
            "pub fn yield_now(",
        );
        assert!(
            drain.contains("let evt_generation = evt.generation;"),
            "the drain does not capture the event generation"
        );
        assert!(
            flat_has(drain, "entry.tcb.generation == evt_generation"),
            "the drain guard does not conjunct the generation"
        );
        let deferred = window(drain, "deferred = Some(TimerEvent {", "});");
        for field in [
            "deadline: evt_deadline",
            "wait_seq: evt_wait_seq",
            "generation: evt_generation",
        ] {
            assert!(
                deferred.contains(field),
                "deferred re-push lost field: {field}"
            );
        }
    }

    /// `timer_event_live` -- the stale-occupant eviction
    /// consult -- carries the same generation conjunct as
    /// the drain so a queued event a dead owner left behind
    /// is never kept live by a recycled slot's re-arm.
    #[test]
    fn corr_iswr2_liveness_conjuncts_generation() {
        let sched = read_anchor(SCHED_RS);
        let live = window(
            &sched,
            "fn timer_event_live(evt: &TimerEvent) -> bool {",
            "fn evict_stale_timer_events(",
        );
        assert!(
            flat_has(live, "entry.tcb.generation == evt.generation"),
            "timer_event_live does not conjunct the generation"
        );
        // The wait-instance conjuncts stand untouched.
        for conjunct in [
            "entry.tcb.ipc_deadline == evt.deadline",
            "entry.tcb.ipc_wait_seq == evt.wait_seq",
        ] {
            assert!(
                flat_has(live, conjunct),
                "timer_event_live lost conjunct: {conjunct}"
            );
        }
    }

    /// `arm_ipc_timeout` populates the field from
    /// `entry.tcb.generation`, and every literal
    /// `TimerEvent { .. }` construction under kernel/src
    /// carries a `generation` member (the drain's deferred
    /// re-push, the arm site, the three sched/mod.rs
    /// self-test events).
    #[test]
    fn corr_iswr2_arm_populates_generation() {
        let sched = read_anchor(SCHED_RS);
        let arm = window(&sched, "pub fn arm_ipc_timeout(", "static IPC_ARMED_DOORS");
        assert!(
            arm.contains("entry.tcb.generation"),
            "the arm does not read the TCB generation"
        );
        assert!(
            flat_has(arm, "generation,"),
            "the armed TimerEvent does not carry the generation"
        );
        let arm_evt = window(arm, "push_timer_event(&mut q, TimerEvent {", "})");
        for field in ["deadline,", "thread_idx: idx", "wait_seq,", "generation,"] {
            assert!(arm_evt.contains(field), "armed event lost field: {field}");
        }
        // Census: every literal construction kernel-side
        // carries the field (the decl window closes on its
        // first `}` too, and also declares it; impl headers
        // `for TimerEvent {` open fn bodies, not literals).
        let mod_src = read_anchor(SCHED_MOD_RS);
        for (rel, src) in [(SCHED_RS, sched.as_str()), (SCHED_MOD_RS, mod_src.as_str())] {
            let mut off = 0usize;
            while let Some(o) = src[off..].find("TimerEvent {") {
                let at = off + o;
                off = at + "TimerEvent {".len();
                let body = &src[at + "TimerEvent {".len()..];
                if body.trim_start().starts_with("fn") {
                    continue;
                }
                let close = src[at..].find('}').map(|x| at + x).unwrap_or(src.len());
                let site = &src[at..close];
                assert!(
                    site.contains("generation"),
                    "{rel}: TimerEvent construction at byte {at} lacks generation"
                );
            }
        }
    }

    /// Behavioral re-derivation of the healed liveness
    /// predicate on a model triple: same (deadline,
    /// wait_seq) + same generation + IPC-blocked => live;
    /// same pair + DIFFERENT generation + IPC-blocked =>
    /// refused (the recycled-slot ABA the finding named);
    /// same generation + Running => refused; same pair +
    /// same generation + different wait_seq => refused
    /// (the pre-existing instance check is preserved).
    #[test]
    fn corr_iswr2_model_recycled_slot_refused() {
        #[derive(Clone, Copy)]
        struct Evt {
            deadline: u64,
            wait_seq: u64,
            generation: u64,
        }
        struct Entry {
            ipc_blocked: bool,
            ipc_deadline: u64,
            ipc_wait_seq: u64,
            generation: u64,
        }
        fn live(e: &Entry, evt: &Evt) -> bool {
            e.ipc_blocked
                && e.ipc_deadline == evt.deadline
                && e.ipc_wait_seq == evt.wait_seq
                && e.generation == evt.generation
        }
        let evt = Evt {
            deadline: 100,
            wait_seq: 7,
            generation: 42,
        };
        // The armed wait it names: live.
        assert!(live(
            &Entry {
                ipc_blocked: true,
                ipc_deadline: 100,
                ipc_wait_seq: 7,
                generation: 42,
            },
            &evt
        ));
        // The finding: recycled slot re-armed to the SAME
        // (deadline, wait_seq) under a NEW generation --
        // pre-heal this returned live; healed it refuses.
        assert!(!live(
            &Entry {
                ipc_blocked: true,
                ipc_deadline: 100,
                ipc_wait_seq: 7,
                generation: 43,
            },
            &evt
        ));
        // Same incarnation, no longer blocked: refused.
        assert!(!live(
            &Entry {
                ipc_blocked: false,
                ipc_deadline: 100,
                ipc_wait_seq: 7,
                generation: 42,
            },
            &evt
        ));
        // Same incarnation blocked on a LATER wait
        // (wait_seq moved on): refused -- the wait-instance
        // conjuncts still discriminate inside one
        // generation.
        assert!(!live(
            &Entry {
                ipc_blocked: true,
                ipc_deadline: 100,
                ipc_wait_seq: 8,
                generation: 42,
            },
            &evt
        ));
        // The healed source shape matches the model:
        // generation sits in the same &&-chain as the
        // wait-instance conjuncts at both check sites.
        let sched = read_anchor(SCHED_RS);
        for conjunct in [
            "entry.tcb.generation == evt_generation",
            "entry.tcb.generation == evt.generation",
        ] {
            assert!(
                flat_has(&sched, conjunct),
                "healed conjunct absent: {conjunct}"
            );
        }
    }

    // === Cross-lane verbatim + window identity + scope.

    /// Every `defect_*_iswr*` pin exists verbatim in the
    /// frozen review pin file, both finding ids are
    /// verbatim in the review doc, and the AUDIT_FINDINGS
    /// ledger still queues F-ISWR-2 to this lane OPEN
    /// (the integrator flips it at merge). The
    /// defect-pin-name needles are built without spelling
    /// out the defect-pin fn-prefix literal, so this
    /// module adds zero defect-site census cells.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "n_iswr1_union_junction_comment_dedup",
            "n_iswr2_timer_event_generation",
        ] {
            let pin = format!("defect_{pin}");
            assert!(
                rev.contains(&format!("fn {pin}")),
                "defect pin missing: {pin}"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-ISWR-1", "F-ISWR-2"] {
            assert!(doc.contains(id), "finding id missing: {id}");
        }
        let ledger = read_anchor(LEDGER);
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| F-ISWR-2 |"))
            .expect("F-ISWR-2 ledger row");
        assert!(
            row.contains(MARK) && row.contains("OPEN"),
            "the F-ISWR-2 ledger row no longer queues this lane OPEN: {row}"
        );
    }

    /// `LANE_FORK` is the integration tip this lane branched
    /// off; `LANE_HEAD` is the lane's records-commit head.
    /// The authored window `LANE_FORK..LANE_HEAD` is frozen,
    /// so its endpoints' own merge-base is the durable
    /// identity anchor (LANE_FORK itself).
    #[test]
    fn corr_window_identity() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        if LANE_HEAD == "TBD-UNSET" {
            return;
        }
        assert!(
            merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK),
            "frozen window endpoints no longer base-consistent"
        );
    }

    /// Literal-window scope guard over `LANE_FORK..LANE_HEAD`:
    /// kernel/src delta is exactly the granted pair
    /// {sched/scheduler.rs, sched/mod.rs}; frozen evidence
    /// and the review surfaces are untouched; TRACKER delta
    /// is the single +1 END row; lib.rs delta inside the
    /// window is the MODS+ROWS admits only (the END decl
    /// rides the freeze commit above the head); .gitignore
    /// delta is only this lane's negations.
    #[test]
    fn corr_scope_declared_surfaces_only() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        if LANE_HEAD == "TBD-UNSET" {
            return;
        }
        let base = LANE_FORK;
        let mut ksrc = diff_names(base, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![SCHED_MOD_RS.to_string(), SCHED_RS.to_string()],
            "kernel/src delta beyond the granted pair: {ksrc:?}"
        );
        for dir in ["shared", "libveridian", "vmm_smoke", "init", "tools"] {
            let names = diff_names(base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // Frozen + review surfaces byte-identical.
        for p in [
            REVIEW_DOC,
            REV_PIN,
            REV_SIDECAR,
            FIX_SIDECAR,
            LEDGER,
            "kernel/logs/rev-w25-fix-ipc-signal-wake",
            "kernel/logs/fix-w25-ipc-signal-wake",
        ] {
            assert!(
                diff_names(base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // TRACKER delta: exactly this lane's +1 END row.
        let mut removed: Vec<String> = Vec::new();
        let mut added: Vec<String> = Vec::new();
        for l in diff_text(base, TRACKER).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                removed.push(l.to_string());
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    added.push(b.to_string());
                }
            }
        }
        assert_eq!(removed.len(), 0, "TRACKER delta removed rows: {removed:?}");
        assert_eq!(added.len(), 1, "TRACKER delta extra rows: {added:?}");
        assert!(
            added[0].starts_with("| corr-w25-timer-genkey |"),
            "the corr END row is missing: {:?}",
            added[0]
        );
        // lib.rs delta inside the window: only this lane's
        // MODS + ROWS admits.
        for l in diff_text(base, LIB_RS).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("lib.rs delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.contains("r_corr_w25_timer_genkey")
                            || b.contains("corr-w25-timer-genkey")
                            || b.trim_start().starts_with("//"),
                        "lib.rs delta touched another admit: {b:?}"
                    );
                }
            }
        }
        // .gitignore delta: only this lane's negations +
        // comment lines.
        for l in diff_text(base, GITIGNORE).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!(".gitignore delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.contains("corr-w25-timer-genkey") || b.trim_start().starts_with('#'),
                        ".gitignore delta touched foreign patterns: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            SCHED_RS,
            SCHED_MOD_RS,
            TRACKER,
            CORR_DOC,
            SIDECAR,
            LIB_RS,
            GITIGNORE,
            SELF_RS,
        ];
        for f in diff_names(base, &["."]) {
            assert!(
                declared.contains(&f.as_str())
                    || f.starts_with("kernel/logs/corr-w25-timer-genkey/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping: TRACK-U END row, lib.rs x3
    //        admits, corr doc + sidecar exist, authored
    //        surfaces US-ASCII, gate evidence committed
    //        under kernel/logs/corr-w25-timer-genkey/ with
    //        the .gitignore negations keeping it
    //        committable. Strict END seats -- the
    //        integrator manages successor re-aims.

    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-timer-genkey |"),
            "the END row is not this lane's: {last_row}"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-timer-genkey");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert_eq!(
            last_mod, "pub mod r_corr_w25_timer_genkey;",
            "the END decl is not this lane's"
        );
        assert!(
            lib.contains("\"r_corr_w25_timer_genkey\""),
            "MODS admit absent"
        );
        assert!(
            lib.contains("\"| corr-w25-timer-genkey |\""),
            "ROWS admit absent"
        );
        // Sorted MODS seat: r_corr_w25_tcp_listen <
        // r_corr_w25_timer_genkey < r_corr_w25_timerfd.
        let mine = line_idx(&lib, "\"r_corr_w25_timer_genkey\"");
        let prev = line_idx(&lib, "\"r_corr_w25_tcp_listen\"");
        let next = line_idx(&lib, "\"r_corr_w25_timerfd\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: | corr-w25-tcp-listen | < it <
        // | corr-w25-udp-datagram |.
        let prev_row = line_idx(&lib, "\"| corr-w25-tcp-listen |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-timer-genkey |\"");
        let next_row = line_idx(&lib, "\"| corr-w25-udp-datagram |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        assert!(corr.contains("F-ISWR-2"), "corr doc missing F-ISWR-2");
        // Whole-file ASCII on every surface this lane
        // authored (TRACKER/LIB carry pre-existing
        // non-ASCII bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib.lines().filter(|l| {
            l.contains("r_corr_w25_timer_genkey") || l.contains("corr-w25-timer-genkey")
        }) {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        // The gate logs land under
        // kernel/logs/corr-w25-timer-genkey/ -- the
        // .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-timer-genkey/module-gates.txt",
            "kernel/logs/corr-w25-timer-genkey/defect-flips.txt",
            "kernel/logs/corr-w25-timer-genkey/cargo-check.txt",
            "kernel/logs/corr-w25-timer-genkey/abi-freeze.txt",
            "kernel/logs/corr-w25-timer-genkey/fmt.txt",
            "kernel/logs/corr-w25-timer-genkey/suite-head.txt",
            "kernel/logs/corr-w25-timer-genkey/suite-base.txt",
            "kernel/logs/corr-w25-timer-genkey/head-only.txt",
            "kernel/logs/corr-w25-timer-genkey/base-only.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-timer-genkey/**/*.{log,txt}",
            "!kernel/logs/corr-w25-timer-genkey/**/*.log",
            "!kernel/logs/corr-w25-timer-genkey/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-timer-genkey.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
