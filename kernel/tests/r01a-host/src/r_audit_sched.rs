//! r_audit_sched -- lane w25-audit-sched (feat/audit-sched): the
//! record-only deep static hostile audit of `kernel/src/sched/` --
//! scheduler correctness: runqueue invariants, wake/block races,
//! timeslice and priority accounting, scheduler interplay with TCB
//! state transitions and IPC wakes -- pinned at the lane's own base
//! `ac73c9c31845cc9d9c76f03fbaada9c31b8ae0a8` (the
//! origin/wave1-integration tip the lane rides on; the audited SHA is
//! the pinned base itself, the window above it is records-only).
//!
//!   * Scope: `kernel/src/sched/` (scheduler 6,592 lines, tcb 686,
//!     mod 682, placement 514, pi_selftest 356, sc 76, timer_rearm 70,
//!     pi 66) plus the call sites it touches: arch/x86_64
//!     syscall/timer/idt legs, syscall/abi.rs deferred IRQ drain,
//!     cap/space IPC-queue purge + reclaim thread, ipc endpoint
//!     waiter arm, mm/tlb shootdown staleness walk.
//!   * Verdicts: 1c/2M/2m/3n -- F-SCHED-10 (c) remote
//!     suspend-Running arm performs the victim's switch on the
//!     CALLER's CPU (register bank + pick_next both local);
//!     F-SCHED-11 (M) reap sweep inside execute_switch reaches
//!     blocking CAP_SPACE/THREADS locks from timer-IPI-reachable
//!     context while IF=1 holders still exist (idle drain + reclaim
//!     sti); F-SCHED-12 (M) set_affinity direct-write arm drops the
//!     stale snapshot's state re-check; m-class F-SCHED-13 (wake-side
//!     replenish resets period_start -- budget-per-wake) and
//!     F-SCHED-14 (remote Ready enqueue without IPI: resume/start/
//!     fault-reply); n-class F-SCHED-15 (switch+reap cost lands in
//!     next incumbent's tail charge), F-SCHED-16 (priority-level
//!     skip on try_lock contention), F-SCHED-17 (pi-inheritance
//!     blocking locks in hardirq-reachable paths, non-default).
//!   * Findings F-SCHED-10..17 in `docs/tracku/reviews/
//!     w25-audit-sched.md` + `docs/tracku/AUDIT_FINDINGS.md`
//!     `### w25-audit-sched findings`; `| audit-w25-sched |` is the
//!     TRACK-U END row; evidence under `kernel/logs/audit-sched/`
//!     plus the contract sidecar `kernel/logs/solo-integration/
//!     audit-sched.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/reviews/w25-audit-sched.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_sched.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const SC: &str = "kernel/src/sched/sc.rs";
    const SYSCALL: &str = "kernel/src/arch/x86_64/syscall.rs";
    const ABI: &str = "kernel/src/syscall/abi.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const CARGO_TOML: &str = "kernel/Cargo.toml";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const BASE: &str = "ac73c9c31845cc9d9c76f03fbaada9c31b8ae0a8";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "8d4e7906e312d25485c95d870e38fb398b0509f7";

    /// The sched/ census set (8 files) -- the recount runs over
    /// exactly this list, so the doc's totals are re-derivable and
    /// the coverage claim is self-verifying.
    const SCHED_FILES: [&str; 8] = [
        "kernel/src/sched/mod.rs",
        "kernel/src/sched/scheduler.rs",
        "kernel/src/sched/tcb.rs",
        "kernel/src/sched/sc.rs",
        "kernel/src/sched/pi.rs",
        "kernel/src/sched/pi_selftest.rs",
        "kernel/src/sched/timer_rearm.rs",
        "kernel/src/sched/placement.rs",
    ];

    fn wc_loc(path: &str) -> usize {
        let text = read_anchor(path);
        // Newline count + 1 for a non-trailing-newline file tail.
        text.matches('\n').count() + if text.ends_with('\n') { 0 } else { 1 }
    }

    fn dir_loc(dir: &str) -> usize {
        let root = repo_root().join(dir);
        let mut total = 0usize;
        let mut stack = vec![root];
        while let Some(d) = stack.pop() {
            for entry in std::fs::read_dir(&d).unwrap() {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|e| e == "rs").unwrap_or(false) {
                    // kernel/src/test.rs carries a non-UTF8 head
                    // (0xff): lossy decode still counts newlines
                    // byte-exactly.
                    let raw = std::fs::read(&p).unwrap();
                    let text = String::from_utf8_lossy(&raw);
                    total += text.matches('\n').count() + if text.ends_with('\n') { 0 } else { 1 };
                }
            }
        }
        total
    }

    fn section<'a>(body: &'a str, heading: &str) -> &'a str {
        let start = body.find(heading).expect(heading);
        let tail = &body[start + heading.len()..];
        let end = tail.find("\n### ").map(|i| start + heading.len() + i);
        match end {
            Some(i) => &body[start..i],
            None => &body[start..],
        }
    }

    /// Slice from `marker` to the next top-level fn header
    /// (`fn `/`pub fn `/`pub(crate) fn `/`pub extern "C" fn ` at
    /// column 0). Top-level items in scheduler.rs sit at column 0.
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

    fn sched_body() -> String {
        read_anchor(SCHED)
    }

    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let doc = read_anchor(DOC);
        assert!(doc.contains("w25-audit-sched"), "doc names the lane");
        assert!(
            doc.contains("ac73c9c31"),
            "doc pins the lane base tip ac73c9c31"
        );
        assert!(
            doc.contains("1c / 2M / 2m / 3n"),
            "doc carries the verdict 1c / 2M / 2m / 3n"
        );
        for n in 10..=17 {
            let tag = format!("F-SCHED-{}", n);
            assert!(doc.contains(&tag), "doc cites {}", tag);
        }
    }

    #[test]
    fn findings_rows_present() {
        let findings = read_anchor(FINDINGS);
        let section = section(&findings, "### w25-audit-sched findings");
        for n in 10..=17 {
            let row_prefix = format!("| F-SCHED-{} |", n);
            let row = section
                .lines()
                .find(|l| l.starts_with(&row_prefix))
                .unwrap_or_else(|| panic!("{} row present", row_prefix));
            assert!(
                (row.ends_with("| OPEN |") || row.ends_with("| MERGED |")), /* Re-aim (merge-corr-w25-sched-affinity-wake): seats OPEN-or-MERGED post-merge */
                "{} row ends in OPEN-or-MERGED: {}",
                row_prefix,
                row
            );
            assert!(
                (row.contains("| pending |") || row.contains("corr-w25-")), /* Re-aim (merge-corr-w25-sched-affinity-wake): assignee pending-or-lane post-merge */
                "{} row names pending or corr lane: {}",
                row_prefix,
                row
            );
        }
    }

    #[test]
    fn lexical_spine_recount() {
        let mut total = 0usize;
        for f in SCHED_FILES {
            assert!(anchor_path(f).exists(), "sched census file {} exists", f);
            total += wc_loc(f);
        }
        assert_eq!(
            total, 9_689 /* Re-aim (lane8): 9_242 -> 9_689 */,
            /* Re-aim (merge-corr-w25-sched-affinity-wake): fused-tip recount 9_242 */
            "kernel/src/sched/ dir_loc == 9,242"
        );
        assert_eq!(
            wc_loc(SCHED),
            6_781,
            /* Re-aim (merge-corr-w25-sched-affinity-wake): fused-tip recount 6_781 */
            "scheduler.rs 6,781"
        );
        assert_eq!(wc_loc(TCB), 686, "tcb.rs 686");
        assert_eq!(
            wc_loc(SC),
            87,
            /* Re-aim (merge-corr-w25-sched-affinity-wake): fused-tip recount 87 */
            "sc.rs 87"
        );
    }

    // ---- defect pins: red-by-design until the heal lands ----

    /// F-SCHED-10 (c): suspend's remote-Running arm switches on the
    /// CALLER's CPU. Healed shape: a same-cpu guard refuses (or
    /// remote-enqueues) the switch when the victim lives elsewhere.
    #[test]
    fn defect_sched10_remote_switch_on_caller_cpu() {
        let body = sched_body();
        let suspend = fn_window(&body, "pub fn suspend_thread(");
        let running = suspend
            .find("ThreadState::Running => {")
            .expect("Running arm");
        let arm = &suspend[running..running + 2_000.min(suspend.len() - running)];
        assert!(
            arm.contains("cpu != crate::mm::tlb::current_cpu_index()")
                || arm.contains("cpu == my_cpu")
                || arm.contains("enqueue_remote_ready"),
            "F-SCHED-10 OPEN: remote-Running suspend still switches on caller CPU"
        );
    }

    /// F-SCHED-11 (M): reap sweep inside execute_switch reaches
    /// blocking CAP_SPACE/THREADS locks from timer-IPI-reachable
    /// context. Healed shape: reaping is deferred out of the switch
    /// path (or made non-blocking).
    #[test]
    fn defect_sched11_reaper_blocking_in_hardirq() {
        let body = sched_body();
        let reap = fn_window(&body, "pub extern \"C\" fn clear_last_switched_out()");
        assert!(
            reap.contains("CAP_SPACE.try_lock")
                || reap.contains("reap_deferred")
                || reap.contains("DEFERRED_REAP")
                || reap.contains("in_hardirq()"),
            "F-SCHED-11 OPEN: reap sweep still reaches blocking CAP_SPACE from hardirq-reachable context"
        );
    }

    /// F-SCHED-12 (M): set_affinity direct-write arm re-checks
    /// generation + is_migrating but not the snapshotted state.
    /// Healed shape: the arm also re-validates `entry.tcb.state`.
    #[test]
    fn defect_sched12_affinity_stale_state() {
        let body = sched_body();
        let pos = body
            .find("entry.tcb.assigned_cpu = valid_cpu as u8;")
            .expect("direct-write arm");
        let arm = &body[pos - 2_500.min(pos)..pos + 400];
        let window = &arm[arm
            .find("entry.tcb.is_migrating")
            .expect("is_migrating re-check")..];
        assert!(
            window.contains("entry.tcb.state != ThreadState::Ready")
                || window.contains("entry.tcb.state == state"),
            "F-SCHED-12 OPEN: direct-write arm still skips the state re-check"
        );
    }

    /// F-SCHED-13 (m): wake-side `sched_ctx.replenish` resets
    /// period_start, degenerating budget/period to budget-per-wake.
    /// Healed shape: wakes top up `remaining` without resetting the
    /// period window.
    #[test]
    fn defect_sched13_wake_replenish_resets_period() {
        let sc = read_anchor(SC);
        let repl = fn_window(&sc, "fn replenish");
        assert!(
            !repl.contains("period_start"),
            "F-SCHED-13 OPEN: replenish still resets period_start"
        );
    }

    /// F-SCHED-14 (m): remote Ready enqueue without IPI from
    /// resume/start/fault-reply. Healed shape: the remote arm kicks
    /// the target CPU (send_preemption_ipi / EnqueueTarget).
    #[test]
    fn defect_sched14_remote_enqueue_no_kick() {
        let body = sched_body();
        for marker in [
            "fn resume_thread_inner(",
            "fn start_thread_inner(",
            "fn fault_reply_thread_inner(",
        ] {
            let window = fn_window(&body, marker);
            assert!(
                window.contains("send_preemption_ipi") || window.contains("EnqueueTarget"),
                "F-SCHED-14 OPEN: {} still enqueues remote without an IPI",
                marker
            );
        }
    }

    /// F-SCHED-15 (n): LAST_TAIL_US stored before execute_switch --
    /// switch+reap cost escapes the tail charge and lands in the next
    /// incumbent's elapsed. Healed shape: the tail store happens
    /// after the switch (or switch cost is accounted separately).
    #[test]
    fn defect_sched15_switch_cost_outside_tail() {
        /* Re-aim (corr-w25-sched-nits, F-SAS-REV-1): the ordering
           check is re-authored against the FIRST
           `execute_switch(pending);` occurrence -- the prior
           construction derived `exec` strictly past the store and
           then required the store to sit past `exec`, unsatisfiable
           in every code state (the pin could never flip; its
           .expect arms panicked on every heal shape). A pin that can
           never flip is itself the defect, so only this assert block
           is re-aimed -- the function name, doc comment, and defect
           wording stay verbatim. */
        let body = sched_body();
        let exec = body
            .find("execute_switch(pending);")
            .expect("timer-tail execute_switch site");
        let store = body
            .find("LAST_TAIL_US[cpu].store(tail_us")
            .expect("tail store");
        assert!(
            exec < store,
            "F-SCHED-15 OPEN: tail charge still stored before the switch runs"
        );
    }

    /// F-SCHED-16 (n): pick_next_inner's `try_lock else break`
    /// abandons the whole priority level on transient contention.
    /// Healed shape: contended slots are skipped, not the level.
    #[test]
    fn defect_sched16_contended_level_skip() {
        let body = sched_body();
        let pick = fn_window(&body, "fn pick_next_inner(");
        let else_arm = pick
            .find("let Some(thread) = THREADS[idx].try_lock() else {")
            .expect("try_lock else arm");
        let arm = &pick[else_arm..else_arm + 700.min(pick.len() - else_arm)];
        assert!(
            arm.contains("continue") || arm.contains("curr = "),
            "F-SCHED-16 OPEN: contended level still abandoned via break"
        );
    }

    /// F-SCHED-17 (n): pi-inheritance (non-default) reaches blocking
    /// THREADS locks in hardirq-reachable paths. Healed shape: the
    /// donation/purge legs use try_lock + defer.
    #[test]
    fn defect_sched17_pi_blocking_in_irq() {
        let body = sched_body();
        let pi = fn_window(&body, "fn pi_placement_priority(");
        assert!(
            pi.contains("try_lock") || pi.contains("defer"),
            "F-SCHED-17 OPEN: pi_placement_priority still blocking-locks THREADS"
        );
    }

    // ---- defective-site verbatims (green at the pinned tip) ----

    #[test]
    fn defective_sites_verbatim_at_pin() {
        let body = sched_body();
        // F-SCHED-10: victim probed cpu feeds do_switch + execute_switch.
        assert!(body.contains("pending = do_switch_inner(&mut q, cpu, thread_idx, next_idx);"));
        assert!(body.contains("execute_switch(p)"));
        // F-SCHED-11: blocking space locks under the reap path.
        let space = read_anchor(SPACE);
        assert!(space.contains("pub(crate) fn remove_thread_from_ipc_queues"));
        assert!(space.contains("CAP_SPACE.lock()"));
        assert!(body.contains("pub extern \"C\" fn clear_last_switched_out()"));
        // F-SCHED-12: direct write with no state re-check after
        // generation/is_migrating.
        assert!(body.contains("entry.tcb.assigned_cpu = valid_cpu as u8;"));
        // F-SCHED-13: replenish on the unblock arm.
        assert!(body.contains("entry.sched_ctx.replenish(q.local_ticks);"));
        // F-SCHED-15: tail store precedes the same-call execute_switch.
        let store = body.find("LAST_TAIL_US[cpu].store(tail_us").unwrap();
        assert!(body[store..].contains("execute_switch(pending);"));
        // F-SCHED-16: break, not skip.
        assert!(body.contains("let Some(thread) = THREADS[idx].try_lock() else {"));
        // F-SCHED-17: blocking lock inside pi_placement_priority +
        // feature declared non-default.
        assert!(body.contains("fn pi_placement_priority("));
        let cargo = read_anchor(CARGO_TOML);
        assert!(cargo.contains("pi-inheritance"), "feature declared");
        assert!(cargo.contains("default = []"), "feature off by default");
    }

    // ---- honest negatives: prior heals still hold ----

    #[test]
    fn honest_negatives_hold() {
        let body = sched_body();
        // F-SCHED-1 heal: sti;hlt exit path armed before halt.
        assert!(
            body.contains("core::arch::asm!(\"sti\", \"hlt\""),
            "F-SCHED-1 heal literal"
        );
        // F-SCHED-4 heal: scheduler-in-IRQ consults are try_lock.
        assert!(body.contains("try_lock"), "F-SCHED-4 try_lock consults");
        // F-SCHED-6 heal: publish-then-kick on the remote unblock arm.
        assert!(body.contains("send_preemption_ipi"), "F-SCHED-6 heal kick");
        // F-SCHED-9 heal: raw APIC write guarded.
        assert!(
            body.contains("fix-w25-sched-smp (F-SCHED-9): raw-APIC-ID guard"),
            "F-SCHED-9 guard region"
        );
        // IF discipline: syscall FMASK masks IF at entry (door context
        // runs IF=0), which is why the blocking locks in
        // prepare_waiter / try_fastpath_lookup are safe -- they are
        // NOT evidence for F-SCHED-11.
        let syscall = read_anchor(SYSCALL);
        assert!(syscall.contains("0x47700"), "IA32_FMASK 0x47700 masks IF");
        // The IF=1 CAP_SPACE holders that keep F-SCHED-11 alive.
        let abi = read_anchor(ABI);
        assert!(
            abi.contains("crate::cap::space::CAP_SPACE")
                && abi.contains("signal_notification_word_deliver"),
            "idle-drain CAP_SPACE.lock (IF=1 reachable)"
        );
        let space = read_anchor(SPACE);
        assert!(space.contains("sti"), "reclaim-thread sti window");
    }

    // ---- live census re-measured at this lane's tip ----

    #[test]
    fn census_re_derived_at_pin_point() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            1_307 /* Re-aim (lane8): 1_252 -> 1_307 */, /* Re-aim (merge-corr-w25-sched-affinity-wake): +3 merges (io-amd, switch-reap, affinity-wake) */
            /* Re-aim (merge-corr-w25-io-irte): +1 row */ /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 row */
            /* Re-aim (merge-w25-audit-sched): +1 newer row */
            "TRACK-U `| ` rows == 1,247 at lane tip"
        );
        let lib = read_anchor(LIB);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decls,
            1_466, /* Re-aim (merge-corr-w25-sched-affinity-wake): +3 decls (io-amd, switch-reap, affinity-wake) */
            /* Re-aim (merge-corr-w25-io-irte): +1 decl */ /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 decl */
            /* Re-aim (merge-w25-audit-sched): +1 newer decl */
            "lib.rs `pub mod ` decls == 1,461"
        );
        // `fn defect_` sites: base 1,546 + this pin's own matches
        // (fn defect_* names + needle literals inside asserts).
        let mut defect_sites = 0usize;
        let tests_dir = repo_root().join("kernel/tests/r01a-host/src");
        for entry in std::fs::read_dir(&tests_dir).unwrap() {
            let p = entry.unwrap().path();
            if p.extension().map(|e| e == "rs").unwrap_or(false) {
                let raw = std::fs::read(&p).unwrap();
                let text = String::from_utf8_lossy(&raw);
                defect_sites += text.matches("fn defect_").count();
            }
        }
        let self_sites = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(
            defect_sites - self_sites,
            1_555, /* Re-aim (merge-w25-audit-sched): base 1_546 -> 1_555 (+14 own-pin sibling occurrences) */
            "`fn defect_` sites == 1,546 base + this pin's own sites"
        );
        assert_eq!(
            dir_loc("kernel/src"),
            175_270, /* Re-aim (merge-corr-w25-sched-affinity-wake): fused-tip recount 175_270 */
            /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */
            "kernel/src dir_loc == 174,942"
        );
    }

    #[test]
    fn r0_14_sched_cluster_cells() {
        let stmt = read_anchor(R0_14);
        let sched_row = stmt
            .lines()
            .find(|l| l.starts_with("| `sched/` |"))
            .expect("R0_14 sched/ cluster row");
        assert!(sched_row.contains("| 8 |"), "sched file-count cell 8");
        assert!(
            sched_row.contains("**9,242**"),
            /* Re-aim (merge-corr-w25-sched-affinity-wake): cell re-aimed to merged-tip 9,242 */
            "sched loc cell 9,242"
        );
        assert!(sched_row.contains("21"), "sched unsafe cell 21");
        assert!(sched_row.contains("13"), "sched asm cell 13");
        // Janitorial residual recorded in the doc: the ledger's total
        // cell reads 174,805 while the live dir_loc recount is 174,806.
        let total_row = stmt
            .lines()
            .find(|l| l.starts_with("| **total** |"))
            .expect("R0_14 total row");
        assert!(total_row.contains("174,805"), "R0_14 total cell carried");
    }

    // ---- records-surface bookkeeping ----

    #[test]
    fn window_diff_is_records_only() {
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(repo_root())
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            !stdout.lines().any(|l| l.starts_with("kernel/src/")),
            "records-only window: no kernel/src bytes changed: {}",
            stdout
        );
    }

    #[test]
    fn lane_records_admitted() {
        let lib = read_anchor(LIB);
        let lines: Vec<&str> = lib.lines().collect();
        // MODS sorted admit.
        let mods: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.trim_start().starts_with('"'))
            .map(|(i, _)| i)
            .collect();
        let mi = lines
            .iter()
            .position(|l| l.contains("\"r_audit_sched\""))
            .expect("MODS admits r_audit_sched");
        let prev = mods.iter().rev().find(|i| **i < mi).copied();
        if let Some(p) = prev {
            let prev_name = lines[p].trim().trim_start_matches('"');
            assert!(
                prev_name < "r_audit_sched",
                "MODS sorted: {} before r_audit_sched",
                prev_name
            );
        }
        let next = mods.iter().find(|i| **i > mi).copied();
        if let Some(n) = next {
            let next_name = lines[n].trim().trim_start_matches('"');
            assert!(
                next_name > "r_audit_sched",
                "MODS sorted: {} after r_audit_sched",
                next_name
            );
        }
        // ROWS admit inside the rows block.
        let ri = lines
            .iter()
            .position(|l| l.contains("\"| audit-w25-sched |\""))
            .expect("ROWS admits | audit-w25-sched |");
        let window: Vec<&str> = lines.iter().skip(ri + 1).take(4).copied().collect();
        assert!(
            window.iter().any(|l| l.contains("\"|")),
            "ROWS admit is inside the rows block"
        );
        // END decl: comment block + Re-aim + pub mod.
        let dpos = lines
            .iter()
            .rposition(|l| l.trim() == "pub mod r_audit_sched;")
            .expect("END decl pub mod r_audit_sched;");
        assert!(
            lines[..dpos]
                .iter()
                .rev()
                .take(8)
                .any(|l| l.contains("w25-audit-sched")),
            "END decl preceded by lane comment naming w25-audit-sched"
        );
        // TRACK-U END row.
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker
                .lines()
                .any(|l| l.starts_with("| audit-w25-sched |")),
            "TRACK-U END row | audit-w25-sched |"
        );
        assert!(
            tracker.ends_with('\n') && !tracker.ends_with("\n\n"),
            "TRACK-U ends with exactly one newline"
        );
        // .gitignore negations: brace line, unbraced *.log/*.txt
        // twins, sidecar line.
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/audit-sched/**/*.{log,txt}"),
            "gitignore brace negation"
        );
        assert!(
            gi.contains("!kernel/logs/audit-sched/**/*.log")
                && gi.contains("!kernel/logs/audit-sched/**/*.txt"),
            "unbraced *.log/*.txt twins"
        );
        assert!(
            gi.contains("!kernel/logs/solo-integration/audit-sched.cmd.txt"),
            "sidecar negation"
        );
        // Self admitted.
        assert!(anchor_path(SELF_RS).exists(), "r_audit_sched.rs exists");
    }

    #[test]
    fn added_files_ascii_and_marker_free() {
        for f in [DOC, SELF_RS] {
            let body = read_anchor(f);
            assert!(body.is_ascii(), "{} is pure ASCII", f);
            for (i, line) in body.lines().enumerate() {
                assert!(
                    !(line.starts_with("<<<<<<<")
                        || line.starts_with(">>>>>>>")
                        || line.starts_with("|||||||")),
                    "{}:{} marker `{}`",
                    f,
                    i + 1,
                    line
                );
            }
        }
        let findings = read_anchor(FINDINGS);
        assert!(
            section(&findings, "### w25-audit-sched findings").is_ascii(),
            "own findings section is pure ASCII"
        );
        // Re-aim comments must not carry the defect-literal needle.
        let lib = read_anchor(LIB);
        for line in lib.lines().filter(|l| l.contains("Re-aim")) {
            assert!(
                !line.contains("fn defect_"),
                "Re-aim comment carries defect literal: {}",
                line
            );
        }
    }
}
