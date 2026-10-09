//! KERNEL-FIX LANE -- `fix-w25-sched-smp` (branched off
//! `origin/wave1/integration` tip
//! `0b13f4bd941ebddefc7e778336c5fee6f16d53e2`): heals the six
//! findings of the `audit-sched-smp-timer` record lane (PR #770,
//! doc `docs/tracku/AUDIT_SCHED_SMP_TIMER.md`, ledger rows
//! F-SCHED-4..9 in `docs/tracku/AUDIT_FINDINGS.md`).
//!
//!   * F-SCHED-4 (M) -- scheduler locks taken blocking inside
//!     IRQ/IPI handlers while sibling acquisitions run unguarded
//!     with IF=1 reachable. The IRQ-side acquisitions are now
//!     try-lock+defer/non-blocking (vec250 dispatches
//!     `yield_now_from_ipi`, the vec252 pull handler and the
//!     timer drain/incumbent probes try_lock and bail), and the
//!     IF=1-reachable thread-side holds are IRQ-atomic
//!     (`unblock_thread_inner_pred` runs under
//!     disable_interrupts; the `*_inner` scheduler mutations ride
//!     `without_interrupts` wrappers).
//!   * F-SCHED-5 (m) -- the #NM lazy-FPU handler's
//!     CORE_QUEUES + with_tcb_mut acquisitions in exception
//!     context are `try_lock`s with an fninit/return fallback.
//!   * F-SCHED-6 (m) -- the preemption IPI now leaves the held
//!     target queue (`drop(q)` between the push and the send in
//!     `unblock_thread_inner_pred`; `set_affinity` hoists the send
//!     behind the THREADS hold), and the ICR delivery-status spin
//!     is bounded by `ICR_DELIVERY_SPIN_LIMIT`, timed-out sends
//!     counted on `ICR_DELIVERY_TIMEOUTS`.
//!   * F-SCHED-7 (n) -- `timer_tick` charges MEASURED elapsed
//!     (LAST_TICK_TSC delta via `tsc_ticks_to_us`, armed-shadow
//!     fallback on first tick) instead of the programmed
//!     interval, and the post-lock tail is charged to the
//!     preempted incumbent (`LAST_TAIL_US` + `tail_owner`), not
//!     the next tick's current.
//!   * F-SCHED-8 (n) -- `handle_pull_task_ipi` services ONE
//!     dequeued pull request per IPI under a single
//!     `CORE_QUEUES[my_cpu].try_lock()` (the full steal scan is
//!     gone from hardirq), and both the idle-loop enqueue and the
//!     unserviced-pull arms count drops on
//!     `DROPPED_PULL_REQUESTS`.
//!   * F-SCHED-9 (n) -- `execute_switch`'s `cpu >= 4` early
//!     return now precedes the committed switch's side effects
//!     (it sits above the TSS/kernel-rsp writes).
//!
//! The audit pin's `defect_sched4..9` fns flip green on these
//! heals; its literal-anchor pin `defective_sites_verbatim_at_pin`
//! and the pinned censuses (`lexical_spine_recount`,
//! `census_re_derived_at_pin_point`) go red by construction --
//! expected-red class, the integrator re-aims them at merge. The
//! audit module itself is untouched -- zero records-side re-aims
//! this lane.
//!
//! Evidence: `kernel/logs/fix-w25-sched-smp/` (own-pins log +
//! audit-module flip tail + gate receipts). Lane doc
//! `docs/tracku/FIX_W25_SCHED_SMP.md`; sidecar
//! `kernel/logs/solo-integration/fix-w25-sched-smp.cmd.txt`.

