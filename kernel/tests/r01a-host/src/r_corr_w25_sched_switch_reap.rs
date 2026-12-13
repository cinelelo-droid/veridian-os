// SPDX-License-Identifier: MIT
//
//! Lane corr-w25-sched-switch-reap: the corrective pass for two of
//! the w25-audit-sched findings (merge `c5fe9808c`; review
//! `docs/tracku/reviews/w25-audit-sched.md`, verdict
//! 1c/2M/2m/3n):
//!
//! - F-SCHED-10 (c): `suspend_thread`'s `Running` arm locked the
//!   REMOTE core's queue, repointed its `q.current`, then ran
//!   `execute_switch` on the CALLER's cpu -- banking the caller's
//!   registers into the still-running remote victim's `switch_ctx`
//!   and resuming the remote pick's frame locally: cross-core TCB
//!   corruption plus the same index live on two cores. The heal
//!   splits the arm on `cpu == current_cpu_index()`: the local arm
//!   keeps the pre-heal shape verbatim, the remote arm marks the
//!   victim `Suspended` under the victim's own queue hold and
//!   records a kick; post-hold `send_preemption_ipi` sends the
//!   victim into its own reschedule pass, whose
//!   `reschedule_current_inner` -> `do_switch_inner` ->
//!   `execute_switch` run on the VICTIM cpu.
//! - F-SCHED-11 (M): the pending-exit reaper inside
//!   `execute_switch` -> `clear_last_switched_out` takes blocking
//!   CAP_SPACE/THREADS/VMM locks while reachable in the timer-IRQ
//!   tail and the vec250 yield-IPI arm -- the F-SCHED-4
//!   preempted-holder deadlock class left live on the reap
//!   channel. The heal marks each hardirq-reachable
//!   `execute_switch` span with `IN_IRQ_SWITCH` and defers the
//!   sweep's blocking work on an IRQ entry, latching
//!   `DEFERRED_REAP`; PENDING_EXIT_VSPACES retries forever by
//!   design so the next non-IRQ pass drains the backlog.
//!
//! This module is the lane's declaration of record: it re-derives
//! every healed literal from `kernel/src`, verifies the review's
//! defect asserts still stand verbatim (the pins flip green on
//! REAL literals, never edited asserts), verifies the review
//! doc's Corrective addendum is append-only over the LANE_FORK
//! blob, checks the lane's frozen window (the audit pin
//! untouched; the ledger's only delta is the two F-SCHED
//! assignee cells), re-derives the LIVE census cells (TRACK-U
//! `| ` rows / `pub mod ` decls / defect_ fn sites base+mine /
//! kernel/src + sched/ dir_loc), and pins the lane's bookkeeping
//! admits (END tracker row, sorted MODS + pair-adjacent ROWS +
//! END decl, corr doc, sidecar, evidence dir, .gitignore
//! negations).
//!
//! LANE_FORK is the dispatch tip (`c5fe9808c`); LANE_HEAD is the
//! frozen commit asserting it, so the review pin's
//! owns-head decl needle stays honest and the verified zero-edit
//! surface stays recoverable.

#[cfg(test)]
mod r_corr_w25_sched_switch_reap {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_sched_switch_reap.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-audit-sched.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_SCHED_SWITCH_REAP.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_sched.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-sched-switch-reap.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-sched-switch-reap";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const LANE_HEAD: &str = "91c597e16b793669b0ad0645a11a7103c5d5d449";
    const LANE_FORK: &str = "c5fe9808c337bd91ebff2143c46a495c89c3c0b6";
    const MARK: &str = "corr-w25-sched-switch-reap";
    const ROW: &str = "corr-w25-sched-switch-reap";
    const FINDINGS: [&str; 2] = ["F-SCHED-10", "F-SCHED-11"];
    const DEFECT_PINS: [&str; 2] = [
        "defect_sched10_remote_switch_on_caller_cpu",
        "defect_sched11_reaper_blocking_in_hardirq",
    ];
    const FROZEN_PINS: [&str; 1] = [AUDIT_PIN];

