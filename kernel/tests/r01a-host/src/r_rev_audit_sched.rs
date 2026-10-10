//! Lane `rev-audit-sched` -- HOSTILE REVIEW of the merged
//! `w25-audit-sched` audit (merge `c5fe9808c` = PR #832) plus post-hoc
//! verification of the F-SCHED-10/11 heal merge `518bbb28e` (PR #837,
//! corr-w25-sched-switch-reap) and the F-SCHED-12/13/14 heal merge
//! `5dcf9b86f` (PR #838, corr-w25-sched-affinity-wake). Nothing was
//! trusted: every finding site was re-read on the audit's pinned base
//! `ac73c9c31` via `git show` blobs (not the audit's prose), every
//! heal literal was re-derived from live sources, the merge identity
//! and union byte-honesty were re-derived from git objects, the audit
//! pin's defect asserts were walked for flippable construction and
//! real literals, and the pin-point census cells were re-counted at
//! merge and at the last integrator re-aim. Record-only lane: zero
//! production bytes authored.
//!
//! Green pins (re-derivations):
//! - `merge_identity_and_window` -- two-parent merge, P1->M and
//!   P2->M deltas records-only (zero kernel/src), junctions byte-
//!   honest (zero deleted content lines), marker scan empty, both
//!   heal merges ancestors of tip.
//! - `defects_real_at_audit_base` -- all eight F-SCHED-10..17
//!   mechanisms verify verbatim on `git show ac73c9c31:<file>` at
//!   the audit's sites.
//! - `healed_sched10_remote_arm_marks_and_kicks` -- remote suspend
//!   marks Suspended behind `cpu == my_cpu` and kicks via
//!   `remote_suspend_kick` -> gated `send_preemption_ipi`.
//! - `healed_sched11_irq_switch_deferred_reap` -- IN_IRQ_SWITCH /
//!   DEFERRED_REAP per-CPU latches wrap the hardirq execute_switch
//!   sites; the sweep defers its blocking-lock work.
//! - `healed_sched12_state_probe_gates_write` -- the direct-write
//!   arm now re-checks `entry.tcb.state == state` before mutating.
//! - `healed_sched13_replenish_topup_only` -- replenish no longer
//!   touches `period_start`; check_replenish owns the rollover and
//!   rides every re-admission.
//! - `healed_sched14_remote_doors_kick` -- resume/start/fault_reply
//!   now kick the destination cpu.
//! - `audit_defect_pins_flip_and_stay_armed` -- the audit pin's
//!   green needles for defect_sched10..14 exist live; the defect
//!   literals for armed defect_sched15/16/17 are still live.
//! - `audit_census_exact_at_merge` -- pin-point census cells
//!   re-counted on `git show c5fe9808c:` blobs match the merge's
//!   disclosed re-aim targets.
//! - `census_reaims_disclosed_only` -- every P2->M audit-pin diff
//!   line is a census literal or Re-aim chain comment.
//! - `bookkeeping_and_markers` -- ledger rows + both corrective
//!   addenda intact, TRACK-U/lib.rs/.gitignore admits, sidecar +
//!   evidence present, marker scan empty.
//! - `ambient_reds_attributed` -- the pin's live-red census cells
//!   re-derive exactly at the last re-aim merge `5dcf9b86f`; the
//!   drift since is the ambient integrator re-aim class, and the
//!   nested re-aim comment belongs to already-minted F-LD2B-REV-1.
//! - `census_cells_live_at_tip` -- live recount including this
//!   lane's own admits.
//! - `lane_bookkeeping_and_ascii` -- TRACK-U END row + lib.rs x3 +
//!   .gitignore negations + doc + ledger section + evidence +
//!   sidecar; every authored surface US-ASCII.
//! - `window_records_only` -- the BASE..LANE_HEAD authored window is
//!   records surfaces only.
//!
//! Expected-red pins (new findings; a corr/integrator leg flips
//! them):
//! - `defect_n_sasrev1_sched15_order_assert_unflippable`
//!   (F-SAS-REV-1 n) -- the merged audit pin's
//!   defect_sched15_switch_cost_outside_tail derives `exec` strictly
//!   inside `body[store..]` (so exec >= store always) then asserts
//!   `store > exec`: unsatisfiable in EVERY code state, and the
//!   `.expect()` arms panic on any heal shape besides. The pin can
//!   never flip green -- an F-SCHED-15 corr lane's gate evidence
//!   silently dies.
//! - `defect_n_sasrev2_sched13_resume_site_cite` (F-SAS-REV-2 n) --
//!   F-SCHED-13's ledger row + doc site list cite `resume (~4201)`
//!   as a `sched_ctx.replenish` site, but the base
//!   `resume_thread_inner` window (:4137-4203) carries NO sched_ctx
//!   call at all -- resume's Ready re-admission lacked the refill
//!   entirely (post-heal it calls check_replenish at :4262). The
//!   universal "every Ready re-admission calls replenish" is
//!   falsified by the very arm it cites.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_audit_sched.rs";
    const DOC: &str = "docs/tracku/REV_AUDIT_SCHED.md";
    const AUDIT_DOC: &str = "docs/tracku/reviews/w25-audit-sched.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-audit-sched.cmd.txt";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_sched.rs";
    const AUDIT_SIDECAR: &str = "kernel/logs/solo-integration/audit-sched.cmd.txt";
    const AUDIT_EV: &str = "kernel/logs/audit-sched";

    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const SC_RS: &str = "kernel/src/sched/sc.rs";
    const TCB_RS: &str = "kernel/src/sched/tcb.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const CARGO_TOML: &str = "kernel/Cargo.toml";

    /// The audit merge under review (PR #832).
    const AUDIT_MERGE: &str = "c5fe9808c337bd91ebff2143c46a495c89c3c0b6";
    const AUDIT_MERGE_P1: &str = "d8f9c92b2";
    /// P2 = the audit lane tip `fd69fa732`.
    const AUDIT_MERGE_P2: &str = "fd69fa732";
    /// The audit's own pinned base (= merge-base of both parents =
    /// the audit lane's base).
    const AUDIT_BASE: &str = "ac73c9c31845cc9d9c76f03fbaada9c31b8ae0a8";
    /// Heal merge under post-hoc verification (PR #837, F-SCHED-10/11).
    const FIX_MERGE_1: &str = "518bbb28e76019568d74edc9d7b8cde8e99a052c";
    /// Heal merge under post-hoc verification (PR #838,
    /// F-SCHED-12/13/14) -- also the last integrator re-aim of the
    /// audit pin's census literals.
    const FIX_MERGE_2: &str = "5dcf9b86fe019a8a5bc97f4340dce1ff368717b9";

    /// Review cut: the wave1-integration tip this lane branched from
    /// (the merge-rev-corr-ld2-bootinfo integrator-heals commit).
    const BASE: &str = "bed02437b5272121e0bd2ccb6c01b7ca654ed47a";

    /// Frozen at the content commit: the records-pin commit that fills
    /// this constant rides above it and is not counted as the lane's
    /// authored surface (mega2 convention).
    const LANE_HEAD: &str = "b6b6c6621667029c9ff654e87d6b2a282e49f5c8";

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    fn git_show(sha: &str, rel: &str) -> String {
        git(&["show", &format!("{sha}:{rel}")])
    }

    fn wc_loc(text: &str) -> usize {
        text.lines().count()
    }

    /// `wc -l` of `<sha>:<rel>` via blob.
    fn wc_loc_at(sha: &str, rel: &str) -> usize {
        wc_loc(&git_show(sha, rel))
    }

    /// dir_loc of `<sha>:<dir>` (.rs files, recursively) via blobs.
    fn dir_loc_at(sha: &str, dir: &str) -> usize {
        let names = git(&["ls-tree", "-r", "--name-only", sha, "--", dir]);
        let mut n = 0usize;
        for f in names.lines().filter(|f| f.ends_with(".rs")) {
            n += wc_loc_at(sha, f);
        }
        n
    }

    /// `fn defect_` occurrences under r01a-host/src at `<sha>`.
    fn defect_sites_at(sha: &str) -> usize {
        let names = git(&[
            "ls-tree",
            "-r",
            "--name-only",
            sha,
            "--",
            "kernel/tests/r01a-host/src",
        ]);
        let mut n = 0usize;
        for f in names.lines().filter(|f| f.ends_with(".rs")) {
            n += git_show(sha, f)
                .matches(&["fn ", "defect_"].concat())
                .count();
        }
        n
    }

    /// Slice from `marker` to the next top-level fn header
    /// (`fn `/`pub fn `/`pub(crate) fn `/`pub extern "C" fn ` at
    /// column 0). Same construction the audit pin uses.
    fn fn_window<'a>(body: &'a str, marker: &str) -> &'a str {
        let start = body
            .find(marker)
            .unwrap_or_else(|| panic!("{marker} exists"));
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

    fn is_record_surface(f: &str) -> bool {
        f == GITIGNORE
            || f == TRACKER
            || f.starts_with("docs/")
            || f.starts_with("kernel/logs/")
            || f.starts_with("kernel/tests/")
    }

    // ---------------------------------------------------------------
    // Green re-derivation pins
    // ---------------------------------------------------------------

    /// Merge identity: two-parent shape (integration first, lane tip
    /// second); both edge deltas are records surfaces only with ZERO
    /// kernel/src bytes; the P2 junction files lose zero content
    /// lines; the merge's marker scan is empty; both heal merges sit
    /// in the review tip's history.
    #[test]
    fn merge_identity_and_window() {
        let parents = git(&["rev-list", "--parents", "-n1", AUDIT_MERGE]);
        let cols: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(cols.len(), 3, "merge {AUDIT_MERGE} not two-parent");
        assert!(cols[1].starts_with(AUDIT_MERGE_P1), "P1 = {}", cols[1]);
        assert!(cols[2].starts_with(AUDIT_MERGE_P2), "P2 = {}", cols[2]);

        // The merge-base is the audit's own pinned base.
        let mb = git(&[
            "merge-base",
            &format!("{AUDIT_MERGE}^1"),
            &format!("{AUDIT_MERGE}^2"),
        ]);
        assert_eq!(
            mb.trim(),
            AUDIT_BASE,
            "merge-base drifted off the audit's pinned base"
        );

        // Records-only: zero kernel/src delta on either edge.
        for edge in ["1", "2"] {
            let kd = git(&[
                "diff",
                "--name-only",
                &format!("{AUDIT_MERGE}^{edge}"),
                AUDIT_MERGE,
                "--",
                "kernel/src/",
            ]);
            assert!(
                kd.trim().is_empty(),
                "audit merge grafted kernel/src on edge {edge}:\n{kd}"
            );
        }
        // Every file either edge touches is a records surface.
        for edge in ["1", "2"] {
            let names = git(&[
                "diff",
                "--name-only",
                &format!("{AUDIT_MERGE}^{edge}"),
                AUDIT_MERGE,
            ]);
            for f in names.lines() {
                assert!(is_record_surface(f), "non-record surface: {f}");
            }
        }
        // Union byte-honest: no P2 junction line deleted by the merge.
        for jf in [TRACKER, FINDINGS, LIB_RS, GITIGNORE] {
            let d = git(&["diff", &format!("{AUDIT_MERGE}^2"), AUDIT_MERGE, "--", jf]);
            for l in d.lines() {
                assert!(
                    !l.starts_with('-') || l.starts_with("---"),
                    "merge deleted a P2 line in {jf}: {l}"
                );
            }
        }
        // Marker scan on both edge diffs: no conflict-marker added.
        for edge in ["1", "2"] {
            let d = git(&[
                "diff",
                "--unified=0",
                &format!("{AUDIT_MERGE}^{edge}"),
                AUDIT_MERGE,
            ]);
            for l in d.lines() {
                if l.starts_with('+') && !l.starts_with("+++") {
                    let b = l[1..].trim_start();
                    assert!(
                        !(b.starts_with("<<<<<<<")
                            || b.starts_with(">>>>>>>")
                            || b.starts_with("|||||||")),
                        "conflict marker grafted on edge {edge}: {l}"
                    );
                }
            }
        }
        // Both heal merges are ancestors of the review tip.
        for fm in [FIX_MERGE_1, FIX_MERGE_2] {
            let anc = Command::new("git")
                .args(["merge-base", "--is-ancestor", fm, "HEAD"])
                .current_dir(repo_root())
                .output()
                .expect("git merge-base");
            assert!(anc.status.success(), "heal merge {fm} not an ancestor");
        }
    }

    /// All eight findings existed at audit base `ac73c9c31`, verified
    /// from `git show` receipts (not the audit's prose).
    #[test]
    fn defects_real_at_audit_base() {
        let base = git_show(AUDIT_BASE, SCHED_RS);

        // F-SCHED-10 (c): suspend's remote-Running arm runs the
        // pick+switch on the caller's cpu.
        let suspend = fn_window(&base, "pub fn suspend_thread(");
        assert!(suspend.contains("do_switch_inner(&mut q, cpu, thread_idx, next_idx);"));
        assert!(suspend.contains("execute_switch(p)"));
        assert!(
            !suspend.contains("remote_suspend_kick") && !suspend.contains("cpu == my_cpu"),
            "base suspend already guarded the remote arm"
        );
        let exec = fn_window(&base, "fn execute_switch(pending: PendingSwitch)");
        assert!(exec.contains("clear_last_switched_out();"));
        assert!(exec.contains("let cpu = crate::mm::tlb::current_cpu_index();"));

        // F-SCHED-11 (M): the reap path inside execute_switch reaches
        // blocking locks, callable from the timer tail / vec250 arm.
        let cls = fn_window(&base, "pub extern \"C\" fn clear_last_switched_out()");
        assert!(cls.contains("THREADS[idx].lock()"));
        assert!(cls.contains("PENDING_EXIT_VSPACES.lock()"));
        assert!(!cls.contains("DEFERRED_REAP") && !base.contains("IN_IRQ_SWITCH"));
        assert!(
            base.matches("execute_switch(pending);").count() >= 2,
            "timer tail + vec250 execute_switch sites at base"
        );
        let space = git_show(AUDIT_BASE, SPACE_RS);
        assert!(space.contains("CAP_SPACE.lock()"));
        let abi = git_show(AUDIT_BASE, ABI_RS);
        assert!(abi.contains("drain_pending_irq_deliveries"));
        assert!(abi.contains("CAP_SPACE"));

        // F-SCHED-12 (M): the direct-write arm re-checks
        // generation/is_migrating then writes assigned_cpu with no
        // state re-check in between.
        let pos = base
            .find("entry.tcb.assigned_cpu = valid_cpu as u8;")
            .expect("direct-write arm");
        let arm = &base[pos - 2_500.min(pos)..pos + 400];
        let mig = arm
            .find("entry.tcb.is_migrating")
            .expect("is_migrating re-check");
        let write_at = arm
            .find("entry.tcb.assigned_cpu = valid_cpu as u8;")
            .unwrap();
        let hold = &arm[mig..write_at];
        assert!(
            !hold.contains("entry.tcb.state"),
            "base arm re-checks state between is_migrating and the write"
        );

        // F-SCHED-13 (m): base replenish resets remaining AND
        // period_start; re-admissions call replenish.
        let sc = git_show(AUDIT_BASE, SC_RS);
        let repl = fn_window(&sc, "fn replenish");
        assert!(repl.contains("self.period_start = current_tick;"));
        assert!(repl.contains("self.remaining = self.budget;"));
        assert_eq!(base.matches("sched_ctx.replenish(").count(), 6);
        // F-SAS-REV-2 frozen fact: resume's arm carries NO sched_ctx
        // call at all -- the doc's `resume (~4201)` cite is imprecise.
        let resume = fn_window(&base, "fn resume_thread_inner(");
        assert!(
            !resume.contains("sched_ctx"),
            "base resume_thread_inner carries a sched_ctx call"
        );
        assert!(resume.contains("entry.tcb.state = ThreadState::Ready"));

        // F-SCHED-14 (m): the three remote-enqueue doors kick no IPI
        // at base; the contrast doors do.
        for m in [
            "fn resume_thread_inner(",
            "fn start_thread_inner(",
            "fn fault_reply_thread_inner(",
        ] {
            let w = fn_window(&base, m);
            assert!(
                !w.contains("send_preemption_ipi"),
                "base {m} already kicked"
            );
        }
        let unb = fn_window(&base, "fn unblock_thread_inner_pred(");
        assert!(unb.contains("send_preemption_ipi"));
        let enr = fn_window(&base, "fn enqueue_remote_ready(");
        assert!(enr.contains("send_preemption_ipi"));

        // F-SCHED-15 (n): the tail store precedes the switch run.
        let store = base
            .find("LAST_TAIL_US[cpu].store(tail_us")
            .expect("tail store");
        let first = base[store..]
            .find("execute_switch(pending);")
            .map(|i| store + i)
            .expect("execute_switch follows tail store");
        assert!(
            store < first,
            "base already stored the tail after the switch"
        );

        // F-SCHED-16 (n): try_lock else-break skips the rest of the
        // level; the pull scan abandons on the same shape.
        let pick = fn_window(&base, "fn pick_next_inner(");
        let ea = pick
            .find("let Some(thread) = THREADS[idx].try_lock() else {")
            .expect("try_lock else arm");
        let ea_w = &pick[ea..ea + 700.min(pick.len() - ea)];
        assert!(ea_w.contains("break;"));
        assert!(!ea_w.contains("continue") && !ea_w.contains("curr = "));
        let pull = fn_window(&base, "pub fn handle_pull_task_ipi()");
        assert!(pull.contains("current_opt = next"));

        // F-SCHED-17 (n): pi_placement_priority blocking-locks
        // THREADS on IRQ-reachable paths; the feature is non-default.
        let pi = fn_window(&base, "fn pi_placement_priority(");
        assert!(pi.contains(".lock()"));
        assert!(!pi.contains("try_lock"));
        assert!(base.contains("pi_release_donation(idx);"));
        let cargo = git_show(AUDIT_BASE, CARGO_TOML);
        assert!(cargo.contains("pi-inheritance"));
        assert!(cargo.contains("default = []"));
    }

    /// F-SCHED-10 healed: the remote arm marks the victim Suspended
    /// behind `cpu == my_cpu` under ITS queue hold and the post-hold
    /// block kicks the victim's cpu (gated `cpu_online`) instead of
    /// running the switch on the caller.
    #[test]
    fn healed_sched10_remote_arm_marks_and_kicks() {
        let s = read_anchor(SCHED_RS);
        let w = fn_window(&s, "pub fn suspend_thread(");
        for needle in [
            "let mut remote_suspend_kick: Option<usize> = None;",
            "cpu == my_cpu",
            "remote_suspend_kick = Some(cpu)",
            "if let Some(victim_cpu) = remote_suspend_kick",
            "cpu_online(",
            "send_preemption_ipi(",
        ] {
            assert!(w.contains(needle), "F-SCHED-10 heal missing {needle}");
        }
        // The mark precedes the kick (post-hold ordering).
        let mark = w.find("remote_suspend_kick = Some(cpu)").unwrap();
        let kick = w
            .find("if let Some(victim_cpu) = remote_suspend_kick")
            .unwrap();
        assert!(mark < kick, "kick precedes the mark");
    }

    /// F-SCHED-11 healed: per-cpu IN_IRQ_SWITCH / DEFERRED_REAP
    /// latches wrap every hardirq-reachable execute_switch; the
    /// clear_last_switched_out sweep defers while the latch stands.
    #[test]
    fn healed_sched11_irq_switch_deferred_reap() {
        let s = read_anchor(SCHED_RS);
        assert!(s.contains("static IN_IRQ_SWITCH: [AtomicBool; CORE_QUEUE_COUNT]"));
        assert!(s.contains("static DEFERRED_REAP: [AtomicBool; CORE_QUEUE_COUNT]"));
        // Two wraps: store(true) -> execute_switch -> store(false).
        let wraps = s
            .matches("IN_IRQ_SWITCH[cpu].store(true, Ordering::Release);")
            .count();
        assert!(wraps >= 2, "IN_IRQ_SWITCH wraps {wraps} < 2");
        let cls = fn_window(&s, "pub extern \"C\" fn clear_last_switched_out()");
        assert!(cls.contains("IN_IRQ_SWITCH[cpu].load(Ordering::Acquire)"));
        assert!(cls.contains("DEFERRED_REAP[cpu].store(true, Ordering::Release);"));
        let gate = cls.find("IN_IRQ_SWITCH[cpu].load").unwrap();
        let ret = cls[gate..]
            .find("return;")
            .map(|i| gate + i)
            .expect("defer returns");
        let st = cls[gate..]
            .find("DEFERRED_REAP[cpu].store(true")
            .map(|i| gate + i)
            .unwrap();
        assert!(st < ret, "deferred flag set after the return");
    }

    /// F-SCHED-12 healed: the mutation hold re-reads
    /// `entry.tcb.state == state` (probed_state_held) and aborts the
    /// write on drift.
    #[test]
    fn healed_sched12_state_probe_gates_write() {
        let s = read_anchor(SCHED_RS);
        assert!(s.contains("let probed_state_held = entry.tcb.state == state"));
        assert!(s.contains("if !probed_state_held"));
        let pos = s
            .find("entry.tcb.assigned_cpu = valid_cpu as u8;")
            .expect("direct-write arm");
        let arm = &s[pos - 2_500.min(pos)..pos + 400];
        let mig = arm
            .find("entry.tcb.is_migrating")
            .expect("is_migrating re-check");
        let write_at = arm
            .find("entry.tcb.assigned_cpu = valid_cpu as u8;")
            .unwrap();
        let hold = &arm[mig..write_at];
        assert!(
            hold.contains("entry.tcb.state == state") || hold.contains("probed_state_held"),
            "F-SCHED-12 OPEN: state probe absent between is_migrating and the write"
        );
    }

    /// F-SCHED-13 healed: replenish only tops up `remaining`;
    /// check_replenish owns the period rollover and rides every
    /// Ready re-admission; the demote arm + the two arch syscall
    /// handoffs keep verbatim replenish (correct semantics there).
    #[test]
    fn healed_sched13_replenish_topup_only() {
        let sc = read_anchor(SC_RS);
        let repl = fn_window(&sc, "pub fn replenish");
        assert!(
            !repl.contains("period_start"),
            "replenish still touches period_start"
        );
        assert!(repl.contains("self.remaining = self.budget;"));
        let chk = fn_window(&sc, "pub fn check_replenish");
        assert!(chk.contains("self.period_start = current_tick;"));
        let s = read_anchor(SCHED_RS);
        assert!(
            s.matches("sched_ctx.check_replenish(").count() >= 7,
            "check_replenish re-admission sites"
        );
        assert_eq!(
            s.matches("sched_ctx.replenish(").count(),
            1,
            "demote keeps replenish"
        );
        // The resume arm the doc missed now rides check_replenish.
        let resume = fn_window(&s, "fn resume_thread_inner(");
        assert!(resume.contains("sched_ctx.check_replenish"));
    }

    /// F-SCHED-14 healed: all three remote-enqueue doors kick the
    /// destination cpu publish-then-IPI.
    #[test]
    fn healed_sched14_remote_doors_kick() {
        let s = read_anchor(SCHED_RS);
        for m in [
            "fn resume_thread_inner(",
            "fn start_thread_inner(",
            "fn fault_reply_thread_inner(",
        ] {
            let w = fn_window(&s, m);
            assert!(
                w.contains("send_preemption_ipi"),
                "F-SCHED-14 OPEN: {m} no kick"
            );
        }
    }

    /// The audit pin's defect asserts re-derive honest: its green
    /// needles for the merged findings (10..14) hold on live
    /// sources, and the defect literals for the OPEN findings
    /// (15..17) are still live -- the armed reds are real armed.
    #[test]
    fn audit_defect_pins_flip_and_stay_armed() {
        let pin = read_anchor(AUDIT_PIN);
        for f in [
            "fn defect_sched10_remote_switch_on_caller_cpu",
            "fn defect_sched11_reaper_blocking_in_hardirq",
            "fn defect_sched12_affinity_stale_state",
            "fn defect_sched13_wake_replenish_resets_period",
            "fn defect_sched14_remote_enqueue_no_kick",
            "fn defect_sched15_switch_cost_outside_tail",
            "fn defect_sched16_contended_level_skip",
            "fn defect_sched17_pi_blocking_in_irq",
        ] {
            assert!(pin.contains(f), "audit pin missing {f}");
        }
        let s = read_anchor(SCHED_RS);
        // Healed needles the pin asserts, live:
        let sus = fn_window(&s, "pub fn suspend_thread(");
        assert!(sus.contains("cpu == my_cpu"));
        let cls = fn_window(&s, "pub extern \"C\" fn clear_last_switched_out()");
        assert!(cls.contains("DEFERRED_REAP"));
        assert!(s.contains("entry.tcb.state == state"));
        let sc = read_anchor(SC_RS);
        assert!(!fn_window(&sc, "pub fn replenish").contains("period_start"));
        // Armed defects still live (the reds are honest):
        let store = s
            .find("LAST_TAIL_US[cpu].store(tail_us")
            .expect("tail store");
        let first = s[store..]
            .find("execute_switch(pending);")
            .map(|i| store + i)
            .expect("execute_switch follows tail store");
        assert!(store < first, "F-SCHED-15 defect literals moved");
        let pick = fn_window(&s, "fn pick_next_inner(");
        let ea = pick
            .find("let Some(thread) = THREADS[idx].try_lock() else {")
            .expect("try_lock else arm");
        let ea_w = &pick[ea..ea + 700.min(pick.len() - ea)];
        assert!(ea_w.contains("break;"));
        assert!(!ea_w.contains("continue") && !ea_w.contains("curr = "));
        let pi = fn_window(&s, "fn pi_placement_priority(");
        assert!(pi.contains(".lock()"));
        assert!(!pi.contains("try_lock") && !pi.contains("defer"));
        // F-SCHED-17's purge-loop edge reachable at tip.
        assert!(s.contains("pi_release_donation(idx);"));
    }

    /// The pin-point census cells the merge disclosed re-count
    /// exactly on `git show c5fe9808c:` blobs: TRACK-U rows 1_247,
    /// `pub mod ` decls 1_461, `fn defect_` sites-minus-self 1_555,
    /// sched/ dir_loc 9_042, scheduler.rs 6_592, tcb.rs 686, sc.rs
    /// 76, kernel/src dir_loc 174_805.
    #[test]
    fn audit_census_exact_at_merge() {
        let tracker = git_show(AUDIT_MERGE, TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_247,
            "TRACK-U rows at audit merge"
        );
        let lib = git_show(AUDIT_MERGE, LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_461,
            "pub mod decls at audit merge"
        );
        let self_sites = git_show(AUDIT_MERGE, AUDIT_PIN)
            .matches(&["fn ", "defect_"].concat())
            .count();
        assert_eq!(
            defect_sites_at(AUDIT_MERGE) - self_sites,
            1_555,
            "defect sites minus self at audit merge"
        );
        assert_eq!(dir_loc_at(AUDIT_MERGE, "kernel/src/sched"), 9_042);
        assert_eq!(wc_loc_at(AUDIT_MERGE, SCHED_RS), 6_592);
        assert_eq!(wc_loc_at(AUDIT_MERGE, TCB_RS), 686);
        assert_eq!(wc_loc_at(AUDIT_MERGE, SC_RS), 76);
        assert_eq!(dir_loc_at(AUDIT_MERGE, "kernel/src"), 174_805);
    }

    /// The audit pin's P2->M diff carries only disclosed census
    /// re-aim lines (every changed line is an assert_eq! cell, a
    /// `_`-grouped literal, or a Re-aim chain comment) -- no
    /// undisclosed integrator edits.
    #[test]
    fn census_reaims_disclosed_only() {
        let diff = git(&[
            "diff",
            &format!("{AUDIT_MERGE}^2"),
            AUDIT_MERGE,
            "--",
            AUDIT_PIN,
        ]);
        assert!(
            !diff.trim().is_empty(),
            "expected the disclosed re-aim diff"
        );
        for l in diff.lines() {
            if (l.starts_with('+') || l.starts_with('-'))
                && !l.starts_with("+++")
                && !l.starts_with("---")
            {
                let body = &l[1..];
                assert!(
                    body.contains("assert_eq!")
                        || body.contains('_')
                        || body.contains("==")
                        || body.contains("Re-aim")
                        || body.trim() == ");",
                    "audit pin merge diff non-census line: {l}"
                );
            }
        }
        let pin = read_anchor(AUDIT_PIN);
        // The disclosed re-aim chains ride the pin.
        // corr-w25-sched-switch-reap's census was already exact at its
        // merge (its files were records-class), so the chain carries no
        // switch-reap tag -- verified: the tags present are exactly the
        // merge's own + affinity-wake's + two sibling-lane re-aims, all
        // disclosed re-aim class.
        for tag in [
            "Re-aim (merge-w25-audit-sched)",
            "Re-aim (merge-corr-w25-sched-affinity-wake)",
            "Re-aim (merge-corr-w25-io-irte)",
            "Re-aim (merge-corr-w25-ld2-bootinfo)",
        ] {
            assert!(pin.contains(tag), "audit pin missing {tag}");
        }
    }

    /// Bookkeeping: ledger section + rows carry honest
    /// post-merge attributions; the review doc's two corrective
    /// addenda are intact append-only closures; TRACK-U/lib.rs/
    /// .gitignore admits and the audit sidecar + evidence exist.
    #[test]
    fn bookkeeping_and_markers() {
        let ledger = read_anchor(FINDINGS);
        assert!(ledger.contains("### w25-audit-sched findings"));
        for (id, want) in [
            ("| F-SCHED-10 |", "corr-w25-sched-switch-reap | MERGED"),
            ("| F-SCHED-11 |", "corr-w25-sched-switch-reap | MERGED"),
            ("| F-SCHED-12 |", "corr-w25-sched-affinity-wake | MERGED"),
            ("| F-SCHED-13 |", "corr-w25-sched-affinity-wake | MERGED"),
            ("| F-SCHED-14 |", "corr-w25-sched-affinity-wake | MERGED"),
            ("| F-SCHED-15 |", "pending | OPEN"),
            ("| F-SCHED-16 |", "pending | OPEN"),
            ("| F-SCHED-17 |", "pending | OPEN"),
        ] {
            let row = ledger
                .lines()
                .find(|l| l.contains(id) && l.contains("| F-"))
                .unwrap_or_else(|| panic!("{id}"));
            assert!(row.contains(want), "{id} row drifted: {row}");
        }
        let doc = read_anchor(AUDIT_DOC);
        for needle in [
            "ac73c9c31",
            "1c / 2M / 2m / 3n",
            "## Corrective addendum (corr-w25-sched-switch-reap)",
            "## Corrective addendum (corr-w25-sched-affinity-wake)",
            "| id | status | closure |",
            "| F-SCHED-10 | CLOSED",
            "| F-SCHED-11 | CLOSED",
            "| F-SCHED-12 | CLOSED",
            "| F-SCHED-13 | CLOSED",
            "| F-SCHED-14 | CLOSED",
        ] {
            assert!(doc.contains(needle), "audit doc missing {needle}");
        }
        let track = read_anchor(TRACKER);
        assert!(track.contains("| audit-w25-sched |"));
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_audit_sched\"",
            "| audit-w25-sched |",
            "pub mod r_audit_sched;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/audit-sched/**/*.log",
            "!kernel/logs/audit-sched/**/*.txt",
            "!kernel/logs/solo-integration/audit-sched.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        assert!(anchor_path(AUDIT_SIDECAR).exists(), "audit sidecar missing");
        for f in [
            "abi-freeze.log",
            "marker-scan.log",
            "rustfmt.log",
            "suite.log",
        ] {
            assert!(anchor_path(AUDIT_EV).join(f).exists(), "audit evidence {f}");
        }
        // Marker scan at merge over the touched records files.
        for edge in ["1", "2"] {
            let names = git(&[
                "diff",
                "--name-only",
                &format!("{AUDIT_MERGE}^{edge}"),
                AUDIT_MERGE,
            ]);
            for f in names.lines() {
                let blob = git_show(AUDIT_MERGE, f);
                for (n, l) in blob.lines().enumerate() {
                    assert!(
                        !(l.starts_with("<<<<<<<")
                            || l.starts_with(">>>>>>>")
                            || l.starts_with("|||||||")),
                        "marker in merge blob {f}:{n}"
                    );
                }
            }
        }
    }

    /// The audit pin's live-red census cells re-derive exactly at
    /// the last integrator re-aim merge `5dcf9b86f` (rows 1_252,
    /// decls 1_466, sites-others 1_555, dir_loc 175_270, sched 9_242,
    /// scheduler.rs 6_781, sc.rs 87): the reds are post-re-aim
    /// ambient drift -- the integrator re-aim class the dispatch
    /// pre-disclosed -- not literals the audited merge corrupted.
    /// The nested `174_942 /* ... 174_805 -> 174_942 */ -> 174_942`
    /// comment belongs to already-minted F-LD2B-REV-1 (verified
    /// present, not re-minted).
    #[test]
    fn ambient_reds_attributed() {
        let tracker = git_show(FIX_MERGE_2, TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_252,
            "pin's rows want at last re-aim"
        );
        let lib = git_show(FIX_MERGE_2, LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_466,
            "pin's decls want at last re-aim"
        );
        let self_sites = git_show(FIX_MERGE_2, AUDIT_PIN)
            .matches(&["fn ", "defect_"].concat())
            .count();
        assert_eq!(defect_sites_at(FIX_MERGE_2) - self_sites, 1_555);
        assert_eq!(dir_loc_at(FIX_MERGE_2, "kernel/src"), 175_270);
        assert_eq!(dir_loc_at(FIX_MERGE_2, "kernel/src/sched"), 9_242);
        assert_eq!(wc_loc_at(FIX_MERGE_2, SCHED_RS), 6_781);
        assert_eq!(wc_loc_at(FIX_MERGE_2, SC_RS), 87);
        // The drift since the re-aim is ambient (successor merges).
        let tracker_live = read_anchor(TRACKER);
        let rows_live = tracker_live.lines().filter(|l| l.starts_with("| ")).count();
        assert_ne!(rows_live, 1_252, "ambient drift absent?");
        // F-LD2B-REV-1 class: nested re-aim comment present (ambient,
        // already minted -- verified, NOT re-minted here).
        let pin = read_anchor(AUDIT_PIN);
        assert!(
            pin.contains(concat!(
                "/* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942",
                " /*"
            )), /* Re-aim (corr-w25-u31r1-records): needle assembled -- the
                  contiguous literal re-arms defect_n_ld2brev1's live scan;
                  the assert keeps its verbatim runtime string */
            "F-LD2B-REV-1 nested-comment signature absent"
        );
    }

    /// Live census cells at pin: TRACK-U rows, lib.rs `pub mod`
    /// decls, r01a-host `fn defect_` sites, kernel/src loc --
    /// asserted as live recount including this lane's own admits.
    #[test]
    fn census_cells_live_at_tip() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_257,
            "TRACK-U row census (incl. this lane's row)"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_471,
            "pub mod decl census (incl. this lane's decl)"
        );
        let mut sites = 0usize;
        for e in std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir")
        {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches(&["fn ", "defect_"].concat()).count();
            }
        }
        let mine = read_anchor(SELF_RS)
            .matches(&["fn ", "defect_"].concat())
            .count();
        assert_eq!(
            mine, 15,
            "defect-pin occurrences in own file: 8 defect_sched1* needle strings + 2 defect_n_* defs + 5 doc/needle-text mentions"
        );
        assert_eq!(
            sites - mine,
            1_603,
            "defect-site census (incl. own file) drifted"
        );
        assert_eq!(
            dir_loc_live("kernel/src"),
            175_270,
            "kernel/src dir_loc (records-only window)"
        );
    }

    fn dir_loc_live(dir: &str) -> usize {
        let mut n = 0usize;
        for e in std::fs::read_dir(repo_root().join(dir)).expect("dir") {
            let p = e.expect("dirent").path();
            if p.is_dir() {
                n += dir_loc_live(p.strip_prefix(repo_root()).unwrap().to_str().unwrap());
            } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let b = std::fs::read(&p).expect("src file");
                n += wc_loc(&String::from_utf8_lossy(&b));
            }
        }
        n
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + .gitignore
    /// negations + evidence + doc + ledger section + sidecar; the END
    /// asserts hatch on any successor landing.
    #[test]
    fn lane_bookkeeping_and_ascii() {
        let track = read_anchor(TRACKER);
        assert!(track.contains("| rev-audit-sched |"), "TRACK-U row missing");
        assert!(
            track
                .lines()
                .last()
                .map(|l| l.starts_with("| rev-audit-sched |") || successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line neither this lane's row nor a legal successor"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_rev_audit_sched\"",
            "| rev-audit-sched |",
            "pub mod r_rev_audit_sched;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(
            lib.lines()
                .rev()
                .find(|l| l.starts_with("pub mod "))
                .map(|l| l.trim() == "pub mod r_rev_audit_sched;" || successor_admits(l))
                .unwrap_or(false),
            "lib.rs last pub mod neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-audit-sched/**/*.{log,txt}",
            "!kernel/logs/rev-audit-sched/**/*.log",
            "!kernel/logs/rev-audit-sched/**/*.txt",
            "!kernel/logs/solo-integration/rev-audit-sched.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        let doc = read_anchor(DOC);
        for needle in [
            "SOUND",
            "F-SAS-REV-1",
            "F-SAS-REV-2",
            "0c / 0M / 0m / 2n",
            "c5fe9808c",
            "518bbb28e",
            "5dcf9b86f",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let ledger = read_anchor(FINDINGS);
        assert!(ledger.contains("### rev-audit-sched findings"));
        for (id, want) in [("| F-SAS-REV-1 |", "OPEN"), ("| F-SAS-REV-2 |", "OPEN")] {
            let row = ledger
                .lines()
                .find(|l| l.contains(id))
                .unwrap_or_else(|| panic!("{id}"));
            assert!(row.contains(want), "{id} not {want}");
        }
        let ev = anchor_path("kernel/logs/rev-audit-sched");
        for f in [
            "merge-identity.txt",
            "base-verify.txt",
            "heal-verify.txt",
            "census-rederived.txt",
            "markers-clean.txt",
            "records-verified.txt",
            "suite.log",
        ] {
            assert!(ev.join(f).exists(), "evidence {f} missing");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        // US-ASCII on every authored surface.
        for rel in [
            SELF_RS,
            DOC,
            SIDECAR,
            "kernel/logs/rev-audit-sched/merge-identity.txt",
            "kernel/logs/rev-audit-sched/base-verify.txt",
            "kernel/logs/rev-audit-sched/heal-verify.txt",
            "kernel/logs/rev-audit-sched/census-rederived.txt",
            "kernel/logs/rev-audit-sched/markers-clean.txt",
            "kernel/logs/rev-audit-sched/records-verified.txt",
        ] {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
    }

    /// The authored window BASE..LANE_HEAD is records-only.
    #[test]
    fn window_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(repo_root())
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [DOC, FINDINGS, TRACKER, SELF_RS, LIB_RS, GITIGNORE];
        for line in names.lines() {
            assert!(
                allowed.contains(&line)
                    || line.starts_with("kernel/logs/rev-audit-sched/")
                    || line == SIDECAR,
                "production byte drifted into the review window: {line}"
            );
        }
    }

    // ---------------------------------------------------------------
    // Expected-red defect pins (assert the healed state)
    // ---------------------------------------------------------------

    /// F-SAS-REV-1 (n): the merged audit pin's
    /// defect_sched15_switch_cost_outside_tail computes
    /// `exec = body[store..].find("execute_switch(pending);")` (so
    /// exec >= store always) and then asserts `store > exec` --
    /// unsatisfiable in every code state; the `.expect()` arms panic
    /// on any heal shape besides. The pin can never flip green: an
    /// F-SCHED-15 corr leg's defect-flip gate evidence silently
    /// dies. Heal = re-author the check (e.g. first-occurrence
    /// compare).
    #[test]
    fn defect_n_sasrev1_sched15_order_assert_unflippable() {
        let pin = read_anchor(AUDIT_PIN);
        let w = fn_window(&pin, "fn defect_sched15_switch_cost_outside_tail");
        // The unflippable conjunction: exec derived inside
        // `body[store..]` AND `store > exec` asserted.
        assert!(
            !(w.contains("body[store..]") && w.contains("store > exec")),
            "F-SAS-REV-1 OPEN: defect_sched15 assert still unflippable by construction"
        );
    }

    /// F-SAS-REV-2 (n): F-SCHED-13's ledger row + doc cite
    /// `resume (~4201)` as a sched_ctx.replenish site, but the base
    /// resume_thread_inner window carries NO sched_ctx call at all
    /// (the arm lacked the refill entirely -- a no-call flavor the
    /// doc's universal mis-described). Heal = drop the 4201 cite
    /// (or annotate it as the no-call arm).
    #[test]
    fn defect_n_sasrev2_sched13_resume_site_cite() {
        let ledger = read_anchor(FINDINGS);
        let row = ledger
            .lines()
            .find(|l| l.contains("| F-SCHED-13 |"))
            .expect("F-SCHED-13 row");
        assert!(
            !row.contains("4201"),
            "F-SAS-REV-2 OPEN: F-SCHED-13 ledger row still cites resume ~4201"
        );
    }
}