#[cfg(test)]
mod tests {
    use std::process::Command;

    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_sched_smp.rs";
    /// The lane's own records head -- pins diff the literal
    /// lane window `BASE..LANE_HEAD`, never a moving HEAD.
    /// Filled by the freeze commit that follows the content
    /// commit (mega2 convention).
    const LANE_HEAD: &str = "d47cb19872e4a1ab25f2438e07b6d26d62a261a5";
    const BASE: &str = "0b13f4bd941ebddefc7e778336c5fee6f16d53e2";
    const LANE: &str = "w25-sched-smp";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const IDT: &str = "kernel/src/arch/x86_64/idt.rs";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const SMP: &str = "kernel/src/arch/x86_64/smp.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_sched_smp_timer.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/FIX_W25_SCHED_SMP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-sched-smp.cmd.txt";
    const AUDIT: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The granted production surfaces, in `git diff` lexical
    /// order -- `kernel/src/arch/x86_64/{idt,interrupts,smp}.rs`
    /// + `kernel/src/sched/scheduler.rs` per the dispatch grant.
    const PROD: &[&str] = &[IDT, INTERRUPTS, SMP, SCHED];

    /// First line carrying `needle` (1-based).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The raw text of the window: the line carrying `open` up
    /// to (not including) the line carrying `next`.
    fn window_text(text: &str, open: &str, next: &str) -> String {
        let start = line_idx(text, open);
        let end = line_idx(text, next);
        assert!(start < end, "window inverted: {open} .. {next}");
        text.lines()
            .skip(start - 1)
            .take(end - start)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Occurrence count of `needle` in `text`.
    fn count(text: &str, needle: &str) -> usize {
        text.matches(needle).count()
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

    /// `git diff --name-only BASE..LANE_HEAD -- <paths>` -- the
    /// lane window is literal, per contract.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        let range = format!("{BASE}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === F-SCHED-4 (M) -- IRQ-side acquisitions are
    //     non-blocking; thread-side holds are IRQ-atomic.

    /// The IRQ-side blocking acquisitions are gone: the timer
    /// drain's THREADS hold, the timer incumbent probes, the
    /// candidate scan, the affinity probe and the vec252 pull
    /// handler all `try_lock` and defer/bail; vec250 dispatches
    /// the non-blocking `yield_now_from_ipi`.
    #[test]
    fn fix_sched4_irq_side_acquisitions_nonblocking() {
        let s = read_anchor(SCHED);
        // The audit's asserted leg: the drain window's THREADS
        // acquisition is a try_lock + re-push defer.
        let d = s
            .find("fn drain_expired_timer_events")
            .expect("drain fn drifted");
        let w = &s[d..s.len().min(d + 2_200)];
        for needle in [
            "THREADS[thread_idx].try_lock()",
            "q.timer_queue.push(TimerEvent",
        ] {
            assert!(
                w.contains(needle),
                "F-SCHED-4 drain needle missing: {needle}"
            );
        }
        // vec250 now dispatches the non-blocking yield arm.
        let idt = read_anchor(IDT);
        assert!(
            idt.contains("crate::sched::scheduler::yield_now_from_ipi()"),
            "F-SCHED-4: vec250 still dispatches the blocking yield_now"
        );
        let y = s
            .find("pub fn yield_now_from_ipi()")
            .expect("yield_now_from_ipi missing");
        let yw = &s[y..s.len().min(y + 900)];
        assert!(
            yw.contains("CORE_QUEUES[cpu].try_lock()"),
            "F-SCHED-4: yield_now_from_ipi is not non-blocking"
        );
        // The vec252 handler's queue acquisition is a try_lock.
        let h = s
            .find("pub fn handle_pull_task_ipi()")
            .expect("pull handler drifted");
        let hw = &s[h..s.len().min(h + 3_500)];
        assert!(
            hw.contains("CORE_QUEUES[my_cpu].try_lock()"),
            "F-SCHED-4: handle_pull_task_ipi still blocks on CORE_QUEUES"
        );
        // Timer-IRQ incumbent probes + the candidate scan try_lock.
        for needle in [
            "let Some(mut threads) = THREADS[cur_idx].try_lock() else {\n                return None;",
            "let Some(thread) = THREADS[idx].try_lock() else {",
            "let Some(mut thread) = THREADS[thread_idx].try_lock() else {\n        return;",
        ] {
            assert!(s.contains(needle), "F-SCHED-4 try-lock site missing: {needle}");
        }
    }

    /// The IF=1-reachable thread-side holds are IRQ-atomic:
    /// `unblock_thread_inner_pred` wraps its probe + queue hold in
    /// disable/restore_interrupts, and every mutation surface a
    /// hardirq could contend runs through a `without_interrupts`
    /// wrapper on a `*_inner` body.
    #[test]
    fn fix_sched4_thread_holds_irq_atomic() {
        let s = read_anchor(SCHED);
        let f = s
            .find("fn unblock_thread_inner_pred")
            .expect("unblock fn drifted");
        let w = &s[f..s.len().min(f + 2_600)];
        assert!(
            w.contains("let irq_was_enabled = disable_interrupts();"),
            "F-SCHED-4: unblock's hold is not IRQ-atomic"
        );
        let close = s
            .find("restore_interrupts(irq_was_enabled);\n}\n\n/// w25-sys2-atomicity")
            .expect("unblock restore site drifted");
        assert!(close > f, "unblock restore precedes its fn");
        // The mutation surfaces all ride without_interrupts
        // wrappers onto *_inner bodies.
        for pair in [
            ("pub fn resume_thread(", "fn resume_thread_inner("),
            ("pub fn set_affinity(", "fn set_affinity_inner("),
            (
                "pub fn migrate_thread_core(",
                "fn migrate_thread_core_inner(",
            ),
            ("pub fn start_thread(", "fn start_thread_inner("),
            ("pub fn fault_reply_thread(", "fn fault_reply_thread_inner("),
            ("fn delete_thread_impl(", "fn delete_thread_impl_inner("),
            (
                "pub fn set_thread_priority(",
                "fn set_thread_priority_inner(",
            ),
        ] {
            let wrapper = s
                .find(pair.0)
                .unwrap_or_else(|| panic!("{} missing", pair.0));
            let inner = s
                .find(pair.1)
                .unwrap_or_else(|| panic!("{} missing", pair.1));
            let body = &s[wrapper..inner];
            assert!(
                body.contains("crate::arch::x86_64::interrupts::without_interrupts(|| {"),
                "F-SCHED-4: {} does not ride without_interrupts",
                pair.0
            );
        }
    }

    // === F-SCHED-5 (m) -- the #NM handler cannot spin on
    //     scheduler locks.

    /// Both CORE_QUEUES acquisitions inside
    /// `device_not_available_handler` are try_locks with an
    /// fninit + return fallback; no blocking `.lock()` remains
    /// on the queue in exception context.
    #[test]
    fn fix_sched5_nm_handler_nonblocking() {
        let i = read_anchor(INTERRUPTS);
        let f = i
            .find("fn device_not_available_handler")
            .expect("#NM handler drifted");
        let w = &i[f..i.len().min(f + 9_000)];
        assert_eq!(
            count(w, "crate::sched::scheduler::CORE_QUEUES[cpu_id].try_lock()"),
            2,
            "F-SCHED-5: the #NM handler's CORE_QUEUES acquisitions are not both try_lock"
        );
        assert!(
            !w.contains("CORE_QUEUES[cpu_id].lock()"),
            "F-SCHED-5: a blocking CORE_QUEUES lock survived in the #NM handler"
        );
        assert!(
            w.contains("core::arch::asm!(\"fninit\""),
            "F-SCHED-5: the fninit fallback is gone"
        );
    }

    // === F-SCHED-6 (m) -- publish-then-kick IPI ordering +
    //     bounded ICR delivery spin.

    /// The preemption send leaves the held target queue in both
    /// senders (unblock drops the guard before the send;
    /// set_affinity hoists it behind the THREADS hold).
    #[test]
    fn fix_sched6_ipi_sent_after_unlock() {
        let s = read_anchor(SCHED);
        let f = s
            .find("fn unblock_thread_inner_pred")
            .expect("unblock fn drifted");
        let w = &s[f..s.len().min(f + 3_400)];
        let send = w.find("send_preemption_ipi").expect("ipi send drifted");
        let push = w
            .find("push_ready_back_inner(&mut q")
            .expect("push site drifted");
        let drop_q = w.find("drop(q);").expect("drop(q) missing");
        assert!(
            push < drop_q && drop_q < send,
            "F-SCHED-6: the queue guard is not released before send_preemption_ipi"
        );
        // set_affinity: the send hoists out of the THREADS hold
        // onto the send_preemption flag arm.
        let a = s
            .find("fn set_affinity_inner(")
            .expect("set_affinity drifted");
        let aw = &s[a..s.len().min(a + 9_000)];
        let flag = aw
            .find("send_preemption = true;")
            .expect("send flag drifted");
        let send2 = aw
            .find("if send_preemption {")
            .expect("hoisted send arm missing");
        assert!(
            flag < send2 && aw[send2..].contains("send_preemption_ipi"),
            "F-SCHED-6: set_affinity's send is not hoisted behind the THREADS hold"
        );
    }

    /// The ICR delivery-status spin is bounded: `icr_wait_idle`
    /// returns bool, the four send sites bail on timeout, and
    /// the timeouts are counted.
    #[test]
    fn fix_sched6_icr_spin_bounded() {
        let smp = read_anchor(SMP);
        for needle in [
            "const ICR_DELIVERY_SPIN_LIMIT: u32 = 1_000_000;",
            "pub static ICR_DELIVERY_TIMEOUTS:",
            "unsafe fn icr_wait_idle() -> bool",
            "ICR_DELIVERY_TIMEOUTS.fetch_add(1,",
            "while (lapic_read(0x300) & (1 << 12)) != 0 {",
        ] {
            assert!(
                smp.contains(needle),
                "F-SCHED-6 ICR needle missing: {needle}"
            );
        }
        // Re-aim (merge-fix-irq-ipi integrator): the four send sites
        // now route through `send_icr_atomic`, which gates the
        // delivery-pending wait on `icr_wait_idle` internally -- the
        // per-site gate collapsed into the helper; the four callers
        // are the three broadcast arms + send_ipi_to_logical.
        assert_eq!(
            count(&smp, "if !icr_wait_idle() {"),
            1,
            "F-SCHED-6: send_icr_atomic does not gate on icr_wait_idle"
        );
        assert_eq!(
            count(&smp, "send_icr_atomic("),
            5,
            "F-SCHED-6: not all four send sites route through send_icr_atomic"
        );
        assert!(
            smp.contains(
                "Err(crate::arch::x86_64::smp_bootstrap_model::ModelError::OfflineIcrTarget)"
            ),
            "F-SCHED-6: send_ipi_to_logical does not refuse a wedged ICR"
        );
    }

    // === F-SCHED-7 (n) -- measured-elapsed tick charge +
    //     tail to the preempted incumbent.

    /// `timer_tick` measures elapsed on the TSC (armed-shadow
    /// fallback on the first tick) and charges the post-lock
    /// tail to the preempted incumbent, not the next tick's
    /// current.
    #[test]
    fn fix_sched7_measured_elapsed_and_tail_charge() {
        let s = read_anchor(SCHED);
        for needle in [
            "static LAST_TICK_TSC: [AtomicU64; CORE_QUEUE_COUNT]",
            "static LAST_TAIL_US: [AtomicU64; CORE_QUEUE_COUNT]",
            "static SCHED_TSC_HZ: AtomicU64",
            "fn tsc_ticks_to_us(delta: u64) -> u64",
            "let prev = LAST_TICK_TSC[cpu].swap(now, Ordering::AcqRel);",
            "let measured = tsc_ticks_to_us(now.saturating_sub(prev));",
            "let prior_tail_us = LAST_TAIL_US[cpu].swap(0, Ordering::AcqRel);",
            "tail_owner = q.current;",
            "elapsed.saturating_sub(prior_tail_us)",
            "LAST_TAIL_US[cpu].store(tail_us",
            "entry.sched_ctx.tick_elapsed(tail_us);",
        ] {
            assert!(s.contains(needle), "F-SCHED-7 needle missing: {needle}");
        }
        assert!(
            !s.contains("let elapsed = crate::arch::x86_64::last_oneshot_us(cpu)"),
            "F-SCHED-7: the programmed-interval charge survived"
        );
        // The fallback arm reads the armed shadow plus the
        // unaccounted carry -- only on the first/degene tick.
        assert!(
            s.contains("crate::arch::x86_64::last_oneshot_us(cpu) + carried"),
            "F-SCHED-7: the armed-shadow fallback arm drifted"
        );
    }

    // === F-SCHED-8 (n) -- bounded per-IPI pull work +
    //     counted drops.

    /// `handle_pull_task_ipi` services a single dequeued pull
    /// per IPI under one try_lock (the 256-queue steal scan is
    /// gone from hardirq), and both drop channels count on
    /// `DROPPED_PULL_REQUESTS`.
    #[test]
    fn fix_sched8_bounded_pull_work_and_counted_drops() {
        let s = read_anchor(SCHED);
        assert!(
            s.contains("pub static DROPPED_PULL_REQUESTS: AtomicU64 = AtomicU64::new(0);"),
            "F-SCHED-8: DROPPED_PULL_REQUESTS static missing"
        );
        let h = s
            .find("pub fn handle_pull_task_ipi()")
            .expect("pull handler drifted");
        let hw = &s[h..s.len().min(h + 12_000)];
        // Exactly one dequeue per IPI -- the scan loop is gone.
        assert_eq!(
            count(hw, "PULL_REQUESTS[my_cpu].dequeue()"),
            1,
            "F-SCHED-8: the handler dequeues more than one pull per IPI"
        );
        assert!(
            !hw.contains("for victim in"),
            "F-SCHED-8: the steal scan survived inside hardirq"
        );
        assert!(
            hw.contains("DROPPED_PULL_REQUESTS.fetch_add(1"),
            "F-SCHED-8: unserviced pulls are not counted"
        );
        // The idle-loop enqueue arm inspects the mailbox result.
        assert!(
            s.contains(
                "if PULL_REQUESTS[victim].enqueue(cpu_id).is_err() {\n                    DROPPED_PULL_REQUESTS.fetch_add(1, Ordering::Relaxed);"
            ),
            "F-SCHED-8: the enqueue overflow arm does not count the drop"
        );
        assert!(
            !s.contains("let _ = PULL_REQUESTS[victim].enqueue(cpu_id);"),
            "F-SCHED-8: the silent pull drop survived"
        );
    }

    // === F-SCHED-9 (n) -- the guard precedes the committed
    //     switch's side effects.

    /// `execute_switch`'s `cpu >= 4` early return sits above the
    /// TSS/kernel-rsp writes -- it can no longer skip switch_to
    /// mid-commit.
    #[test]
    fn fix_sched9_guard_above_side_effects() {
        let s = read_anchor(SCHED);
        let e = s.find("fn execute_switch").expect("execute_switch drifted");
        let w = &s[e..s.len().min(e + 3_400)];
        let guard = w.find("if cpu >= 4").expect("cpu>=4 guard missing");
        let kstack = w
            .find("set_kernel_stack(pending.new_kernel_stack)")
            .expect("kstack write drifted");
        assert!(
            guard < kstack,
            "F-SCHED-9: the cpu>=4 guard does not precede the switch side-effects"
        );
    }

    /// The audit pin module is untouched -- its defect asserts
    /// still pin the defected literals, and the healed code
    /// flips each defect_* green at run time (the integrator
    /// re-aims the literal-anchor/census pins at merge). This
    /// pin re-verifies each flip is REAL on the live text.
    #[test]
    fn fix_audit_pin_untouched_and_flips() {
        let pin = read_anchor(AUDIT_PIN);
        for needle in [
            "fn defect_sched4_unblock_hold_not_irq_atomic",
            "fn defect_sched4_irq_side_still_blocking",
            "fn defect_sched5_nm_handler_blocking_lock",
            "fn defect_sched6_ipi_sent_under_target_queue_hold",
            "fn defect_sched7_programmed_interval_charge",
            "fn defect_sched8_pull_enqueue_drop_uncounted",
            "fn defect_sched9_post_commit_early_return",
            "let _ = PULL_REQUESTS[victim].enqueue(cpu_id);",
            "let elapsed = crate::arch::x86_64::last_oneshot_us(cpu)",
            "crate::sched::scheduler::CORE_QUEUES[cpu_id].lock()",
            "while (lapic_read(0x300) & (1 << 12)) != 0 {",
        ] {
            assert!(pin.contains(needle), "audit pin drifted: {needle}");
        }
        let s = read_anchor(SCHED);
        // F-SCHED-6 flip: drop(q) between push and send in the
        // audit's own window (asserted green on the live text).
        let f = s
            .find("fn unblock_thread_inner_pred")
            .expect("unblock fn drifted");
        let w = &s[f..s.len().min(f + 3_400)];
        let send = w.find("send_preemption_ipi").expect("ipi send drifted");
        let push = w
            .find("push_ready_back_inner(&mut q")
            .expect("push site drifted");
        assert!(
            w.find("drop(q);")
                .map(|d| d > push && d < send)
                .unwrap_or(false),
            "F-SCHED-6 flip did not land"
        );
        // F-SCHED-7/8 flips: the defected literals are gone.
        assert!(
            !s.contains("let elapsed = crate::arch::x86_64::last_oneshot_us(cpu)"),
            "F-SCHED-7 flip did not land"
        );
        assert!(
            !s.contains("let _ = PULL_REQUESTS[victim].enqueue(cpu_id);"),
            "F-SCHED-8 flip did not land"
        );
        // F-SCHED-5 flip: no blocking queue lock in the #NM
        // handler's file.
        let i = read_anchor(INTERRUPTS);
        assert!(
            !i.contains("crate::sched::scheduler::CORE_QUEUES[cpu_id].lock()"),
            "F-SCHED-5 flip did not land"
        );
        // F-SCHED-9 flip: guard precedes the kstack write.
        let e = s.find("fn execute_switch").expect("execute_switch drifted");
        let w = &s[e..s.len().min(e + 3_400)];
        let kstack = w
            .find("set_kernel_stack(pending.new_kernel_stack)")
            .expect("kstack write drifted");
        assert!(
            w.find("if cpu >= 4").map(|g| g < kstack).unwrap_or(false),
            "F-SCHED-9 flip did not land"
        );
    }

    /// The ledger rows keep the recorded state: each F-SCHED
    /// row names this lane and stays OPEN (the integrator
    /// flips the status cell at merge, so the live rows assert
    /// the pre-merge state). The lane doc dispositions each
    /// finding; the TRACK-U row carries branch + finding ids.
    #[test]
    fn fix_findings_verbatim() {
        let audit = read_anchor(AUDIT);
        for id in [
            "F-SCHED-4",
            "F-SCHED-5",
            "F-SCHED-6",
            "F-SCHED-7",
            "F-SCHED-8",
            "F-SCHED-9",
        ] {
            let row = audit
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} row missing"));
            assert!(row.contains("fix-w25-sched-smp"), "{id} row lost the lane");
            // Re-aim (integrator post-#775): the merge flipped the rows.
            assert!(row.contains("MERGED (PR #775)"), "{id} row lost the merge status");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "F-SCHED-4",
            "F-SCHED-5",
            "F-SCHED-6",
            "F-SCHED-7",
            "F-SCHED-8",
            "F-SCHED-9",
            "fix-w25-sched-smp",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-sched-smp |"))
            .unwrap_or_else(|| panic!("TRACK-U lost the lane row"));
        assert!(row.contains("fix/w25-sched-smp"), "row lost the branch");
        assert!(row.contains("F-SCHED-"), "row lost the findings");
    }

    /// kernel/src delta == exactly the four granted files
    /// (arch/x86_64/{idt,interrupts,smp}.rs + sched/scheduler.rs);
    /// nothing else under kernel/src moved.
    #[test]
    fn fix_scope_grant_confined() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let kern = diff_names(&["kernel/src"]);
        let expected: Vec<String> = PROD.iter().map(|s| s.to_string()).collect();
        assert_eq!(
            kern, expected,
            "kernel/src touched outside the sched/arch grant: {kern:?}"
        );
    }

    /// The declared file set inside the lane window: the four
    /// production sites + this pin + lib.rs + tracker + lane
    /// doc + findings ledger + .gitignore only -- sidecar +
    /// evidence land above LANE_HEAD by convention.
    #[test]
    fn fix_declared_files_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let all = diff_names(&["."]);
        let allowed = |p: &str| {
            p == SELF_RS
                || p == LIB_RS
                || p == TRACKER
                || p == LANE_DOC
                || p == AUDIT
                || p == ".gitignore"
                || PROD.contains(&p)
        };
        for p in &all {
            assert!(allowed(p), "undeclared lane file: {p}");
        }
    }

