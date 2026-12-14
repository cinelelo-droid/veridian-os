//! r_audit_sched_smp_timer -- lane w25-audit-sched-smp-timer
//! (lane/w25-audit-sched-smp-timer): the record-only deep static
//! audit of the scheduler + SMP + timer/interrupt-driven preemption
//! surface pinned at the branch's own base
//! `2d46a7cf64c9515db9b1aa644f105617d32cdc9d` (the
//! origin/wave1/integration tip the lane rides on; the audited SHA is
//! the pinned base itself, the window above it is records-only).
//!
//!   * Scope: `kernel/src/sched/` -- scheduler, mod, tcb, sc, pi,
//!     timer_rearm, placement plus the interrupt/preemption spine:
//!     arch/x86_64/{timer,idt,interrupts,smp,syscall}.rs, mm/tlb.rs
//!     (shootdown arm), syscall/abi.rs (deferred IRQ drain leg) --
//!     14 files, 16,472 lines deep-walked; smp_bootstrap_model.rs,
//!     ioapic.rs, pi_selftest.rs, the vmrun GIF window, context.rs
//!     switch_to and cap/space lock interiors enumerated only.
//!   * Verdicts: 0c/1M/2m/3n -- F-SCHED-4 (M) blocking scheduler
//!     locks inside IRQ/IPI handlers paired with unguarded
//!     acquisitions reachable with IF=1 (idle-drain + reclaim `sti`
//!     windows): a timer IRQ expiring an armed waiter mid-drain or an
//!     inbound IPI inside an IF=1 queue hold spins on a mutex the
//!     preempted context can never release; m-class F-SCHED-5 (#NM
//!     handler blocking locks in exception context) and F-SCHED-6
//!     (preemption IPI sent under the held target-queue lock +
//!     unbounded ICR spin inside it); n-class F-SCHED-7..9
//!     (programmed-interval tick charge drift, hardirq steal scan +
//!     silently-dropped pull mailboxes, post-commit early return in
//!     execute_switch).
//!   * Findings F-SCHED-4..9 in `docs/tracku/
//!     AUDIT_SCHED_SMP_TIMER.md` + `docs/tracku/AUDIT_FINDINGS.md`
//!     `### w25-audit-sched-smp-timer`; `| audit-sched-smp-timer |` is
//!     the TRACK-U END row; the contract sidecar `kernel/logs/
//!     solo-integration/w25-audit-sched-smp-timer.cmd.txt` rides the
//!     lane window.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/AUDIT_SCHED_SMP_TIMER.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_sched_smp_timer.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const IDT: &str = "kernel/src/arch/x86_64/idt.rs";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const SMP: &str = "kernel/src/arch/x86_64/smp.rs";
    const ABI: &str = "kernel/src/syscall/abi.rs";
    const BASE: &str = "2d46a7cf64c9515db9b1aa644f105617d32cdc9d";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "7efefa7e9e4c67989b79a43c3f8793fb41c49caf";

    /// The deep-walk census set (14 files) -- the recount runs over
    /// exactly this list, so the doc's totals are re-derivable and
    /// the coverage claim is self-verifying.
    const SCOPE: &[&str] = &[
        "kernel/src/sched/scheduler.rs",
        "kernel/src/sched/mod.rs",
        "kernel/src/sched/tcb.rs",
        "kernel/src/sched/sc.rs",
        "kernel/src/sched/pi.rs",
        "kernel/src/sched/timer_rearm.rs",
        "kernel/src/sched/placement.rs",
        "kernel/src/arch/x86_64/timer.rs",
        "kernel/src/arch/x86_64/idt.rs",
        "kernel/src/arch/x86_64/interrupts.rs",
        "kernel/src/arch/x86_64/smp.rs",
        "kernel/src/arch/x86_64/syscall.rs",
        "kernel/src/mm/tlb.rs",
        "kernel/src/syscall/abi.rs",
    ];

    /// wc-style line count under the merge26 convention: lossy
    /// decode, `'\n'` count +1 when the last line is unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    fn dir_loc(dir: &str) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![repo_root().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .expect("under root")
                        .to_string_lossy()
                        .to_string();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let d = read_anchor(DOC);
        for needle in [
            "w25-audit-sched-smp-timer",
            "2d46a7cf6",
            "0c / 1M / 2m / 3n",
            "F-SCHED-4",
            "F-SCHED-9",
            "## Coverage / limitations",
            "## Recommended fix order",
            "Honest negatives",
            "16,472",
            "## Gates",
        ] {
            assert!(
                d.contains(needle),
                "AUDIT_SCHED_SMP_TIMER.md missing {needle}"
            );
        }
    }

    /// AUDIT_FINDINGS carries the lane section with all six rows
    /// recorded Status OPEN.
    #[test]
    fn findings_rows_present() {
        let f = read_anchor(FINDINGS);
        assert!(
            f.contains("### w25-audit-sched-smp-timer"),
            "AUDIT_FINDINGS missing ### w25-audit-sched-smp-timer"
        );
        let sec = f.find("### w25-audit-sched-smp-timer").expect("section");
        let tail = &f[sec..];
        for n in 4..=9 {
            let row = format!("| F-SCHED-{n} |");
            let at = tail.find(&row).unwrap_or_else(|| panic!("missing {row}"));
            let line = tail[at..].lines().next().expect("row line");
            assert!(
                // Re-aim (integrator post-#775): merge flipped the rows.
                line.contains("| MERGED (PR #775) |"),
                "F-SCHED-{n} row not OPEN: {line}"
            );
        }
    }

    /// Lexical recount over the 14-file spine matches the doc's
    /// coverage claims; drift flips this pin red.
    #[test]
    fn lexical_spine_recount() {
        let total: u64 = SCOPE.iter().map(|f| wc_loc(f)).sum();
        assert_eq!(SCOPE.len(), 14, "scope file count drifted");
        assert_eq!(
            total,
            19_348 /* Re-aim (orch4-smprace): 18_654 -> 19_348 (SMP user placement: CALL fallback, park races, AP clock, reap sweep, TLB servicing mutex) */ /* Re-aim (orch4-l14): 18_593 -> 18_654 (lote 12-14: devhandle gate, soak-counters, RX drain guard) */ /* Re-aim (orch4): 18_588 -> 18_593 (+5 abi.rs host stub re-export) */ /* Re-aim (lane8): 17_899 -> 18_588 */, /* Re-aim (merge-corr-w25-sched-affinity-wake): fused-tip SCOPE recount 17_899 */
            /* Re-aim integrator post-#778 */
            "scope line census drifted"
        );
    }

    /// F-SCHED-4 (M): `unblock_thread_inner_pred` holds
    /// `CORE_QUEUES[cpu]` + `THREADS[thread_idx]` with no IRQ guard --
    /// the same acquisition is reachable with IF=1 through the idle
    /// drain leg (`ap_idle_loop:5099` -> `drain_pending_irq_deliveries`
    /// -> `unblock_thread_if_generation`) and the reclaim `sti` sweep,
    /// while timer IRQs and inbound 250/252 IPIs take the same locks
    /// blocking in hardirq. Healed shape: the acquisition window is
    /// IRQ-atomic (disable_interrupts/without_interrupts present
    /// inside the function before the queue hold).
    #[test]
    fn defect_sched4_unblock_hold_not_irq_atomic() {
        let s = read_anchor(SCHED);
        let f = s
            .find("fn unblock_thread_inner_pred")
            .expect("unblock fn drifted");
        let w = &s[f..s.len().min(f + 2_600)];
        assert!(
            w.contains("disable_interrupts") || w.contains("without_interrupts"),
            "F-SCHED-4 healed: unblock_thread_inner_pred's CORE_QUEUES+THREADS hold is IRQ-atomic"
        );
    }

    /// F-SCHED-4 companion: the same function's probe leg takes
    /// `THREADS[thread_idx]` unguarded ahead of the queue hold.
    /// Healed shape: a guard precedes the probe too (same window
    /// contract -- kept separate so a partial heal still names the
    /// remaining defect).
    #[test]
    fn defect_sched4_irq_side_still_blocking() {
        let s = read_anchor(SCHED);
        // The IRQ-side blocking acquisitions the unguarded holds
        // collide with: vector 250's yield_now queue lock and the
        // drain_expired THREADS hold. Healed shape: either leg goes
        // non-blocking (try_lock + defer) -- asserted on the drain
        // path, the narrowest hardirq THREADS acquisition.
        let d = s
            .find("fn drain_expired_timer_events")
            .expect("drain fn drifted");
        let w = &s[d..s.len().min(d + 2_200)];
        assert!(
            w.contains("try_lock"),
            "F-SCHED-4 healed (irq side): drain_expired_timer_events THREADS hold is non-blocking"
        );
    }

    /// F-SCHED-5 (m): the #NM lazy-FPU handler takes blocking
    /// `CORE_QUEUES[cpu_id].lock()` + `with_tcb_mut` holds in
    /// exception context. Healed shape: the handler's queue
    /// acquisition is non-blocking (try_lock with the fninit/deferred
    /// fallback) or the lock is gone entirely.
    #[test]
    fn defect_sched5_nm_handler_blocking_lock() {
        let i = read_anchor(INTERRUPTS);
        assert!(
            !i.contains("crate::sched::scheduler::CORE_QUEUES[cpu_id].lock()"),
            "F-SCHED-5 healed: #NM handler no longer takes a blocking CORE_QUEUES lock"
        );
    }

    /// F-SCHED-6 (m): the remote-wake `send_preemption_ipi` executes
    /// inside the still-held target-queue guard in
    /// `unblock_thread_inner_pred`. Healed shape: the queue guard is
    /// dropped before the send (a `drop(q)` between the
    /// `push_ready_back_inner` and the `send_preemption_ipi` sites).
    #[test]
    fn defect_sched6_ipi_sent_under_target_queue_hold() {
        let s = read_anchor(SCHED);
        let f = s
            .find("fn unblock_thread_inner_pred")
            .expect("unblock fn drifted");
        let w = &s[f..s.len().min(f + 3_400)];
        let send = w
            .find("send_preemption_ipi")
            .expect("ipi send site drifted");
        let push = w
            .find("push_ready_back_inner(&mut q")
            .expect("push site drifted");
        let drop_q = w.find("drop(q);");
        assert!(
            drop_q.map(|d| d > push && d < send).unwrap_or(false),
            "F-SCHED-6 healed: the queue guard is released before send_preemption_ipi"
        );
    }

    /// F-SCHED-7 (n): `timer_tick`'s success path charges the
    /// *programmed* interval (`last_oneshot_us` shadow) rather than a
    /// measured elapsed, so IRQ latency silently drops out of
    /// `local_ticks`/`sched_now_us`. Healed shape: the elapsed
    /// expression no longer reads the armed-shadow verbatim (a
    /// measured source -- current-count delta / TSC -- replaces it).
    #[test]
    fn defect_sched7_programmed_interval_charge() {
        let s = read_anchor(SCHED);
        assert!(
            !s.contains("let elapsed = crate::arch::x86_64::last_oneshot_us(cpu)"),
            "F-SCHED-7 healed: elapsed is measured, not the programmed-interval shadow"
        );
    }

    /// F-SCHED-8 (n): the idle loop's PULL_REQUESTS enqueue discards
    /// the bounded-mailbox result uncounted, and
    /// `handle_pull_task_ipi` runs the whole steal scan in hardirq.
    /// Healed shape: the enqueue result is inspected/counted (the
    /// bare `let _ =` is gone).
    #[test]
    fn defect_sched8_pull_enqueue_drop_uncounted() {
        let s = read_anchor(SCHED);
        assert!(
            !s.contains("let _ = PULL_REQUESTS[victim].enqueue(cpu_id);"),
            "F-SCHED-8 healed: pull-mailbox overflow is no longer silently discarded"
        );
    }

    /// F-SCHED-9 (n): `execute_switch`'s `cpu >= 4` early return sits
    /// after the TSS/kernel-rsp writes and after `q.current` was
    /// already repointed -- a committed switch it never performs.
    /// Healed shape: the guard precedes the side-effecting writes (or
    /// is gone), so the early return cannot skip `switch_to` mid-
    /// commit.
    #[test]
    fn defect_sched9_post_commit_early_return() {
        let s = read_anchor(SCHED);
        let e = s.find("fn execute_switch").expect("execute_switch drifted");
        let w = &s[e..s.len().min(e + 3_400)];
        let guard = w.find("if cpu >= 4");
        let kstack_write = w
            .find("set_kernel_stack(pending.new_kernel_stack)")
            .expect("kstack write drifted");
        assert!(
            guard.map(|g| g < kstack_write).unwrap_or(true),
            "F-SCHED-9 healed: the cpu>=4 guard precedes the switch side-effects"
        );
    }

    /// The defective sites pinned verbatim -- green at pin, red on
    /// drift so the defect pins above stay honest.
    #[test]
    fn defective_sites_verbatim_at_pin() {
        let s = read_anchor(SCHED);
        // Re-aim integrator post-#775: IRQ-side acquisitions are try_lock now.
        assert!(s.contains("if let Some(mut q) = CORE_QUEUES[cpu].try_lock() {"));
        // Re-aim integrator post-#775: pull overflow counted, not dropped.
        assert!(s.contains("if PULL_REQUESTS[victim].enqueue(cpu_id).is_err() {"));
        // Re-aim integrator post-#775: elapsed is TSC-measured with carry.
        assert!(s.contains("let elapsed = if prev != 0 && measured != 0 {"));
        assert!(s.contains("pub(crate) fn drain_expired_timer_events(\n    q: &mut CoreQueue,"));
        let i = read_anchor(INTERRUPTS);
        // Re-aim integrator post-#775: #NM handler defers on try_lock fail.
        assert!(i.contains(
            "let Some(mut q) = crate::sched::scheduler::CORE_QUEUES[cpu_id].try_lock() else {"
        ));
        let smp = read_anchor(SMP);
        assert!(smp.contains("while (lapic_read(0x300) & (1 << 12)) != 0 {"));
        let idt = read_anchor(IDT);
        // Re-aim integrator post-#775: vec250 dispatches the IPI-safe yield.
        assert!(idt.contains("crate::sched::scheduler::yield_now_from_ipi();"));
    }

    /// Verified-good invariants the audit walked (the honest
    /// negatives) -- these are green and must stay green.
    #[test]
    fn honest_negatives_hold() {
        let s = read_anchor(SCHED);
        assert!(
            s.contains("\"sti\", \"hlt\", options(nomem, nostack)"),
            "atomic sti;hlt idle entry present (F-SCHED-1 heal)"
        );
        assert!(
            s.contains("UNACCOUNTED_TICK_US"),
            "fail-path tick carry present (F-SCHED-2 heal)"
        );
        assert!(
            s.contains("return Err(\"cannot migrate a blocked thread through affinity\")"),
            "blocked threads refuse affinity migration"
        );
        assert!(
            s.contains("fn begin_remote_migration"),
            "staged migration begin present"
        );
        assert!(
            s.contains("fn rollback_remote_migration"),
            "staged migration rollback present"
        );
        let abi = read_anchor(ABI);
        assert!(
            abi.contains("fn drain_pending_irq_deliveries"),
            "deferred IRQ drain leg present (F-EXPIRQ-REV-3)"
        );
        let smp = read_anchor(SMP);
        assert!(
            smp.contains("fn send_ipi_to_logical"),
            "logical-id IPI send present"
        );
    }

    /// TRACK-U rows, lib.rs `pub mod` decls, whole-tree `fn defect_`
    /// sites, kernel/src loc by the newline convention -- every cell
    /// asserted equals the live recount including this lane's own
    /// admits (+1 row, +1 decl, +this file's defect sites).
    #[test]
    fn census_re_derived_at_pin_point() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_307 /* Re-aim (lane8): 1_252 -> 1_307 */, /* Re-aim (merge-corr-w25-sched-affinity-wake): fused-tip rows recount 1_252 */
            /* Re-aim integrator post-#775 */
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_530 /* Re-aim (lane8): 1_466 -> 1_530 */, /* Re-aim (merge-corr-w25-sched-affinity-wake): fused-tip decls recount 1_466 */
            /* Re-aim integrator post-#775 */
            "pub mod decl census"
        );
        let src =
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir");
        let mut sites = 0usize;
        for e in src {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches("fn defect_").count();
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(mine, 10, "7 defect pins + 3 self-referential needles");
        assert_eq!(
            sites,
            1_559 + mine, /* Re-aim (merge-corr-w25-sched-affinity-wake): base 1_463 -> 1_559 */
            /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_458 -> 1_463 */ /* Re-aim (merge-corr-w25-space-doors): base 1_456 -> 1_458 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_452 -> 1_456 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_448 -> 1_452 */ /* Re-aim (merge-audit-vm-runloop): base 1_306 -> 1_448 */ /* Re-aim integrator post-#776 */
            "defect-site census drifted"
        );
        assert_eq!(
            dir_loc("kernel/src"),
            175_270, /* Re-aim (merge-corr-w25-sched-affinity-wake): fused-tip recount 175_270 */
            /* Re-aim integrator post-#778 */
            "kernel/src total loc"
        );
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (docs + tracker
    /// + pin + lib.rs + .gitignore + evidence + sidecar).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let root = repo_root();
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(&root)
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [DOC, FINDINGS, TRACKER, SELF_RS, LIB, GITIGNORE];
        for line in names.lines() {
            assert!(
                allowed.contains(&line)
                    || line.starts_with("kernel/logs/audit-sched-smp-timer/")
                    || line == "kernel/logs/solo-integration/w25-audit-sched-smp-timer.cmd.txt",
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + .gitignore
    /// negations + evidence files; END asserts hatch on any successor
    /// landing.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| audit-sched-smp-timer |"),
            "TRACK-U missing | audit-sched-smp-timer | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_sched_smp_timer\""),
            "lib.rs MODS missing r_audit_sched_smp_timer"
        );
        assert!(
            lib.contains("| audit-sched-smp-timer |"),
            "lib.rs ROWS missing | audit-sched-smp-timer |"
        );
        assert!(
            lib.contains("pub mod r_audit_sched_smp_timer;"),
            "lib.rs missing END decl pub mod r_audit_sched_smp_timer;"
        );
        assert!(
            track
                .lines()
                .last()
                .map(|l| l.starts_with("| audit-sched-smp-timer |") || crate::successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        assert!(
            lib.lines()
                .rev()
                .find(|l| l.starts_with("pub mod "))
                .map(|l| l.trim() == "pub mod r_audit_sched_smp_timer;"
                    || crate::successor_admits(l))
                .unwrap_or(false),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/audit-sched-smp-timer/**/*.log",
            "!kernel/logs/audit-sched-smp-timer/**/*.txt",
            "!kernel/logs/solo-integration/w25-audit-sched-smp-timer.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        let ev = anchor_path("kernel/logs/audit-sched-smp-timer");
        assert!(ev.is_dir(), "evidence dir exists");
        assert!(ev.join("sites.txt").exists());
        assert!(ev.join("census.txt").exists());
        assert!(ev.join("suite.log").exists());
    }

    /// US-ASCII on every file this lane adds (doc, pin, evidence,
    /// sidecar) -- the record contract is byte-clean.
    #[test]
    fn added_files_ascii() {
        for rel in [
            DOC,
            SELF_RS,
            "kernel/logs/audit-sched-smp-timer/sites.txt",
            "kernel/logs/audit-sched-smp-timer/census.txt",
            "kernel/logs/audit-sched-smp-timer/suite.log",
            "kernel/logs/solo-integration/w25-audit-sched-smp-timer.cmd.txt",
        ] {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
    }
}