    /// Byte offset of `needle` inside `hay`, asserted present.
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing {needle}"))
    }

    /// A single TRACK-U ledger row by its `| lane |` stem.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or_else(|| panic!("no TRACK-U row for lane {lane}"))
    }

    /// Run `git <args>` in the pinned repo root and return stdout.
    /// Panics on non-zero so a missing blob/ref fails the pin.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git spawn");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8(out.stdout).expect("utf8")
    }

    /// `git merge-base` sha of two revs (proves the frozen tip IS
    /// this lane's fork point, not merely an ancestor chain).
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim().to_string()
    }

    /// `git diff --name-only LANE_FORK..LANE_HEAD -- <paths>` as a
    /// sorted vec. The pin diffs committed bytes, so the heals must
    /// be committed before the gate runs this pin.
    fn diff_names(a: &str, b: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{a}..{b}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend_from_slice(paths);
        let out = git(&args);
        let mut names: Vec<String> = out
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.trim().to_string())
            .collect();
        names.sort();
        names
    }

    /// US-ASCII is the authored-file convention; the pin proves it
    /// instead of trusting it.
    fn assert_ascii(rel: &str) {
        let bytes = std::fs::read(anchor_path(rel)).expect("read authored file");
        assert!(bytes.is_ascii(), "{rel} is not US-ASCII");
    }

    /// The fn body enclosing byte offset `at`: from the enclosing
    /// `fn ` opener's line start to the next column-0 `}`.
    fn fn_body_at(text: &str, at: usize) -> &str {
        let upto = std::cmp::min(at + 3, text.len());
        let i = text[..upto].rfind("fn ").expect("enclosing fn");
        let fstart = text[..i].rfind('\n').map(|j| j + 1).unwrap_or(0);
        let j = text[fstart..].find("\n}").expect("fn close");
        &text[fstart..fstart + j + 2]
    }

    /// Whitespace-stripped copy so a shape needle survives reflow.
    fn nospace(hay: &str) -> String {
        hay.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// wc-style line count under the merge26 convention: lossy
    /// decode, '\n' count +1 when the last line is unterminated.
    fn wc_loc(text: &str) -> usize {
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// Recursive wc-l over a directory's `.rs` files (the
    /// `kernel/src` census cell; non-UTF-8 files decode lossy).
    fn dir_loc(dir: &Path) -> usize {
        let mut total = 0usize;
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for entry in fs::read_dir(&d).unwrap() {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|e| e == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    total += wc_loc(&String::from_utf8_lossy(&body));
                }
            }
        }
        total
    }

    /// F-SCHED-10 heal: `suspend_thread`'s `Running` arm splits on
    /// `cpu == current_cpu_index()`. The local leg keeps pick +
    /// `do_switch_inner` verbatim; the remote leg only marks the
    /// victim `Suspended` under its own queue hold and records
    /// `remote_suspend_kick`, never touching `do_switch_inner` or
    /// `execute_switch`. Post-hold the kick fires
    /// `send_preemption_ipi` at the victim core gated on
    /// `cpu_online`, so the victim's own reschedule pass performs
    /// the suspended current's switch on ITS cpu.
    #[test]
    fn corr_sched10_remote_switch_on_victim_cpu() {
        let s = read_anchor(SCHED_RS);
        let body = fn_body_at(&s, pos(&s, "fn suspend_thread("));
        assert!(
            body.contains("let mut remote_suspend_kick: Option<usize> = None;"),
            "remote_suspend_kick decl missing"
        );
        let arm = pos(body, "ThreadState::Running => {");
        let arm_end = pos(&body[arm..], "break Ok(());") + arm;
        let arm_body = &body[arm..arm_end];
        for needle in [
            "entry.tcb.state = ThreadState::Suspended;",
            "let my_cpu = crate::mm::tlb::current_cpu_index();",
            "cpu == my_cpu",
            "pick_next_inner(&mut q)",
            "pending = do_switch_inner(&mut q, cpu, thread_idx, next_idx);",
            "remote_suspend_kick = Some(cpu);",
        ] {
            assert!(
                arm_body.contains(needle),
                "sched10 heal literal drifted: {needle}"
            );
        }
        // The remote leg banks nothing locally: between the else
        // arm's opener and the arm close, no do_switch_inner /
        // execute_switch may appear.
        let remote = pos(arm_body, "remote_suspend_kick = Some(cpu);");
        let remote_tail = &arm_body[remote..];
        assert!(
            !remote_tail.contains("do_switch_inner") && !remote_tail.contains("execute_switch"),
            "remote leg still performs the switch on the caller cpu"
        );
        // The post-hold kick: cpu_online gate + vec250 IPI to the
        // victim, before the pending switch's execute_switch.
        for needle in [
            "if let Some(victim_cpu) = remote_suspend_kick {",
            "veridian_shared::sched_gate::cpu_online(",
            "send_preemption_ipi(",
            "LogicalCpuId::try_new(",
        ] {
            assert!(
                body.contains(needle),
                "sched10 kick literal drifted: {needle}"
            );
        }
        let kick = pos(body, "remote_suspend_kick");
        let kick2 = pos(&body[kick + 1..], "remote_suspend_kick") + kick + 1;
        let ipi = pos(body, "send_preemption_ipi(");
        let exec = pos(body, "execute_switch(p)");
        assert!(
            kick2 < ipi && ipi < exec,
            "kick must post-hold precede the pending execute_switch"
        );
    }

    /// F-SCHED-11 heal: `IN_IRQ_SWITCH` + `DEFERRED_REAP` per-CPU
    /// markers gate `clear_last_switched_out`'s pending-exit sweep;
    /// the two hardirq-reachable `execute_switch` callsites (the
    /// timer-IRQ tail and the vec250 yield-IPI arm) wrap their
    /// spans so the sweep's blocking CAP_SPACE/THREADS/VMM work
    /// never runs inside hardirq.
    #[test]
    fn corr_sched11_irq_deferred_reap() {
        let s = read_anchor(SCHED_RS);
        for needle in [
            "static IN_IRQ_SWITCH: [AtomicBool; CORE_QUEUE_COUNT]",
            "static DEFERRED_REAP: [AtomicBool; CORE_QUEUE_COUNT]",
        ] {
            assert!(s.contains(needle), "marker decl drifted: {needle}");
        }
        // The sweep gate sits inside clear_last_switched_out,
        // before the PENDING_EXIT_VSPACES table consult.
        let sweep = fn_body_at(&s, pos(&s, "fn clear_last_switched_out"));
        let gate = pos(sweep, "IN_IRQ_SWITCH[cpu].load(Ordering::Acquire)");
        let latch = pos(sweep, "DEFERRED_REAP[cpu].store(true, Ordering::Release);");
        let bail = pos(sweep, "return;");
        let table = pos(sweep, "PENDING_EXIT_VSPACES.lock()");
        assert!(
            gate < latch && latch < bail && bail < table,
            "the defer gate must precede the pending-exit sweep"
        );
        assert!(
            sweep.contains("DEFERRED_REAP[cpu].store(false, Ordering::Release);"),
            "the non-IRQ pass must clear the deferred latch"
        );
        // Both hardirq-reachable callsites wrap execute_switch in
        // the IN_IRQ_SWITCH span.
        let timer = fn_body_at(&s, pos(&s, "fn timer_tick(_tick"));
        let tick_span = pos(timer, "execute_switch(pending);");
        assert!(
            timer[..tick_span].contains("IN_IRQ_SWITCH[cpu].store(true, Ordering::Release);")
                && timer[tick_span..]
                    .contains("IN_IRQ_SWITCH[cpu].store(false, Ordering::Release);"),
            "timer-IRQ tail execute_switch is not wrapped"
        );
        let ipi = fn_body_at(&s, pos(&s, "fn yield_now_from_ipi()"));
        let ipi_span = pos(ipi, "execute_switch(pending);");
        assert!(
            ipi[..ipi_span].contains("IN_IRQ_SWITCH[cpu].store(true, Ordering::Release);")
                && ipi[ipi_span..].contains("IN_IRQ_SWITCH[cpu].store(false, Ordering::Release);"),
            "vec250 arm execute_switch is not wrapped"
        );
        // No un-wrapped execute_switch may sit in the two
        // hardirq-reachable fns.
        for (name, body) in [("timer_tick", timer), ("yield_now_from_ipi", ipi)] {
            let ns = nospace(body);
            assert_eq!(
                ns.matches("execute_switch(pending);").count(),
                1,
                "{name} must carry exactly one execute_switch tail"
            );
        }
    }

    /// The review's defect asserts were never edited: the audit pin
    /// is byte-identical to the LANE_FORK blob, both defect names
    /// still stand, and the ledger now attributes the two findings
    /// to this lane (status stays OPEN -- the integrator flips).
    #[test]
    fn corr_defect_pins_verbatim() {
        let frozen = diff_names(LANE_FORK, LANE_HEAD, &FROZEN_PINS);
        assert!(
            frozen.is_empty(),
            "pinned surfaces drifted inside the window: {frozen:?}"
        );
        let rev = read_anchor(AUDIT_PIN);
        for pin in DEFECT_PINS {
            assert!(
                rev.contains(&format!("fn {pin}")),
                "{AUDIT_PIN} lost its {pin} assert"
            );
        }
        let ledger = read_anchor(LEDGER);
        for f in FINDINGS {
            let row = tracker_row(&ledger, f);
            assert!(
                row.contains(MARK),
                "{f} ledger row not attributed to {MARK}"
            );
            assert!(
                /* Re-aim (merge-corr-w25-sched-switch-reap): integrator flipped at merge */
                row.contains("MERGED"),
                "{f} row must stay MERGED at the fused tip"
            );
        }
    }

    /// The review doc carries the lane's `## Corrective addendum
    /// (corr-w25-sched-switch-reap)` appended at END -- closing its
    /// owned findings and naming the defect pins -- append-only
    /// over the LANE_FORK blob.
    #[test]
    fn review_doc_addendum() {
        let doc = read_anchor(REVIEW_DOC);
        assert!(
            doc.contains("## Corrective addendum (corr-w25-sched-switch-reap)"),
            "{REVIEW_DOC} lacks the corrective addendum"
        );
        for f in FINDINGS {
            assert!(
                doc.contains(&format!("{f} | CLOSED")),
                "{REVIEW_DOC} addendum missing {f} | CLOSED"
            );
        }
        for pin in DEFECT_PINS {
            assert!(doc.contains(pin), "{REVIEW_DOC} addendum missing {pin}");
        }
        let base = git(&["show", &format!("{LANE_FORK}:{REVIEW_DOC}")]);
        assert!(
            doc.starts_with(&base),
            "{REVIEW_DOC} must be append-only over the LANE_FORK blob"
        );
        assert!(
            doc.len() > base.len(),
            "{REVIEW_DOC} must have grown (addendum appended)"
        );
    }

    /// The lane's own window is tight: LANE_FORK is the merge-base
    /// (the window starts exactly at the fork point -- a stray
    /// predecessor lane cannot smuggle a diff past), kernel/src
    /// changes ONLY in the one healed file, the audit pin is
    /// untouched, the ledger's only delta is the two F-SCHED
    /// assignee cells, and the full diff is confined to the
    /// declared surface set.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "LANE_HEAD must be frozen to the commit asserting it"
        );
        assert_eq!(
            merge_base_of(LANE_FORK, LANE_HEAD),
            git(&["rev-parse", LANE_FORK]).trim(),
            "LANE_FORK is not the lane's fork point"
        );
        let ksrc = diff_names(LANE_FORK, LANE_HEAD, &["kernel/src"]);
        assert_eq!(
            ksrc,
            vec![SCHED_RS.to_string()],
            "kernel/src delta must be exactly the healed file: {ksrc:?}"
        );
        let ledger_diff = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let removed: Vec<&str> = ledger_diff
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .collect();
        let added: Vec<&str> = ledger_diff
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .collect();
        assert_eq!(
            removed.len(),
            2,
            "ledger delta must only be the two F-SCHED rows"
        );
        assert_eq!(
            added.len(),
            2,
            "ledger delta must only be the two F-SCHED rows"
        );
        for l in removed.iter().chain(added.iter()) {
            assert!(
                l.contains("F-SCHED-1"),
                "ledger delta outside the F-SCHED-1x rows: {l}"
            );
        }
        assert!(
            added.iter().all(|l| l.contains(MARK)),
            "ledger rows must attribute {MARK}"
        );
        let declared = [
            SCHED_RS, REVIEW_DOC, CORR_DOC, SELF_RS, LIB_RS, TRACKER, GITIGNORE, LEDGER, R0_14,
            SIDECAR,
        ];
        let mut all = git(&["diff", "--name-only", &format!("{LANE_FORK}..{LANE_HEAD}")]);
        all.push_str(&git(&["ls-files", "--others", "--exclude-standard"]));
        for name in all.lines().filter(|l| !l.trim().is_empty()) {
            let n = name.trim();
            assert!(
                declared.contains(&n) || n.starts_with(&format!("{EVID_DIR}/")),
                "undeclared surface in lane window: {n}"
            );
        }
    }

    /// The lane's bookkeeping admits: TRACK-U END row (or the
    /// successor_admits hatch naming the next lane), the sorted
    /// MODS seat + pair-adjacent ROWS row + END decl in lib.rs, the
    /// CORR doc, the sidecar and its evidence dir, the .gitignore
    /// negations, and the gate evidence files.
    #[test]
    fn corr_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        let last_row = tracker
            .lines()
            .rev()
            .find(|l| l.starts_with("| "))
            .expect("tracker rows");
        assert!(
            last_row == format!("| {ROW} |") || successor_admits(last_row),
            "TRACK-U END row must admit {ROW} or a successor, got {last_row}"
        );
        let row = tracker_row(&tracker, ROW);
        assert!(row.is_ascii(), "TRACK-U {ROW} row not ASCII");
        assert!(row.contains(MARK), "TRACK-U row lacks the lane's corr stem");
        let lib = read_anchor(LIB_RS);
        let mods_at = pos(&lib, "const MODS");
        let rows_at = pos(&lib, "const ROWS");
        let mods_end = pos(&lib[mods_at..], "];") + mods_at;
        let rows_end = pos(&lib[rows_at..], "];") + rows_at;
        let mods: Vec<&str> = lib[mods_at..mods_end]
            .lines()
            .filter_map(|l| l.trim().strip_prefix('"').and_then(|x| x.split('"').next()))
            .collect();
        let rows: Vec<&str> = lib[rows_at..rows_end]
            .lines()
            .filter_map(|l| l.trim().strip_prefix('"').and_then(|x| x.split('"').next()))
            .collect();
        let mine = format!("r_{MARK}").replace('-', "_");
        let mi = mods
            .iter()
            .position(|m| *m == mine.as_str())
            .expect("MODS missing lane pin");
        // Sorted seat: the admit convention is a locally-sorted
        // seat (pre-existing unsorted pairs elsewhere are ambient).
        assert!(
            mods.get(mi.wrapping_sub(1))
                .map(|p| *p < mine.as_str())
                .unwrap_or(true)
                && mods.get(mi + 1).map(|n| mine.as_str() < *n).unwrap_or(true),
            "MODS seat must be locally sorted"
        );
        let my_row = format!("| {ROW} |");
        let audit_row = "| audit-w25-sched |";
        let ri = rows
            .iter()
            .position(|r| *r == audit_row)
            .expect("audit row seat");
        assert_eq!(
            rows.get(ri + 1).copied(),
            Some(my_row.as_str()),
            "corr row must sit pair-adjacent after the audit row"
        );
        let last_decl = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .expect("last decl");
        assert!(
            last_decl.trim() == format!("pub mod {mine};") || successor_admits(last_decl),
            "END decl must be {mine} or a successor, got {last_decl}"
        );
        assert!(
            lib.contains(&format!("/* Re-aim ({MARK}): this lane's END decl */")),
            "missing the lane's END decl Re-aim comment"
        );
        let corr = read_anchor(CORR_DOC);
        assert!(corr.is_ascii(), "corr doc not ASCII");
        for f in FINDINGS {
            assert!(corr.contains(f), "corr doc missing {f}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        assert!(anchor_path(EVID_DIR).is_dir(), "evidence dir missing");
        for rel in [
            format!("{EVID_DIR}/own-pins.txt"),
            format!("{EVID_DIR}/defect-flips.txt"),
            format!("{EVID_DIR}/module-gates.txt"),
            format!("{EVID_DIR}/cargo-check.txt"),
            format!("{EVID_DIR}/abi-freeze.txt"),
            format!("{EVID_DIR}/fmt.txt"),
            format!("{EVID_DIR}/markers.txt"),
        ] {
            assert!(anchor_path(&rel).exists(), "gate evidence missing: {rel}");
        }
        let ig = read_anchor(GITIGNORE);
        for needle in [
            format!("!{EVID_DIR}/**/*.{{log,txt}}"),
            format!("!{EVID_DIR}/**/*.log"),
            format!("!{EVID_DIR}/**/*.txt"),
            format!("!{SIDECAR}"),
        ] {
            assert!(ig.contains(&needle), ".gitignore missing {needle}");
        }
    }

    /// The review's census pins projected the LIVE cells at merge;
    /// this lane re-derives them at its own head: TRACK-U `| ` rows
    /// grew by exactly the lane's END row, `pub mod ` decls grew by
    /// exactly the lane's END decl, defect_ fn sites are the fork
    /// total plus this module's own count (which stays zero -- the
    /// names appear only as bare strings, never as `fn` text), and
    /// kernel/src + sched/ dir_loc grew only by the heal delta.
    /// Values are re-aimed at this lane's head.
    #[test]
    fn corr_census_cells_live() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        // Re-aim (corr-w25-sched-switch-reap): 1_247 at fork + 1 row;
        // fused-tip re-derive: 1_249 sibling tip (ld2-bootinfo +
        // io-irte END rows merged) + this lane's row.
        assert_eq!(
            rows, 1_307 /* Re-aim (lane8): 1_252 -> 1_307 */, /* Re-aim (merge-corr-w25-sched-affinity-wake): +1 row */
            /* Re-aim (merge-corr-w25-sched-switch-reap): fused-tip recount (1_250 +1) */
            "TRACK-U `| ` row census drifted"
        );
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        // Re-aim (corr-w25-sched-switch-reap): 1_461 at fork + 1 decl;
        // fused-tip re-derive: 1_463 sibling tip (two merged lane
        // decls) + this lane's decl.
        assert_eq!(
            decls, 1_530 /* Re-aim (lane8): 1_466 -> 1_530 */,
            /* Re-aim (merge-corr-w25-sched-affinity-wake): +1 decl */ /* Re-aim (merge-corr-w25-sched-switch-reap): fused-tip recount (1_464 +1) */
            "pub mod decl census drifted"
        );
        let src_dir = anchor_path("kernel/tests/r01a-host/src");
        let needle = ["f", "n", " ", "d", "e", "f", "e", "c", "t", "_"].concat();
        let mut sites = 0usize;
        for entry in fs::read_dir(&src_dir).unwrap() {
            let p = entry.unwrap().path();
            if p.extension().map(|e| e == "rs").unwrap_or(false) {
                let body = fs::read(&p).unwrap();
                sites += String::from_utf8_lossy(&body).matches(&needle).count();
            }
        }
        let mine = read_anchor(SELF_RS).matches(&needle).count();
        // Re-aim (corr-w25-sched-switch-reap): fork total 1_569,
        // plus this module's own count which must stay zero.
        assert_eq!(mine, 0, "own pin must carry no defect_ fn sites");
        assert_eq!(sites, 1_569 + mine, "defect_ site census drifted");
        let loc = dir_loc(&anchor_path("kernel/src"));
        // Re-aim (corr-w25-sched-switch-reap): 174_805 at fork +
        // 94 lines of heals in scheduler.rs.
        // Re-aim (corr-w25-sched-switch-reap): fused-tip re-derive
        // -- 175_000 sibling tip (iommu/loader heals merged) + 94
        // sched heal legs.
        assert_eq!(
            loc, 175_270,
            /* Re-aim (merge-corr-w25-sched-affinity-wake): 175_164 +106 fused */ /* Re-aim (merge-corr-w25-sched-switch-reap): 175_070 +94 fused */
            "kernel/src dir_loc drifted"
        );
        let sched_loc = dir_loc(&anchor_path("kernel/src/sched"));
        // Re-aim (corr-w25-sched-switch-reap): 9_042 -> 9_136.
        assert_eq!(
            sched_loc, 9_242,
            /* Re-aim (merge-corr-w25-sched-affinity-wake): 9_136 +106 fused */
            "kernel/src/sched dir_loc drifted"
        );
    }

    /// Every authored file on this lane is US-ASCII, each line the
    /// lane adds to a shared surface is ASCII too, and no merge
    /// marker survives on any touched surface.
    #[test]
    fn added_files_ascii_and_marker_free() {
        for rel in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(rel);
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, ROW);
        assert!(row.is_ascii(), "TRACK-U {ROW} row not ASCII");
        let lib = read_anchor(LIB_RS);
        for needle in [
            format!(
                "pub mod {mine}",
                mine = format!("r_{MARK}").replace('-', "_")
            ),
            format!("| {ROW} |"),
            format!("/* Re-aim ({MARK}): this lane's END decl */"),
        ] {
            let line = lib
                .lines()
                .find(|l| l.contains(&needle))
                .unwrap_or_else(|| panic!("lib.rs missing {needle}"));
            assert!(line.is_ascii(), "lib.rs line not ASCII: {line}");
        }
        let ledger = read_anchor(LEDGER);
        for f in FINDINGS {
            let row = tracker_row(&ledger, f);
            assert!(row.is_ascii(), "ledger {f} row not ASCII");
        }
        for rel in [
            SELF_RS, CORR_DOC, REVIEW_DOC, LEDGER, TRACKER, LIB_RS, R0_14,
        ] {
            let body = read_anchor(rel);
            assert!(
                !body.lines().any(|l| {
                    l.starts_with("<<<<<<<") || l.starts_with(">>>>>>>") || l.starts_with("|||||||")
                }),
                "merge marker survives in {rel}"
            );
        }
    }
}
