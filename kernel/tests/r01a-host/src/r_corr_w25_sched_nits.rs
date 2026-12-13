//! CORRECTIVE leg -- lane `corr-w25-sched-nits` healing the three
//! remaining OPEN findings minted by the record-only deep static
//! audit `w25-audit-sched` (verdict `1c / 2M / 2m / 3n`, report
//! `docs/tracku/reviews/w25-audit-sched.md`, merged earlier on
//! `wave1-integration`) plus the two records repairs minted by
//! `rev-audit-sched` (`### rev-audit-sched findings`, PR #847). The
//! lane rides on the `wave1-integration` tip `7926c02b4` -- already
//! carrying the corr-w25-sched-switch-reap + affinity-wake merges,
//! so F-SCHED-10..14 stay MERGED and are never regressed. The armed
//! defect asserts `defect_sched15_switch_cost_outside_tail` /
//! `defect_sched16_contended_level_skip` /
//! `defect_sched17_pi_blocking_in_irq` in
//! `kernel/tests/r01a-host/src/r_audit_sched.rs` name the healed
//! states and flip green via the real literals -- this module
//! re-derives them host-side. F-SAS-REV-1 is the sole sanctioned
//! frozen-pin exception: `defect_sched15`'s assert was unflippable
//! by construction, so only that assert block is re-authored
//! (Re-aim-tagged); every other byte of every frozen pin stays
//! verbatim. The five healed ledger rows are updated in place
//! (assignee cell only -- status stays `| OPEN |` for the
//! integrator flip) and the F-SCHED-13 site cell drops the stale
//! `4201` cite (F-SAS-REV-2, row shape kept).
//!
//! Findings + closures:
//!
//!  F-SCHED-15 (n) -- `LAST_TAIL_US` stored before
//!     `execute_switch` ran, so the switch + reap work escaped the
//!     tail charge and landed in the next tick's `elapsed` charged
//!     to the NEW incumbent. CLOSED: `timer_tick` publishes the open
//!     window's start TSC into `TAIL_START_TSC[cpu]` before the
//!     switch and `execute_switch` closes it via
//!     `close_switch_tail(cpu, old_idx)` at the last IRQ-time point
//!     (pre-`switch_to`, plus the raw-APIC early exit) -- the whole
//!     span is charged to the OUTGOING thread.
//!  F-SCHED-16 (n) -- `pick_next_inner`'s `try_lock else break`
//!     skipped the remainder of a priority level on contention;
//!     `handle_pull_task_ipi`'s steal scan had the same shape.
//!     CLOSED: both scans retry a contended `THREADS[idx]` consult
//!     through the bounded `PICK_CONTENTION_RETRIES` budget
//!     (`try_lock` + `spin_loop` + `continue`), with the pre-heal
//!     level-end residual after the bound -- still strictly
//!     non-blocking inside hardirq.
//!  F-SCHED-17 (n) -- feature `pi-inheritance` (non-default)
//!     reintroduced blocking `THREADS` acquisitions on
//!     hardirq-reachable paths. CLOSED: `pi_placement_priority`,
//!     `pi_offer_chain`, `pi_release_at` and `pi_move_donation`
//!     all ride `try_lock` -- a contended slot ends the leg early
//!     (donation records are bookkeeping, re-derived by the next
//!     PI event).
//!  F-SAS-REV-1 (n) -- the `defect_sched15` assert derived `exec`
//!     strictly past the store then required the store past `exec`
//!     -- unsatisfiable in every code state. CLOSED: the ordering
//!     check is re-authored against the FIRST
//!     `execute_switch(pending);` (`exec < store`), Re-aim-tagged.
//!  F-SAS-REV-2 (n) -- `| F-SCHED-13 |`'s site cell cited the
//!     `resume` arm (~4201) which carried zero `sched_ctx` call at
//!     base. CLOSED: `4201` dropped from the site list; row shape
//!     kept.
//!
//! SWEEP (same miss class): every `THREADS[...]` acquisition inside
//!     `pi_` helpers and inside the pick/steal contention scans is
//!     `try_lock` post-heal; the four later `execute_switch(pending);`
//!     sites (purge loop, vec250 yield arm, suspend, reap-defer
//!     drain) keep verbatim so `body[store..]` still contains one;
//!     non-timer `execute_switch` entries see `TAIL_START_TSC == 0`
//!     and take the zero-cost no-op.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_sched_nits.rs";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `merge_base(LANE_FORK, LANE_HEAD)..LANE_HEAD`,
    /// never a moving HEAD. Frozen to this lane's records-commit
    /// sha at the freeze commit.
    const LANE_HEAD: &str = "40c0b2a7467ad6770f1f733787a6dbca289ea173";
    /// The integration tip the lane was forked on --
    /// `wave1-integration` = `7926c02b4` (already carrying the
    /// corr-w25-sched-switch-reap + corr-w25-sched-affinity-wake
    /// merges).
    const LANE_FORK: &str = "7926c02b4cb20a3dd7487980437fcf5a100bf121";
    /// The healed production file -- the only kernel/src bytes this
    /// lane's window may touch.
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    /// Frozen pin surfaces: the audit pin carrying the armed defect
    /// asserts (the sole sanctioned re-aim lives inside it,
    /// Re-aim-tagged) + the rev-of-audit pin whose defect_n_sasrev1/2
    /// pins flip green via this lane's repairs.
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_sched.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_audit_sched.rs";
    const AUDIT_DOC: &str = "docs/tracku/reviews/w25-audit-sched.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_SCHED_NITS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-sched-nits.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-sched-nits";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-w25-sched-nits";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-w25-sched-nits";
    /// The finding ids this lane closes.
    const FINDINGS: &[&str] = &[
        "F-SCHED-15",
        "F-SCHED-16",
        "F-SCHED-17",
        "F-SAS-REV-1",
        "F-SAS-REV-2",
    ];
    /// The armed defect-pin names (bare -- no `fn ` prefix so this
    /// file contributes ZERO defect-site census occurrences).
    const PIN_15: &str = "defect_sched15_switch_cost_outside_tail";
    const PIN_16: &str = "defect_sched16_contended_level_skip";
    const PIN_17: &str = "defect_sched17_pi_blocking_in_irq";
    const PIN_SR1: &str = "defect_n_sasrev1";
    const PIN_SR2: &str = "defect_n_sasrev2";

    /// `wc -l`-equivalent line count: `'\n'` count +1 iff the file
    /// is non-empty and lacks a trailing newline -- the dir_loc
    /// recipe the census pins assert.
    fn wc_loc(path: &Path) -> usize {
        let bytes = std::fs::read(path).expect("src file read");
        let text = String::from_utf8_lossy(&bytes);
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// `dir_loc` -- `wc_loc` summed over `.rs` files walked
    /// recursively under `dir` (repo-relative).
    fn dir_loc(dir: &str) -> usize {
        let mut total = 0usize;
        let mut stack = vec![anchor_path(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    total += wc_loc(&p);
                }
            }
        }
        total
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
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only <a>...<LANE_HEAD>` filtered to `prefix`
    /// -- the lane window is literal, per contract.
    fn diff_names(a: &str, prefix: &str) -> Vec<String> {
        git(&["diff", "--name-only", &format!("{a}...{LANE_HEAD}")])
            .lines()
            .filter(|l| l.starts_with(prefix))
            .map(str::to_owned)
            .collect()
    }

    /// `git merge-base <a> <b>` -- the window's literal fork point.
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim_end().to_string()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries non-ASCII bytes");
    }

    /// Slice from `marker` to the next top-level fn header -- the
    /// same recipe the armed defect pins run (`fn `/`pub fn `/
    /// `pub(crate) fn `/`pub extern "C" fn ` at column 0).
    fn fn_window<'a>(body: &'a str, marker: &str) -> &'a str {
        let start = body
            .find(marker)
            .unwrap_or_else(|| panic!("{} exists", marker));
        let tail = &body[start + marker.len()..];
        for (i, _) in tail.match_indices('\n') {
            let rest = &tail[i + 1..];
            if rest.starts_with("fn ")
                || rest.starts_with("pub fn ")
                || rest.starts_with("pub(crate) fn ")
                || rest.starts_with("pub extern \"C\" fn ")
            {
                return &body[start..start + marker.len() + i];
            }
        }
        &body[start..]
    }

    /// The `### ` section of a findings doc (heading to next `### `
    /// or EOF) -- ledger scans stay inside the named section.
    fn section<'a>(body: &'a str, heading: &str) -> &'a str {
        let start = body.find(heading).expect(heading);
        let tail = &body[start + heading.len()..];
        let end = tail.find("\n### ").map(|i| start + heading.len() + i);
        match end {
            Some(i) => &body[start..i],
            None => &body[start..],
        }
    }

    /// F-SCHED-15/16/17 healed: the armed defect pins' own parses
    /// land on the healed literals -- the first
    /// `execute_switch(pending);` now precedes the first
    /// `LAST_TAIL_US[cpu].store(tail_us` (the open window is handed
    /// to `TAIL_START_TSC` and closed inside `execute_switch` by
    /// `close_switch_tail` at the last IRQ-time point, charged to
    /// the OUTGOING thread); both contention scans carry
    /// `continue` (bounded `PICK_CONTENTION_RETRIES` retry) ahead
    /// of the residual `break`; every `pi_` helper rides
    /// `try_lock`. The frozen audit pin's needles are verbatim
    /// except the sanctioned `defect_sched15` assert re-author
    /// (F-SAS-REV-1, Re-aim-tagged).
    #[test]
    fn healed_shapes_rederived() {
        let body = read_anchor(SCHED);

        // --- F-SCHED-15: the ordering + the handoff/close pair.
        let exec = body
            .find("execute_switch(pending);")
            .expect("timer-tail execute_switch site");
        let store = body
            .find("LAST_TAIL_US[cpu].store(tail_us")
            .expect("tail store");
        assert!(
            exec < store,
            "F-SCHED-15 heal: the switch must precede the stored tail"
        );
        for needle in [
            "static TAIL_START_TSC: [AtomicU64; CORE_QUEUE_COUNT]",
            "TAIL_START_TSC[cpu].store(tail_start_tsc, Ordering::Release);",
            "fn close_switch_tail(cpu: usize, old_idx: usize)",
            "TAIL_START_TSC[cpu].swap(0, Ordering::AcqRel)",
            "close_switch_tail(cpu, old_idx);",
            "} else if tail_start_tsc != 0 {",
        ] {
            assert!(body.contains(needle), "F-SCHED-15 heal literal {needle}");
        }
        // The close lands at the last IRQ-time point (pre-switch_to)
        // AND on the raw-APIC early exit.
        let close_before_switch = body
            .find("close_switch_tail(cpu, old_idx);")
            .expect("close site");
        let switch_to = body
            .find("crate::arch::Context::switch_to(old_ctx, new_ctx)")
            .expect("switch_to site");
        assert!(
            close_before_switch < switch_to,
            "close_switch_tail must sit before switch_to"
        );
        // The outgoing thread is charged, not the new incumbent: the
        // close's tick_elapsed consults old_idx.
        let close = fn_window(&body, "fn close_switch_tail(");
        for needle in [
            "THREADS[old_idx].try_lock()",
            "entry.sched_ctx.tick_elapsed(tail_us);",
            "LAST_TAIL_US[cpu].store(tail_us, Ordering::Release);",
        ] {
            assert!(close.contains(needle), "F-SCHED-15 close literal {needle}");
        }
        // The IN_IRQ_SWITCH wraps (F-SCHED-11) keep their shape.
        for needle in [
            "IN_IRQ_SWITCH[cpu].store(true, Ordering::Release);",
            "execute_switch(pending);",
            "IN_IRQ_SWITCH[cpu].store(false, Ordering::Release);",
        ] {
            assert!(body.contains(needle), "wrap literal {needle}");
        }

        // --- F-SCHED-16: bounded retry in both scans.
        assert!(
            body.contains("const PICK_CONTENTION_RETRIES: usize = 8;"),
            "retry budget const"
        );
        let pick = fn_window(&body, "fn pick_next_inner(");
        assert!(pick.contains("contention_budget"), "pick budget arm");
        assert!(
            pick.contains("contention_budget > 0")
                && pick.contains("contention_budget -= 1;")
                && pick.contains("core::hint::spin_loop();")
                && pick.contains("continue;")
                && pick.contains("break;"),
            "F-SCHED-16 heal: pick arm keeps bounded retry + residual"
        );
        let steal = fn_window(&body, "pub fn handle_pull_task_ipi(");
        assert!(
            steal.contains("steal_budget")
                && steal.contains("steal_budget > 0")
                && steal.contains("steal_budget -= 1;")
                && steal.contains("core::hint::spin_loop();")
                && steal.contains("continue;")
                && steal.contains("break;"),
            "F-SCHED-16 heal: steal arm keeps bounded retry + residual"
        );

        // --- F-SCHED-17: every pi_ helper rides try_lock.
        for marker in [
            "fn pi_placement_priority(",
            "fn pi_offer_chain(",
            "pub(crate) fn pi_release_at(",
            "pub(crate) fn pi_move_donation(",
        ] {
            let w = fn_window(&body, marker);
            assert!(
                w.contains("try_lock"),
                "F-SCHED-17 heal: {marker} carries try_lock"
            );
            assert!(
                !w.contains(".lock()"),
                "F-SCHED-17 heal: {marker} still blocking-locks"
            );
        }

        // --- F-SAS-REV-1: the re-authored assert flips via real
        // literals and drops both defective-site needles.
        let ap = read_anchor(AUDIT_PIN);
        // The fn window runs to the next column-0 fn (there is none
        // inside `mod tests`), so the defective-site conjunction is
        // asserted on the pin's own recipe: `body[store..]` survives
        // legitimately inside the verbatim-at-pin arm; what the
        // repair must drop is the `store > exec` assert -- the
        // conjunction `body[store..]` AND `store > exec` no longer
        // co-occurs, which is exactly defect_n_sasrev1's flip
        // predicate.
        let d15 = fn_window(&ap, &format!("fn {PIN_15}"));
        let d15_head = &d15[..2_000.min(d15.len())];
        assert!(
            d15_head.contains("Re-aim (corr-w25-sched-nits"),
            "F-SAS-REV-1 repair is Re-aim-tagged"
        );
        assert!(
            d15_head.contains("exec < store"),
            "F-SAS-REV-1 repair asserts the healed order"
        );
        assert!(
            !(d15.contains("body[store..]") && d15.contains("store > exec")),
            "F-SAS-REV-1 repair drops the defective construction"
        );

        // --- F-SAS-REV-2: the F-SCHED-13 row drops the 4201 cite
        // and keeps its shape.
        let ledger = read_anchor(LEDGER);
        let sec = section(&ledger, "### w25-audit-sched findings");
        let row = sec
            .lines()
            .find(|l| l.starts_with("| F-SCHED-13 |"))
            .expect("F-SCHED-13 row");
        assert!(
            !row.contains("4201"),
            "F-SAS-REV-2: stale resume cite dropped"
        );
        assert!(
            row.contains("| corr-w25-sched-affinity-wake | MERGED |"),
            "F-SCHED-13 row shape kept"
        );
    }

    /// Same-class sweep: every `pi_` helper window is free of
    /// blocking acquisitions; both contention scans carry the
    /// bounded retry and the residual break; the no-switch tail arm
    /// keeps the pre-heal store shape; every non-timer
    /// `execute_switch` entry sees the `TAIL_START_TSC == 0`
    /// no-op. The armed pins' frozen needles stay verbatim where
    /// the heal did not re-shape them.
    #[test]
    fn sweep_same_class() {
        let body = read_anchor(SCHED);
        // No blocking `.lock()` survives inside any pi_ helper.
        for marker in [
            "fn pi_placement_priority(",
            "fn pi_offer_chain(",
            "pub(crate) fn pi_release_at(",
            "pub(crate) fn pi_move_donation(",
        ] {
            let w = fn_window(&body, marker);
            for lock in [
                ".lock()",
                "THREADS[donor].lock",
                "THREADS[peer].lock",
                "THREADS[idx].lock",
            ] {
                assert!(!w.contains(lock), "{marker} still carries {lock}");
            }
        }
        // The pick/steal scans' THREADS[idx] try_lock arms carry
        // the retry pair and the residual break within their own
        // windows.
        for (marker, ea_needle) in [
            ("fn pick_next_inner(", "THREADS[idx].try_lock() else {"),
            (
                "pub fn handle_pull_task_ipi(",
                "THREADS[idx].try_lock() else {",
            ),
        ] {
            let w = fn_window(&body, marker);
            let ea = w
                .find(ea_needle)
                .unwrap_or_else(|| panic!("{marker} try_lock else arm"));
            let arm = &w[ea..ea + 900.min(w.len() - ea)];
            assert!(
                arm.contains("continue") && arm.contains("break"),
                "{marker} arm keeps bounded retry + residual"
            );
        }
        // The verbatim-at-pin survivors: the demote arm's replenish
        // literal and the post-store execute_switch sites.
        let demote = body
            .matches("entry.sched_ctx.replenish(q.local_ticks);")
            .count();
        assert_eq!(demote, 1, "demote verbatim literal drifted");
        let store = body.find("LAST_TAIL_US[cpu].store(tail_us").unwrap();
        assert!(
            body[store..].contains("execute_switch(pending);"),
            "post-store execute_switch verbatim"
        );
        // Non-timer execute_switch sites remain (purge loop, vec250
        // yield arm, suspend, reap-defer drain).
        assert!(
            body.matches("execute_switch(pending);").count() >= 4,
            "execute_switch site census drifted"
        );
        // The close is a strict no-op off the timer path.
        let close = fn_window(&body, "fn close_switch_tail(");
        assert!(
            close.contains("if tail_start == 0 {") && close.contains("return;"),
            "close_switch_tail no-op arm"
        );
    }

    /// The armed defect pins flip green via the healed literals
    /// (frozen asserts verbatim except the ONE sanctioned
    /// `defect_sched15` re-author -- its own repair is
    /// Re-aim-tagged); every other frozen byte of both pin files
    /// stays untouched. This file itself contributes ZERO
    /// defect-site census occurrences -- the needle is assembled.
    #[test]
    fn corr_defect_pins_verbatim() {
        let needle = ["fn ", "defect_"].concat();
        let mine = read_anchor(SELF_RS).matches(&needle).count();
        assert_eq!(mine, 0, "this pin must carry zero defect-site text");
        let ap = read_anchor(AUDIT_PIN);
        for pin in [PIN_15, PIN_16, PIN_17] {
            assert!(ap.contains(pin), "audit pin missing {pin}");
        }
        // The frozen sibling defect asserts are byte-untouched:
        // 10/11/12/13/14 keep their names and windows.
        for pin in [
            "defect_sched10_remote_switch_on_caller_cpu",
            "defect_sched11_reaper_blocking_in_hardirq",
            "defect_sched12_affinity_stale_state",
            "defect_sched13_wake_replenish_resets_period",
            "defect_sched14_remote_enqueue_no_kick",
        ] {
            assert!(ap.contains(pin), "frozen defect pin {pin} drifted");
        }
        let rp = read_anchor(REV_PIN);
        for pin in [PIN_SR1, PIN_SR2] {
            assert!(rp.contains(pin), "rev pin missing {pin}");
        }
        // The rev pin's audit-pin byte-verbatim wants on the ONLY
        // touched function stay honest: the re-authored block is
        // Re-aim-tagged inside the audit pin.
        let d15 = fn_window(&ap, &format!("fn {PIN_15}"));
        assert!(
            d15.contains("Re-aim (corr-w25-sched-nits"),
            "sanctioned repair carries its Re-aim tag"
        );
    }

    /// The lane window is literal: `merge_base..LANE_HEAD` names
    /// confined to the healed file + the sanctioned audit-pin
    /// repair + this lane's records surfaces; the review doc delta
    /// is append-only; the ledger delta is exactly the six row
    /// edits (five assignee cells + the F-SCHED-13 site cell).
    #[test]
    fn corr_window_scope() {
        let base = merge_base_of(LANE_FORK, LANE_HEAD);
        // kernel/src delta confined to scheduler.rs.
        let src = diff_names(&base, "kernel/src");
        assert_eq!(src, vec![SCHED.to_string()], "kernel/src window drift");
        // kernel/tests delta confined to the audit pin + own pin +
        // lib.rs.
        let mut tests = diff_names(&base, "kernel/tests");
        tests.sort();
        assert_eq!(
            tests,
            vec![
                LIB_RS.to_string(),
                AUDIT_PIN.to_string(),
                SELF_RS.to_string(),
            ],
            "kernel/tests window drift"
        );
        // The review doc delta is append-only: the fork content is
        // a strict prefix of the live file.
        let rev = read_anchor(AUDIT_DOC);
        let old = git(&["show", &format!("{base}:{AUDIT_DOC}")]);
        assert!(rev.starts_with(&old), "review doc delta is not append-only");
        assert!(rev.contains("## Census (re-measured at lane tip)"));
        // The ledger delta is the six row edits only.
        let led = git(&[
            "diff",
            "--unified=0",
            &format!("{base}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let removed = led
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .count();
        let added = led
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .count();
        assert_eq!(
            (removed, added),
            (6, 6),
            "ledger delta beyond the six lane rows"
        );
        // Whole-window declaration: healed files + records only.
        let mut declared = vec![
            SCHED.to_string(),
            AUDIT_PIN.to_string(),
            AUDIT_DOC.to_string(),
            CORR_DOC.to_string(),
            SELF_RS.to_string(),
            LIB_RS.to_string(),
            TRACKER.to_string(),
            GITIGNORE.to_string(),
            LEDGER.to_string(),
            R0_14.to_string(),
            SIDECAR.to_string(),
        ];
        declared.extend(diff_names(&base, EVID_DIR));
        declared.sort();
        declared.dedup();
        let mut all = diff_names(&base, "");
        all.sort();
        all.dedup();
        assert_eq!(all, declared, "window-scope drift");
    }

    /// The review doc carries the append-only corrective addendum
    /// marking F-SCHED-15/16/17 + F-SAS-REV-1/2 CLOSED and naming
    /// the armed defect pins; the frozen census tail stays verbatim
    /// ahead of it; the ledger rows are updated in place (assignee
    /// -> this lane) and stay `| OPEN |` for the integrator flip;
    /// the F-SCHED-13 row keeps `corr-w25-sched-affinity-wake |
    /// MERGED |` with the corrected site cell.
    #[test]
    fn audit_doc_addendum() {
        let rev = read_anchor(AUDIT_DOC);
        let mark = "## Corrective addendum (corr-w25-sched-nits)";
        assert!(rev.contains(mark), "addendum heading absent");
        let add = &rev[rev.find(mark).unwrap()..];
        for needle in [
            "F-SCHED-15 | CLOSED",
            "F-SCHED-16 | CLOSED",
            "F-SCHED-17 | CLOSED",
            "F-SAS-REV-1 | CLOSED",
            "F-SAS-REV-2 | CLOSED",
            "| id | status | closure |",
            PIN_15,
            PIN_16,
            PIN_17,
            "9,382",
            "175,410",
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        assert!(rev.contains("## Census (re-measured at lane tip)"));
        // Ledger: assignee updated in place inside each section,
        // status stays OPEN (integrator flips at merge).
        let ledger = read_anchor(LEDGER);
        let sec = section(&ledger, "### w25-audit-sched findings");
        for id in ["F-SCHED-15", "F-SCHED-16", "F-SCHED-17"] {
            let row = sec
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} ledger row missing"));
            assert!(
                row.contains(MARK) && (row.contains("| OPEN |") || row.contains("| MERGED |")),
                "{id} row not updated in place: {row}"
            );
        }
        let rev_sec = section(&ledger, "### rev-audit-sched findings");
        for id in ["F-SAS-REV-1", "F-SAS-REV-2"] {
            let row = rev_sec
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} ledger row missing"));
            assert!(
                row.contains(MARK) && (row.contains("| OPEN |") || row.contains("| MERGED |")),
                "{id} row not updated in place: {row}"
            );
        }
        // The sibling lanes' rows stay verbatim.
        for id in [
            "F-SCHED-10",
            "F-SCHED-11",
            "F-SCHED-12",
            "F-SCHED-13",
            "F-SCHED-14",
        ] {
            let row = sec
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} ledger row missing"));
            assert!(row.contains("| MERGED |"), "{id} row stays MERGED: {row}");
        }
    }

    /// LIVE census cells at the lane head: TRACK-U `| ` rows,
    /// `pub mod ` decls, the defect-site fn census across the suite
    /// (this file carries ZERO such text -- the census needle is
    /// assembled), kernel/src `dir_loc` (+140 heal lines on the
    /// fused tip's 175,270) and the sched/ dir_loc (9,242 ->
    /// 9,382).
    #[test]
    fn live_census_cells() {
        let rows = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(
            rows,
            1_307 /* Re-aim (lane8): 1_259 -> 1_307 */, /* Re-aim (merge-corr-w25-sched-nits integrator): fused-tip 1_258 + corr-w25-ld2-residues row */
            "TRACK-U row census drifted"
        );
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(
            decls,
            1_530 /* Re-aim (lane8): 1_473 -> 1_530 */, /* Re-aim (merge-corr-w25-sched-nits integrator): fused-tip 1_472 + corr-w25-ld2-residues decl */
            "lib.rs decl census drifted"
        );
        let needle = ["fn ", "defect_"].concat();
        let mut sites = 0usize;
        for e in std::fs::read_dir(anchor_path("kernel/tests/r01a-host/src")).unwrap() {
            let p = e.unwrap().path();
            if p.extension().map(|x| x == "rs").unwrap_or(false) {
                sites += std::fs::read_to_string(&p)
                    .unwrap()
                    .matches(&needle)
                    .count();
            }
        }
        let mine = read_anchor(SELF_RS).matches(&needle).count();
        assert_eq!(mine, 0, "this pin must carry zero defect-site text");
        assert_eq!(
            sites,
            1_618 + mine, /* Re-aim (merge-corr-w25-sched-nits integrator): carried -- ld2-residues pin zero defect text; fused-tip identical */
            "defect-site census drifted"
        );
        assert_eq!(
            dir_loc("kernel/src"),
            175_459, /* Re-aim (merge-corr-w25-sched-nits integrator): 175_410 + 49 ld2-residues legs fused; live recount */
            "kernel/src dir_loc drifted"
        );
        assert_eq!(dir_loc("kernel/src/sched"), 9_382, "sched dir_loc drifted");
    }

    /// The MERGED sibling heals stay landed (F-SCHED-10..14 are
    /// never regressed): the remote suspend kick arm, the
    /// IN_IRQ_SWITCH/DEFERRED_REAP latch + defer gate, the affinity
    /// state re-check, the `check_replenish` wake re-admissions and
    /// the three enqueue kicks all keep their healed literals.
    /// Expected-red disclosure: the rev pin's armed-side cells on
    /// 15/16/17 + `pending | OPEN` ledger wants flip red on this
    /// lane's heals/assignees -- integrator-owned re-aim class.
    #[test]
    fn armed_and_expected_reds() {
        let body = read_anchor(SCHED);
        // F-SCHED-10 stays healed: remote suspend marks + kicks on
        // the victim's cpu.
        assert!(
            body.contains("remote_suspend_kick") && body.contains("send_preemption_ipi"),
            "F-SCHED-10 heal regressed"
        );
        // F-SCHED-11 stays healed: the IRQ-switch latch + defer gate.
        assert!(
            body.contains("IN_IRQ_SWITCH") && body.contains("DEFERRED_REAP"),
            "F-SCHED-11 heal regressed"
        );
        // F-SCHED-12 stays healed: affinity state re-check.
        assert!(
            body.contains("thread state changed during affinity write"),
            "F-SCHED-12 heal regressed"
        );
        // F-SCHED-13 stays healed: wake re-admissions ride
        // check_replenish; the demote verbatim survives.
        assert!(
            body.contains("check_replenish")
                && body.contains("entry.sched_ctx.replenish(q.local_ticks);"),
            "F-SCHED-13 heal regressed"
        );
        // F-SCHED-14 stays healed: remote enqueue kick sites.
        assert!(
            body.contains("send_preemption_ipi") && body.contains("EnqueueTarget"),
            "F-SCHED-14 heal regressed"
        );
        // The audit pin still carries the frozen armed names and the
        // re-aimed cell comments -- expected-red, never edited
        // beyond the sanctioned assert.
        let ap = read_anchor(AUDIT_PIN);
        for needle in [
            "| pending |",
            "defect_sched10_remote_switch_on_caller_cpu",
            "defect_sched11_reaper_blocking_in_hardirq",
            "defect_sched12_affinity_stale_state",
            "defect_sched13_wake_replenish_resets_period",
            "defect_sched14_remote_enqueue_no_kick",
            PIN_15,
            PIN_16,
            PIN_17,
        ] {
            assert!(ap.contains(needle), "frozen-shape cell {needle} drifted");
        }
        let rp = read_anchor(REV_PIN);
        for needle in [PIN_SR1, PIN_SR2, "audit_defect_pins_flip_and_stay_armed"] {
            assert!(rp.contains(needle), "frozen rev cell {needle} drifted");
        }
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, pair-adjacent
    /// ROWS inside the `| audit-w25-sched |` take(6) window, END
    /// decl + successor_admits hatch), corr doc + sidecar present,
    /// .gitignore negations, gate evidence files, and ASCII on
    /// every authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with(&format!("| {ROW} |")) || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, ROW);
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands after the
        // audit lane's row.
        assert!(
            line_idx(&ledger, &format!("| {ROW} |")) > line_idx(&ledger, "| audit-w25-sched |"),
            "corr row not END-appended after the audit row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_sched_nits;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_sched_nits;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_sched_nits\""),
            "MODS admit absent"
        );
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat: r_corr_w25_sched_attr <
        // r_corr_w25_sched_nits < r_corr_w25_sched_switch_reap.
        let mine_idx = line_idx(&lib, "\"r_corr_w25_sched_nits\"");
        let prev = line_idx(&lib, "\"r_corr_w25_sched_attr\"");
        let next = line_idx(&lib, "\"r_corr_w25_sched_switch_reap\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: inside the take(6) window after the
        // audit-w25-sched row (ambient dup audit seat tolerant).
        let lines: Vec<&str> = lib.lines().collect();
        let ri = lines
            .iter()
            .position(|l| l.contains("\"| audit-w25-sched |\""))
            .expect("ROWS admits | audit-w25-sched |");
        let window: Vec<&str> = lines.iter().skip(ri + 1).take(6).copied().collect();
        assert!(
            window.iter().any(|l| l.contains(&format!("\"| {ROW} |\""))),
            "corr row not pair-adjacent to the audit row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let corr = read_anchor(CORR_DOC);
        for needle in [
            "F-SCHED-15",
            "F-SCHED-16",
            "F-SCHED-17",
            "F-SAS-REV-1",
            "F-SAS-REV-2",
            "Honest negatives",
            "CLOSED",
            "9,382",
            "175,410",
        ] {
            assert!(corr.contains(needle), "corr doc missing {needle}");
        }
        // Whole-file ASCII on every surface this lane authored or
        // appended to (TRACKER/LIB/LEDGER/R0_14 carry pre-existing
        // non-ASCII bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, AUDIT_DOC, SIDECAR] {
            assert_ascii(path);
        }
        // R0_14: ASCII on this lane's Re-aim comment substrings --
        // the table rows carry other lanes' pre-existing non-ASCII
        // comments on the same line.
        let r014 = read_anchor(R0_14);
        for cell in r014.split("<!--") {
            if cell.contains(MARK) {
                assert!(cell.is_ascii(), "non-ASCII re-aim cell in R0_14");
            }
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_sched_nits") || l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        let findings = read_anchor(LEDGER);
        for heading in [
            "### w25-audit-sched findings",
            "### rev-audit-sched findings",
        ] {
            let sec = section(&findings, heading);
            for id in FINDINGS {
                for line in sec.lines().filter(|l| l.contains(id)) {
                    assert!(line.is_ascii(), "non-ASCII {id} row in ledger");
                }
            }
        }
        // Gate logs land under kernel/logs/corr-w25-sched-nits/ --
        // the .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-sched-nits/suite.txt",
            "kernel/logs/corr-w25-sched-nits/audit-flip-base.txt",
            "kernel/logs/corr-w25-sched-nits/audit-flip-head.txt",
            "kernel/logs/corr-w25-sched-nits/rev-flip.txt",
            "kernel/logs/corr-w25-sched-nits/abi-freeze.txt",
            "kernel/logs/corr-w25-sched-nits/cargo-check.txt",
            "kernel/logs/corr-w25-sched-nits/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-sched-nits/**/*.{log,txt}",
            "!kernel/logs/corr-w25-sched-nits/**/*.log",
            "!kernel/logs/corr-w25-sched-nits/**/*.txt",
            "!kernel/logs/solo-integration/corr-sched-nits.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