    /// lib.rs admits (sorted MODS + sorted ROWS + END decl with
    /// the successor_admits hatch), the TRACK-U END row, lane
    /// doc presence, and US-ASCII on every authored surface.
    #[test]
    fn fix_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-sched-smp |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = ledger
            .lines()
            .find(|l| l.starts_with("| w25-sched-smp |"))
            .unwrap_or("");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_w25_sched_smp;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_sched_smp;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_w25_sched_smp\""), "MODS admit");
        assert!(lib.contains("\"| w25-sched-smp |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_w25_pci_config" <
        // "r_fix_w25_sched_smp" < "r_fix_w25_sys2_atomicity".
        assert!(
            "r_fix_w25_pci_config" < "r_fix_w25_sched_smp"
                && "r_fix_w25_sched_smp" < "r_fix_w25_sys2_atomicity",
            "MODS seat unsorted"
        );
        // Sorted ROWS seat: "| w25-sched-idle |" <
        // "| w25-sched-smp |" < "| w25-scm-rights |".
        assert!(
            "| w25-sched-idle |" < "| w25-sched-smp |"
                && "| w25-sched-smp |" < "| w25-scm-rights |",
            "ROWS seat unsorted"
        );
        let mods_pos = lib.find("\"r_fix_w25_sched_smp\"").expect("MODS entry");
        assert!(
            lib.find("\"r_fix_w25_pci_config\"")
                .expect("pci_config MODS")
                < mods_pos
                && mods_pos
                    < lib
                        .find("\"r_fix_w25_vmexit_dispatch\"")
                        .expect("vmexit MODS"),
            "MODS seat is not between pci_config and vmexit_dispatch"
        );
        let rows_pos = lib.find("\"| w25-sched-smp |\"").expect("ROWS entry");
        assert!(
            lib.find("\"| w25-sched-idle |\"").expect("sched-idle ROWS") < rows_pos
                && rows_pos < lib.find("\"| w25-scm-rights |\"").expect("scm ROWS"),
            "ROWS seat is not between w25-sched-idle and w25-scm-rights"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("fix-w25-sched-smp"), "lane doc marker");
        for p in [SELF_RS, LANE_DOC] {
            assert_ascii(p);
        }
    }
}
