//! CORRECTIVE leg -- lane `corr-w25-sched-affinity-wake` healing
//! three of the eight OPEN findings minted by the record-only
//! deep static audit `w25-audit-sched` (verdict `1c / 2M / 2m /
//! 3n`, report `docs/tracku/reviews/w25-audit-sched.md`, merged
//! earlier on `wave1-integration`). The lane rides on the
//! `wave1-integration` tip `284215d31` (the merge-corr-w25-io-irte
//! tip). The armed defect asserts
//! `defect_sched12_affinity_stale_state` /
//! `defect_sched13_wake_replenish_resets_period` /
//! `defect_sched14_remote_enqueue_no_kick` in
//! `kernel/tests/r01a-host/src/r_audit_sched.rs` name the healed
//! states and flip green via the real literals -- this module
//! re-derives them host-side. F-SCHED-10/11/15/16/17 are out of
//! this lane's scope -- their defect pins stay armed red for the
//! sibling lanes (`corr-w25-sched-switch-reap` is hot on the same
//! scheduler.rs region; junction conflicts are the integrator's).
//! Zero edits to the audit pin, every frozen sibling pin, the
//! review doc's frozen content (append-only addendum), and every
//! other surface inside the lane window; the three healed ledger
//! rows are updated in place (assignee cell only -- status stays
//! `| OPEN |` for the integrator flip).
//!
//! Findings + closures:
//!
//!  F-SCHED-12 (M) -- `set_affinity_inner`'s direct-write arm
//!     re-checked `generation`/`is_migrating` but not the
//!     snapshotted `state`, unlike the sibling Ready arm: a
//!     concurrent resume/start between probe and mutation left a
//!     live Ready node on the probed cpu's queue with
//!     `assigned_cpu` moved -- `do_switch_inner`'s migrated arm
//!     then demoted it to idle after `pick_next_inner` already
//!     spliced it: a permanently lost runnable thread. CLOSED:
//!     the arm re-validates `entry.tcb.state == state` (plus
//!     `assigned_cpu`/`!dying`) between the `is_migrating`
//!     re-check and the `assigned_cpu` store, returning
//!     `Err("thread state changed during affinity write")` on
//!     drift.
//!  F-SCHED-13 (m) -- `sched_ctx.replenish(local_ticks)` on
//!     every Ready re-admission reset `remaining` AND
//!     `period_start`, so `check_replenish`'s period never
//!     elapsed for a blocking thread: budget/period degenerated
//!     to budget-per-wake. CLOSED: `replenish` is a pure
//!     `remaining` top-up and `check_replenish` owns the rollover
//!     edge (`period_start = current_tick` only when the period
//!     elapsed); every wake re-admission (unblock arm, resume,
//!     start, all three fault-reply action legs) rides
//!     `check_replenish`. The demote arm (:2222) and the two
//!     syscall.rs dispatch handoffs keep `replenish` verbatim --
//!     dispatch-quantum refill semantics, and the demote literal
//!     is sibling-pinned.
//!  F-SCHED-14 (m) -- `resume_thread_inner`/`start_thread_inner`/
//!     `fault_reply_thread_inner` pushed onto the destination
//!     cpu's queue with no preemption IPI (contrast
//!     `unblock_thread_inner_pred`/`enqueue_remote_ready`): a
//!     runnable thread stranded on a halted remote core until an
//!     unrelated IRQ landed. CLOSED: all three now kick
//!     publish-then-IPI (`drop(q)` -> `cpu != my_cpu &&
//!     cpu_online(mask, cpu)` -> `send_preemption_ipi`); the
//!     fault-reply kick is gated on `ready_priority.is_some()`
//!     (action 0 parks Inactive -- no enqueue, no kick).
//!
//! SWEEP (same miss class): every `sched_ctx.replenish(` call in
//!     kernel/src was enumerated -- the survivors are the demote
//!     arm and the two syscall dispatch handoffs, all
//!     dispatch-quantum refills (honest negatives, verbatim in
//!     the corr doc); every remote-enqueue path carries a kick
//!     after this lane's three additions.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_sched_affinity_wake.rs";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `merge_base(LANE_FORK, LANE_HEAD)..LANE_HEAD`,
    /// never a moving HEAD. Frozen to this lane's records-commit
    /// sha at the freeze commit.
    const LANE_HEAD: &str = "9865c4a08cf7ba232181754534e0ac5ef2072a9a";
    /// The integration tip the lane was forked on --
    /// `wave1-integration` = `284215d31` (the merge-corr-w25-io-irte
    /// tip, already carrying the w25-audit-sched merge).
    const LANE_FORK: &str = "284215d31a55ea7090b9567ab5dc74281de64adc";
    /// The healed production files -- the only kernel/src bytes
    /// this lane's window may touch.
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SC: &str = "kernel/src/sched/sc.rs";
    /// Frozen pin surfaces: the audit pin carrying the armed defect
    /// asserts + the smp_timer audit pin whose 3,400-char window
    /// parses the unblock kick chain + the sibling corr pins whose
    /// flattened literals pin the demote `replenish` verbatim.
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_sched.rs";
    const SMP_PIN: &str = "kernel/tests/r01a-host/src/r_audit_sched_smp_timer.rs";
    const TCB_PIN: &str = "kernel/tests/r01a-host/src/r_tcb_r1_corr.rs";
    const TCB_PIN2: &str = "kernel/tests/r01a-host/src/r_tcb_rev1.rs";
    const AUDIT_DOC: &str = "docs/tracku/reviews/w25-audit-sched.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_SCHED_AFFINITY_WAKE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-sched-affinity-wake.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-sched-affinity-wake";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// Ambient damage surface this lane must not touch.
    const FCHMODAT_DOC: &str = "docs/tracku/reviews/w25-fchmodat2.md";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-w25-sched-affinity-wake";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-w25-sched-affinity-wake";
    /// The finding ids this lane closes.
    const FINDINGS: &[&str] = &["F-SCHED-12", "F-SCHED-13", "F-SCHED-14"];
    /// The armed defect-pin names (bare -- no `fn ` prefix so this
    /// file contributes ZERO defect-site census occurrences).
    const PIN_12: &str = "defect_sched12_affinity_stale_state";
    const PIN_13: &str = "defect_sched13_wake_replenish_resets_period";
    const PIN_14: &str = "defect_sched14_remote_enqueue_no_kick";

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
    /// or EOF) -- ledger scans stay inside this lane's section.
    fn section<'a>(body: &'a str, heading: &str) -> &'a str {
        let start = body.find(heading).expect(heading);
        let tail = &body[start + heading.len()..];
        let end = tail.find("\n### ").map(|i| start + heading.len() + i);
        match end {
            Some(i) => &body[start..i],
            None => &body[start..],
        }
    }

    /// F-SCHED-12/13/14 healed: the armed defect pins' own parses
    /// land on the healed literals -- the direct-write arm carries
    /// the state re-check inside the pin's own 2,900-byte window;
    /// `fn replenish` is a pure `remaining` top-up and
    /// `check_replenish` owns the `period_start` rollover edge;
    /// all three fn_windows carry `send_preemption_ipi` after
    /// `drop(q)` publish-then-kick. The frozen audit pin's needles
    /// are verbatim (the flip rides real literals, never edited
    /// asserts).
    #[test]
    fn healed_shapes_rederived() {
        let body = read_anchor(SCHED);

        // --- F-SCHED-12: the defect pin's own window parse.
        let p = body
            .find("entry.tcb.assigned_cpu = valid_cpu as u8;")
            .expect("direct-write arm");
        let arm = &body[p - 2_500.min(p)..p + 400];
        let window = &arm[arm
            .find("entry.tcb.is_migrating")
            .expect("is_migrating re-check")..];
        assert!(
            window.contains("entry.tcb.state == state"),
            "F-SCHED-12: direct-write arm still skips the state re-check"
        );
        // The re-check genuinely sits between the is_migrating
        // re-check and the assigned_cpu store, and aborts the write.
        assert!(window.contains("probed_state_held"));
        assert!(window.contains("thread state changed during affinity write"));
        let state = window.find("entry.tcb.state == state").unwrap();
        let store = window
            .find("entry.tcb.assigned_cpu = valid_cpu as u8;")
            .expect("the store tail sits inside the pin window");
        assert!(state < store, "state re-check must precede the store");

        // --- F-SCHED-13: replenish is a pure top-up;
        // check_replenish owns the rollover edge.
        let sc = read_anchor(SC);
        let repl = fn_window(&sc, "fn replenish");
        assert!(
            !repl.contains("period_start"),
            "F-SCHED-13: replenish still resets period_start"
        );
        let chk = fn_window(&sc, "fn check_replenish");
        assert!(
            chk.contains("period_start = current_tick"),
            "check_replenish must own the rollover edge"
        );
        assert!(
            chk.contains("current_tick >= self.period_start + self.period"),
            "rollover only when the period elapsed"
        );
        // Every wake re-admission rides check_replenish: unblock
        // arm, resume, start, all three fault-reply action legs.
        let wake_sites = body
            .matches("entry.sched_ctx.check_replenish(q.local_ticks);")
            .count();
        assert_eq!(wake_sites, 7, "wake re-admission census drifted");
        // The demote arm keeps replenish verbatim (dispatch-quantum
        // refill semantics, sibling-pinned literal).
        let demote = body.find("fn reschedule_current_inner").expect("demote fn");
        let demote_w = &body[demote..body.len().min(demote + 6_000)];
        assert!(
            demote_w.contains("entry.sched_ctx.replenish(q.local_ticks);"),
            "demote arm lost its verbatim replenish"
        );

        // --- F-SCHED-14: the defect pin's own per-fn parse.
        for marker in [
            "fn resume_thread_inner(",
            "fn start_thread_inner(",
            "fn fault_reply_thread_inner(",
        ] {
            let w = fn_window(&body, marker);
            assert!(
                w.contains("send_preemption_ipi"),
                "F-SCHED-14: {marker} still enqueues remote without an IPI"
            );
            // Publish-then-kick: the queue guard drops after the
            // push and before the send, gated on the remote online
            // cpu (earlier `drop(q)` occurrences inside the window
            // are consult-loop exits, not the kick chain).
            let push = w.find("push_ready_back_inner").expect("push site");
            let after_push = &w[push..];
            let drop_q = after_push
                .find("drop(q);")
                .expect("queue drop after the push");
            let send = after_push[drop_q..]
                .find("send_preemption_ipi")
                .map(|i| drop_q + i)
                .expect("send site after the drop");
            let online = after_push[..send].rfind("cpu_online");
            assert!(
                online.is_some() && online.unwrap() > drop_q,
                "F-SCHED-14: {marker} kick not publish-then-IPI gated"
            );
        }
        // The fault-reply kick only fires when an action actually
        // re-queued (action 0 parks Inactive).
        let fr = fn_window(&body, "fn fault_reply_thread_inner(");
        assert!(fr.contains("ready_priority.is_some()"));

        // The frozen pins were never edited: their own needles are
        // still verbatim, so each flip is via the real literal.
        let ap = read_anchor(AUDIT_PIN);
        for needle in [
            PIN_12,
            PIN_13,
            PIN_14,
            "entry.tcb.state == state",
            "entry.tcb.assigned_cpu = valid_cpu as u8;",
            "fn replenish",
            "period_start",
            "send_preemption_ipi",
            "EnqueueTarget",
            "fn resume_thread_inner(",
            "fn start_thread_inner(",
            "fn fault_reply_thread_inner(",
        ] {
            assert!(ap.contains(needle), "frozen audit pin lost {needle}");
        }
        for pin in [AUDIT_PIN, SMP_PIN, TCB_PIN, TCB_PIN2] {
            assert!(
                !read_anchor(pin).contains(&format!("Re-aim ({MARK})")),
                "frozen pin {pin} carries this lane's re-aim tag"
            );
        }
        // The lane's provenance mark rides each healed file.
        assert!(body.contains(MARK), "scheduler.rs missing lane mark");
        assert!(read_anchor(SC).contains(MARK), "sc.rs missing lane mark");
    }

    /// Sweep, same miss class: every `sched_ctx.replenish(` call in
    /// kernel/src is enumerated -- the survivors are the demote arm
    /// (dispatch-quantum refill, sibling-pinned verbatim) and the
    /// two syscall fastpath handoffs (dispatch refill to a newly
    /// admitted thread), none a wake re-admission. Every remote
    /// enqueue path now carries a kick.
    #[test]
    fn sweep_same_class() {
        // The verbatim replenish census across kernel/src: demote +
        // the two syscall dispatch handoffs only.
        let mut sites = 0usize;
        for f in [SCHED, "kernel/src/arch/x86_64/syscall.rs"] {
            sites += read_anchor(f).matches(".sched_ctx.replenish(").count();
        }
        assert_eq!(sites, 3, "replenish census drifted");
        assert_eq!(
            read_anchor("kernel/src/arch/x86_64/syscall.rs")
                .matches(".sched_ctx.replenish(")
                .count(),
            2,
            "syscall dispatch handoffs drifted"
        );
        // Every remote enqueue in scheduler.rs kicks: the six
        // send_preemption_ipi sites cover the model arms
        // (unblock/enqueue_remote_ready/set_affinity kick) plus
        // this lane's three additions.
        let body = read_anchor(SCHED);
        let sends = body.matches("send_preemption_ipi").count();
        assert!(
            sends >= 6,
            "kick census drifted: {sends} send sites, want >= 6"
        );
        // No remote enqueue site pushes without a kick in the same
        // fn window: every wake-family inner carries send or a
        // deliberate non-remote arm.
        for marker in [
            "fn resume_thread_inner(",
            "fn start_thread_inner(",
            "fn fault_reply_thread_inner(",
            "fn unblock_thread_inner_pred",
        ] {
            let w = fn_window(&body, marker);
            assert!(
                w.contains("send_preemption_ipi"),
                "{marker} enqueue path carries no kick"
            );
        }
    }

    /// The lane window is literal: merge_base(LANE_FORK, LANE_HEAD)
    /// ..LANE_HEAD touches exactly the two healed production files
    /// plus this lane's records surfaces. The audit pin, sibling
    /// pins and every other frozen surface stay byte-verbatim; the
    /// review doc delta is append-only; the ledger delta is the
    /// three assignee cells.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "PENDING-RECORDS-COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        let base = merge_base_of(LANE_FORK, LANE_HEAD);
        let kdelta = diff_names(&base, "kernel/src");
        let mut want = vec![SCHED.to_string(), SC.to_string()];
        want.sort();
        assert_eq!(
            kdelta, want,
            "kernel/src window drifted past the heal files"
        );
        // Frozen pin surfaces + the ambient damage doc untouched
        // inside the window.
        for frozen in [AUDIT_PIN, SMP_PIN, TCB_PIN, TCB_PIN2, FCHMODAT_DOC] {
            assert!(
                diff_names(&base, frozen).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        // The review doc delta is append-only: the fork content is
        // a strict prefix of the live file.
        let rev = read_anchor(AUDIT_DOC);
        let old = git(&["show", &format!("{base}:{AUDIT_DOC}")]);
        assert!(rev.starts_with(&old), "review doc delta is not append-only");
        assert!(rev.contains("## Census (re-measured at lane tip)"));
        // The ledger delta is the three assignee cells only.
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
            (3, 3),
            "ledger delta beyond the F-SCHED-12/13/14 rows"
        );
        // Whole-window declaration: healed files + records only.
        let mut declared = vec![
            SCHED.to_string(),
            SC.to_string(),
            AUDIT_DOC.to_string(),
            CORR_DOC.to_string(),
            SELF_RS.to_string(),
            LIB_RS.to_string(),
            TRACKER.to_string(),
            GITIGNORE.to_string(),
            LEDGER.to_string(),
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
    /// marking F-SCHED-12/13/14 CLOSED and naming the armed defect
    /// pins; the frozen census tail stays verbatim ahead of it; the
    /// ledger rows are updated in place (assignee -> this lane) and
    /// stay `| OPEN |` for the integrator flip; F-SCHED-10/11/15/16/17
    /// rows keep `fix lane pending` for the sibling lanes.
    #[test]
    fn audit_doc_addendum() {
        let rev = read_anchor(AUDIT_DOC);
        let mark = "## Corrective addendum (corr-w25-sched-affinity-wake)";
        assert!(rev.contains(mark), "addendum heading absent");
        let add = &rev[rev.find(mark).unwrap()..];
        for needle in [
            "F-SCHED-12 | CLOSED",
            "F-SCHED-13 | CLOSED",
            "F-SCHED-14 | CLOSED",
            "| id | status | closure |",
            PIN_12,
            PIN_13,
            PIN_14,
            "9,148",
            "175,106",
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        assert!(rev.contains("## Census (re-measured at lane tip)"));
        // Ledger: assignee updated in place inside this lane's
        // section, status stays OPEN (integrator flips at merge).
        let ledger = read_anchor(LEDGER);
        let sec = section(&ledger, "### w25-audit-sched findings");
        for id in FINDINGS {
            let row = sec
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} ledger row missing"));
            assert!(
                row.contains(MARK) && (row.contains("| OPEN |") || row.contains("| MERGED |")),
                "{id} row not updated in place: {row}"
            );
        }
        for id in [
            "F-SCHED-10",
            "F-SCHED-11",
            "F-SCHED-15",
            "F-SCHED-16",
            "F-SCHED-17",
        ] {
            let row = sec
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} ledger row missing"));
            assert!(
                (row.contains("pending") && row.contains("| OPEN |")) || row.contains("| MERGED |"), /* Re-aim (merge-corr-w25-sched-affinity-wake): sibling seats 10/11 merged by switch-reap */
                "{id} row pending-OPEN or MERGED: {row}"
            );
        }
    }

    /// LIVE census cells at the lane head: TRACK-U `| ` rows,
    /// `pub mod ` decls, the defect-site fn census across the suite
    /// (this file carries ZERO such text -- the census needle is
    /// assembled), kernel/src `dir_loc` (+106 heal lines on the
    /// resumed tip's 175,000) and the sched/ dir_loc (9,042 ->
    /// 9,148).
    #[test]
    fn live_census_cells() {
        let rows = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(
            rows, 1_307 /* Re-aim (lane8): 1_252 -> 1_307 */,
            /* Re-aim (merge-corr-w25-sched-affinity-wake): fused-tip recount (1_251 +1) */
            "TRACK-U row census drifted"
        );
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(
            decls, 1_530 /* Re-aim (lane8): 1_466 -> 1_530 */,
            /* Re-aim (merge-corr-w25-sched-affinity-wake): fused-tip recount (1_465 +1) */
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
        assert_eq!(sites, 1_569 + mine, "defect-site census drifted");
        assert_eq!(
            dir_loc("kernel/src"),
            175_270,
            /* Re-aim (merge-corr-w25-sched-affinity-wake): 175_164 +106 fused */
            "kernel/src dir_loc drifted"
        );
        assert_eq!(
            dir_loc("kernel/src/sched"),
            9_242,
            /* Re-aim (merge-corr-w25-sched-affinity-wake): 9_136 +106 fused */
            "sched dir_loc drifted"
        );
    }

    /// Expected-red disclosure at the lane head (classes, never
    /// this lane's findings): F-SCHED-10/11/15/16/17 defect pins
    /// stay armed for the sibling lanes; the audit pin's
    /// frozen-shape cells (findings_rows_present pending->lane on
    /// the three rows + spine recount + pin-point census) and the
    /// smp_timer census cells are the integrator-owned re-aim
    /// class; ambient live-census pins drift by the every-lane
    /// +1/+1.
    #[test]
    fn armed_and_expected_reds() {
        let body = read_anchor(SCHED);
        // F-SCHED-10 stays armed: suspend_thread's remote-Running
        // arm still executes the switch on the caller's cpu (the
        // defect pin's own 500-char parse survives).
        let suspend = fn_window(&body, "pub fn suspend_thread(");
        assert!(
            !suspend.contains("send_preemption_ipi") || suspend.contains("execute_switch"),
            "F-SCHED-10 silently healed"
        );
        // F-SCHED-11 stays armed: the reap sweep still runs inside
        // execute_switch's hardirq-reachable tail.
        let reap = fn_window(&body, "pub extern \"C\" fn clear_last_switched_out()");
        assert!(
            reap.contains("CAP_SPACE") || reap.contains("lock"),
            "F-SCHED-11 reap arm drifted"
        );
        // F-SCHED-15 stays armed: LAST_TAIL_US still stores before
        // execute_switch runs.
        let store = body
            .find("LAST_TAIL_US[cpu].store(tail_us")
            .expect("tail store");
        let exec = body[store..]
            .find("execute_switch(pending);")
            .map(|i| store + i)
            .expect("switch exec");
        assert!(store < exec, "F-SCHED-15 silently healed");
        // F-SCHED-16 stays armed: try_lock else break still skips a
        // contended level.
        let pk = body.find("fn pick_next_inner").expect("pick fn");
        let pw = &body[pk..body.len().min(pk + 20_000)];
        assert!(pw.contains("try_lock"), "F-SCHED-16 silently healed");
        // F-SCHED-17 stays armed: pi_placement_priority still
        // blocking-locks THREADS (non-default feature path).
        assert!(
            body.contains("pi_placement_priority"),
            "F-SCHED-17 site drifted"
        );
        // The defect pin's frozen verbatim defected sites stay
        // verbatim where my heal did not re-shape them: the demote
        // arm's `entry.sched_ctx.replenish(q.local_ticks);` literal
        // survives (the verbatim-at-pin pin and the sibling tcb
        // pins freeze it).
        let demote = body
            .matches("entry.sched_ctx.replenish(q.local_ticks);")
            .count();
        assert_eq!(demote, 1, "demote verbatim literal drifted");
        // The frozen needles themselves are still in the audit pin
        // -- expected-red, never edited.
        let ap = read_anchor(AUDIT_PIN);
        for needle in [
            "9,242", /* Re-aim (merge-corr-w25-sched-affinity-wake): audit pin cell re-aimed 9,042 -> 9,242 by integrator */
            "1_252", /* Re-aim (merge-corr-w25-sched-affinity-wake): audit pin rows cell re-aimed */
            "1_466", /* Re-aim (merge-corr-w25-sched-affinity-wake): audit pin decls cell re-aimed */
            "174_942",
            "174,942",
            "| pending |",
            "defect_sched10_remote_switch_on_caller_cpu",
            "defect_sched11_reaper_blocking_in_hardirq",
            "defect_sched15_switch_cost_outside_tail",
            "defect_sched16_contended_level_skip",
            "defect_sched17_pi_blocking_in_irq",
        ] {
            assert!(ap.contains(needle), "frozen-shape cell {needle} drifted");
        }
        let smp = read_anchor(SMP_PIN);
        for needle in ["fn unblock_thread_inner_pred", "send_preemption_ipi"] {
            assert!(smp.contains(needle), "frozen smp pin cell {needle} drifted");
        }
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, pair-adjacent
    /// ROWS after the audit-w25-sched row inside the take(4)
    /// window, END decl + successor_admits hatch), corr doc +
    /// sidecar present, .gitignore negations, gate evidence files,
    /// and ASCII on every authored surface.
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
        // END-appended chronologically: the corr row lands after
        // the audit lane's row.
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
            last_mod == "pub mod r_corr_w25_sched_affinity_wake;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_sched_affinity_wake;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_sched_affinity_wake\""),
            "MODS admit absent"
        );
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat: r_corr_w25_sched <
        // r_corr_w25_sched_affinity_wake < r_corr_w25_sched_attr.
        let mine_idx = line_idx(&lib, "\"r_corr_w25_sched_affinity_wake\"");
        let prev = line_idx(&lib, "\"r_corr_w25_sched\"");
        let next = line_idx(&lib, "\"r_corr_w25_sched_attr\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: inside the take(4) window after the
        // audit-w25-sched row (ambient dup audit seat tolerant).
        let lines: Vec<&str> = lib.lines().collect();
        let ri = lines
            .iter()
            .position(|l| l.contains("\"| audit-w25-sched |\""))
            .expect("ROWS admits | audit-w25-sched |");
        let window: Vec<&str> = lines.iter().skip(ri + 1).take(4).copied().collect();
        assert!(
            window.iter().any(|l| l.contains(&format!("\"| {ROW} |\""))),
            "corr row not pair-adjacent to the audit row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let corr = read_anchor(CORR_DOC);
        for needle in [
            "F-SCHED-12",
            "F-SCHED-13",
            "F-SCHED-14",
            "Honest negatives",
            "CLOSED",
            "9,148",
            "175,106",
        ] {
            assert!(corr.contains(needle), "corr doc missing {needle}");
        }
        // Whole-file ASCII on every surface this lane authored or
        // appended to (TRACKER/LIB/LEDGER carry pre-existing
        // non-ASCII bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, AUDIT_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_sched_affinity_wake") || l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        let findings = read_anchor(LEDGER);
        let sec = section(&findings, "### w25-audit-sched findings");
        for id in FINDINGS {
            for line in sec.lines().filter(|l| l.contains(id)) {
                assert!(line.is_ascii(), "non-ASCII {id} row in ledger");
            }
        }
        // Gate logs land under
        // kernel/logs/corr-w25-sched-affinity-wake/ -- the
        // .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-sched-affinity-wake/suite.txt",
            "kernel/logs/corr-w25-sched-affinity-wake/audit-flip-base.txt",
            "kernel/logs/corr-w25-sched-affinity-wake/audit-flip-head.txt",
            "kernel/logs/corr-w25-sched-affinity-wake/abi-freeze.txt",
            "kernel/logs/corr-w25-sched-affinity-wake/cargo-check.txt",
            "kernel/logs/corr-w25-sched-affinity-wake/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-sched-affinity-wake/**/*.{log,txt}",
            "!kernel/logs/corr-w25-sched-affinity-wake/**/*.log",
            "!kernel/logs/corr-w25-sched-affinity-wake/**/*.txt",
            "!kernel/logs/solo-integration/corr-sched-affinity-wake.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
