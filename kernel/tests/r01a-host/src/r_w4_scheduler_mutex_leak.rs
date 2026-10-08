//! Lane `w4-scheduler-mutex-leak` — closes KV-U-1, the debug-build boot
//! wedge root-caused by lane w3-linux-guest-r2
//! (`docs/tracku/W3_LINUX_GUEST_R2.md`): `start()` published
//! `SCHEDULER_ACTIVE` and armed the first ~1us LAPIC shot while holding
//! `CORE_QUEUES[0]` with interrupts still enabled — the only
//! `CORE_QUEUES` hold site in the scheduler that ran at IF=1
//! (`yield_now`, `block_current_inner`, `suspend`, `fastpath_switch`,
//! `execute_switch` callers all disable interrupts first). The armed
//! tick preempted mid-`lapic_write` inside `schedule_next_timer`;
//! every subsequent timer IRQ failed `try_lock`, re-armed via
//! `set_oneshot(10)`, and then ran the unconditional maintenance tail —
//! `rollback_expired_migrations` alone takes blocking `THREADS[i]` and
//! `CORE_QUEUES[source]` locks (in IRQ context, contended acquisitions
//! deadlock outright — the preempted holder can only release after the
//! IRQ returns — and even uncontended the scan exceeds the 10us re-arm
//! interval). gdb sampling on the wedged BSP showed the preempted frame
//! parked at `lapic_write+0xc3` under `schedule_next_timer+694` while
//! IRQs burned in `timer_tick -> set_oneshot(10)` /
//! `rollback_expired_migrations -> SpinMutex::lock` — `local_ticks`
//! stayed 0 (it only advances on the success path), `ready_count=3`,
//! userspace never dispatched. Live starvation of the lock holder, not
//! a forgotten `Drop`.
//!
//! The fix is discipline, not timing: (a) `start()`'s publish+arm is
//! IRQ-atomic via `disable_interrupts()`/`restore_interrupts` — the
//! lock is released before the armed tick can be delivered; (b) the
//! failed `try_lock` leg of `timer_tick` returns immediately after the
//! 10us re-arm so the ~30us maintenance tail runs only on ticks that
//! hold the queue — any brief IF=1 hold elsewhere is survivable inside
//! one re-arm window; (c) `arm_ipc_timeout` — the last arm-under-`q`
//! site outside an IRQ-atomic window (`push_timer_event` ->
//! `set_oneshot`) — is IRQ-atomic now too; every caller is a
//! `syscall/mod.rs` dispatch path at IF=0 per F-22-12, so the wrap
//! is inert-today hardening that closes the class unconditionally.
//! The arm-under-hold contract of `schedule_next_timer` /
//! `push_timer_event` is unchanged: programming the LAPIC under the
//! queue lock is correct once every caller's hold is IRQ-atomic, and
//! the +10us failed-tick re-arm is still exactly 10us — nothing was
//! widened and no storm was hidden.
//!
//! Evidence: debug `--userland-kv-smoke` run wedged pre-fix at
//! `[TIMER DEBUG] cpu=0 tick=3` (verbatim tail in the lane doc);
//! post-fix the same runner reaches `[LLM][KV] static kv cache smoke
//! passed` with dispatch at tick=1 (`[init] Initramfs loaded
//! successfully at ring 3!` prints between tick=1 and tick=2).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const LANE_DOC: &str = "docs/tracku/W4_SCHEDULER_MUTEX_LEAK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w4-scheduler-mutex-leak.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Slice a function body by signature needle -> the next item at
    /// or inside the signature's own indent — same convention the
    /// r_corr_w3_sharedframe_protect sibling carries (a bare next-line
    /// slicer over-runs `pub(crate) fn` successors).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src
            .find(sig)
            .unwrap_or_else(|| panic!("{sig} missing from scheduler.rs"));
        let tail = &src[start..];
        let line_start = src[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let indent = src[line_start..]
            .len()
            .saturating_sub(src[line_start..].trim_start().len());
        let end = tail[1..]
            .match_indices('\n')
            .filter_map(|(i, _)| {
                let line = tail[i + 2..].lines().next().unwrap_or("");
                let s = line.trim_start();
                let lead = line.len() - s.len();
                (lead <= indent
                    && !s.is_empty()
                    && (s.starts_with('}')
                        || s.starts_with('#')
                        || s.starts_with('/')
                        || s.starts_with("fn ")
                        || s.starts_with("pub")
                        || s.starts_with("impl")
                        || s.starts_with("mod ")
                        || s.starts_with("struct")
                        || s.starts_with("enum")
                        || s.starts_with("type ")
                        || s.starts_with("static")
                        || s.starts_with("trait")
                        || s.starts_with("use ")
                        || s.starts_with("const")
                        || s.starts_with("unsafe")))
                .then_some(i + 1)
            })
            .next()
            .unwrap_or(tail.len());
        &tail[..end]
    }

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// KV-U-1 (a): `start()`'s publish+arm is IRQ-atomic — interrupts
    /// disabled before `SCHEDULER_ACTIVE` is stored and before the
    /// `try_lock` -> `schedule_next_timer` arm, restored only after the
    /// guard is dropped.
    #[test]
    fn start_arm_is_irq_atomic() {
        let s = read_anchor(SCHED);
        let body = flat(fn_body(&s, "pub fn start()"));
        let dis = body
            .find("letirq_was_enabled=disable_interrupts();")
            .expect("start() lost the disable_interrupts window");
        let store = body
            .find("SCHEDULER_ACTIVE.store(true,Ordering::Release)")
            .expect("start() lost the SCHEDULER_ACTIVE publish");
        let lock = body
            .find("CORE_QUEUES[cpu].try_lock()")
            .expect("start() lost the queue try_lock");
        let arm = body
            .find("schedule_next_timer(&mutq)")
            .expect("start() lost the initial arm");
        let rst = body
            .rfind("restore_interrupts(irq_was_enabled);")
            .expect("start() lost the restore_interrupts");
        assert!(
            dis < store && store < lock && lock < arm && arm < rst,
            "publish+arm must sit inside the IRQ-atomic window: \
             disable < store < try_lock < schedule_next_timer < restore"
        );
        // The contended fallback arm (set_oneshot(1000)) is inside the
        // same window — the lock-free re-arm must not re-open the race.
        let fallback = body
            .find("TimerImpl::set_oneshot(1000)")
            .expect("start() lost the contended-path 1ms arm");
        assert!(
            fallback > lock && fallback < rst,
            "contended-path fallback arm escaped the IRQ-atomic window"
        );
        // The window opens AFTER the serial line (the print itself is
        // not part of the atomic contract).
        assert!(body.contains("preemptivemultitaskingactive"));
    }

    /// KV-U-1 (c): `arm_ipc_timeout` — the last arm-under-`q` site
    /// outside an IRQ-atomic window (`push_timer_event` ->
    /// `set_oneshot` fires inside the `CORE_QUEUES[cpu]` hold) —
    /// holds the queue IRQ-atomically. Every caller is a syscall
    /// dispatch path at IF=0 per F-22-12 — inert-today hardening.
    #[test]
    fn arm_ipc_timeout_hold_is_irq_atomic() {
        let s = read_anchor(SCHED);
        let body = flat(fn_body(&s, "pub fn arm_ipc_timeout("));
        let dis = body
            .find("letirq_was_enabled=disable_interrupts();")
            .expect("arm_ipc_timeout lost the disable_interrupts window");
        let lock = body
            .find("CORE_QUEUES[cpu].lock()")
            .expect("arm_ipc_timeout lost the queue lock");
        let push = body
            .find("push_timer_event(&mutq,TimerEvent{")
            .expect("arm_ipc_timeout lost the timer-event push");
        /* Re-aim (ipc-fase5): the LAPSED leg's THREADS/drop/restore
        precede the push — scope the armed path's holds to the LAST
        occurrences and pin the lapsed leg's holds inside the same
        IRQ-atomic window (equal-or-greater strength). */
        let ltcb = body
            .find("THREADS[idx].lock()")
            .expect("arm_ipc_timeout lost the lapsed-leg THREADS hold");
        let ldrop = body
            .find("drop(q);")
            .expect("arm_ipc_timeout lost the lapsed-leg drop(q)");
        let lrst = body
            .find("restore_interrupts(irq_was_enabled);")
            .expect("arm_ipc_timeout lost the lapsed-leg restore");
        assert!(
            lock < ltcb && ltcb < ldrop && ldrop < lrst && lrst < push,
            "the lapsed leg's holds sit inside the same IRQ-atomic window"
        );
        let tcb = body
            .rfind("THREADS[idx].lock()")
            .expect("arm_ipc_timeout lost the THREADS hold under `q`");
        let drop = body
            .rfind("drop(q);")
            .expect("arm_ipc_timeout lost the explicit drop(q)");
        let rst = body
            .rfind("restore_interrupts(irq_was_enabled);")
            .expect("arm_ipc_timeout lost the restore_interrupts");
        assert!(
            dis < lock && lock < push && push < tcb && tcb < drop && drop < rst,
            "the whole push+THREADS hold must sit inside the \
             IRQ-atomic window: disable < lock < push < tcb < drop < restore"
        );
        // Nothing after the restore can still hold `q`.
        assert!(
            !body[rst..].contains("CORE_QUEUES[cpu].lock()"),
            "arm_ipc_timeout re-locks the queue outside the window"
        );
    }

    /// KV-U-1 (b): a tick that failed `try_lock` costs O(us) — it
    /// re-arms and returns before the maintenance tail, so a preempted
    /// `CORE_QUEUES` holder always makes progress inside one 10us
    /// re-arm window.
    #[test]
    fn failed_tick_is_bounded() {
        let s = read_anchor(SCHED);
        let body = fn_body(&s, "pub fn timer_tick(_tick: u64)");
        let flat_body = flat(body);
        let rearm = flat_body
            .find("TimerImpl::set_oneshot(10);")
            .expect("failed tick lost the 10us re-arm");
        // The re-arm is followed by an unconditional return — the
        // maintenance tail is unreachable on this path.
        let tail = &flat_body[rearm..];
        assert!(
            tail.starts_with("TimerImpl::set_oneshot(10);//Tryagainverysoon(10us)")
                && tail.contains("return;}"),
            "failed tick no longer returns right after the re-arm"
        );
        let ret = tail.find("return;}").expect("no early return");
        // The expensive tail — purge bookkeeping, the O(MAX_THREADS)
        // rollback scan, and the dispatch attempt — all live below the
        // else-arm's `}`, i.e. after the early return's block close.
        let rollback = tail
            .find("rollback_expired_migrations(migration_epoch)")
            .expect("maintenance tail lost the rollback scan");
        assert!(
            rollback > ret,
            "rollback scan must run only on a tick that held the queue"
        );
        let dispatch = tail
            .find("execute_switch(pending)")
            .expect("maintenance tail lost the dispatch attempt");
        assert!(
            dispatch > ret,
            "execute_switch must run only on a tick that held the queue"
        );
        // local_ticks advances on the success path only — it is the
        // honest monotone signal the wedge starved at 0.
        assert!(
            flat_body.contains("q.local_ticks+=elapsed;"),
            "timer_tick lost the local_ticks accounting"
        );
        // The deferred sweep keeps its cadence on the next successful
        // tick — the early return does not retire it.
        assert!(
            tail[ret..].contains("rollback_expired_migrations(migration_epoch)"),
            "maintenance tail retired instead of deferred"
        );
    }

    /// The arm-under-hold contract is honest and unchanged: the fix
    /// moved the lock DISCIPLINE, not the arm. `schedule_next_timer`
    /// still takes the caller's guard, still stamps
    /// `last_programmed_delay`, still programs the LAPIC inside the
    /// hold — a caller that is not IRQ-atomic is the bug class, not
    /// this callee.
    #[test]
    fn arm_under_hold_contract_unchanged() {
        let s = read_anchor(SCHED);
        let body = flat(fn_body(&s, "fn schedule_next_timer("));
        assert!(
            fn_body(&s, "fn schedule_next_timer(").contains("q: &mut CoreQueue")
                || body.contains("q:&mutCoreQueue"),
            "schedule_next_timer signature changed — the arm-under-hold \
             contract must stay explicit"
        );
        let stamp = body
            .find("q.last_programmed_delay=delay;")
            .expect("schedule_next_timer lost the delay stamp");
        let arm = body
            .find("TimerImpl::set_oneshot(delay)")
            .expect("schedule_next_timer lost the LAPIC arm");
        assert!(
            stamp < arm,
            "the delay stamp must be visible to the IRQ before the arm \
             is programmed"
        );
        // No detour: the callee must not defer the arm to an unlocked
        // or asynchronous path (that would hide, not fix, the defect).
        for bad in ["defer", "workqueue", "spawn(", "queue_arm", "Async"] {
            assert!(
                !body.contains(bad),
                "schedule_next_timer grew a deferred-arm path ({bad})"
            );
        }
        // The failed-tick re-arm interval is still 10us — not widened.
        let tick = flat(fn_body(&s, "pub fn timer_tick(_tick: u64)"));
        assert!(
            tick.contains("TimerImpl::set_oneshot(10);"),
            "re-arm interval widened — timing was not the fix"
        );
    }

    /// Every lock-held arm site in scheduler.rs runs IRQ-atomic or
    /// in IRQ context — the KV-U-1 census, scoped to this file's
    /// call sites. `set_oneshot` / `schedule_next_timer` /
    /// `push_timer_event` call sites are covered by: the timer IRQ
    /// path (`timer_tick` itself runs at IF=0), the callee's own
    /// window, an explicit `disable_interrupts` window, or a caller
    /// that is already IRQ-atomic (`execute_switch` — all five call
    /// sites hold a disabled-interrupt region or run in IRQ
    /// context). Outside this file's count (the kernel-wide
    /// residual): sched/mod.rs's three `test_ipc_timeout_stale_event`
    /// `push_timer_event`-under-lock sites — benign: pre-`start()`,
    /// `SCHEDULER_ACTIVE`-gated, drained under the same hold.
    #[test]
    fn arm_sites_all_irq_atomic_or_irq_context() {
        let s = read_anchor(SCHED);
        // Call-site census (excludes the fn definitions).
        let oneshots = s.matches("TimerImpl::set_oneshot(").count();
        let snt = s
            .match_indices("schedule_next_timer(")
            .filter(|(i, _)| !s[..*i].lines().last().unwrap_or("").contains("fn "))
            .count();
        let pte = s
            .match_indices("push_timer_event(")
            .filter(|(i, _)| !s[..*i].lines().last().unwrap_or("").contains("fn "))
            .count();
        assert_eq!(oneshots, 4, "set_oneshot call-site census drifted");
        assert_eq!(snt, 3, "schedule_next_timer call-site census drifted");
        assert_eq!(pte, 1, "push_timer_event call-site census drifted");
        // disable/restore pairs stay balanced 1:1.
        let dis = s.matches("disable_interrupts()").count()
            - s.matches("fn disable_interrupts()").count();
        let rst =
            s.matches("restore_interrupts(").count() - s.matches("fn restore_interrupts(").count();
        /* Re-aim (ipc-fase5): the LAPSED leg's early return carries
        its own restore under the same disable — restores now
        outnumber disables exactly by multi-exit window legs. */
        assert!(
            rst >= dis,
            "every IRQ-atomic window must reach a restore on every path"
        );
        assert!(dis >= 7, "IRQ-atomic window census drifted low");
        // The unconditional `without_interrupts` IPC-opener precedent
        // is still intact.
        assert!(
            s.contains("crate::arch::x86_64::interrupts::without_interrupts("),
            "without_interrupts precedent lost"
        );
        // execute_switch's own lock+arm region is transitively covered:
        // its call sites are timer_tick (IRQ), yield_now,
        // block_current_inner, suspend, fastpath_switch — all under
        // disabled-interrupt windows.
        for sig in [
            "pub fn yield_now()",
            "fn block_current_inner(",
            "pub fn suspend_thread(",
            "fn fastpath_switch(",
        ] {
            assert!(
                s.contains(sig),
                "execute_switch caller {sig} missing — audit its IRQ state"
            );
        }
        let es = fn_body(&s, "fn execute_switch(");
        assert!(
            es.contains("CORE_QUEUES[cpu].lock()") && es.contains("schedule_next_timer(&mut q)"),
            "execute_switch lost its own queue-hold arm region"
        );
    }

    /// Post-fix behavior pins: the lane doc carries the verbatim serial
    /// tails — pre-fix silence at tick=3, post-fix dispatch reaching
    /// the userland kv-smoke pass marker.
    #[test]
    fn postfix_evidence_is_verbatim() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "KV-U-1",
            "[TIMER DEBUG] cpu=0 tick=3",
            "[SCHED] Scheduler started",
            "[init] Initramfs loaded successfully at ring 3!",
            "[LLM][KV] static kv cache smoke passed",
            "lapic_write",
            "local_ticks",
            "rollback_expired_migrations",
            "CORE_QUEUES",
        ] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        // Honest bounds: the doc must state what the fix does NOT
        // prove (release/TCG timing, SMP breadth).
        for needle in ["honest", "bound"] {
            assert!(
                doc.contains(needle),
                "lane doc lost the honest-bounds note ({needle})"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row, lib admissions, END decl,
    /// central recount cell, sidecar, and the live row census.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let own_row = ledger
            .lines()
            .filter(|line| line.starts_with("| w4-scheduler-mutex-leak |"))
            .last()
            .expect("own TRACKER row missing");
        assert!(
            own_row.contains("feat/w4-scheduler-mutex-leak")
                && own_row.contains("KV-U-1")
                && own_row.contains("r_w4_scheduler_mutex_leak.rs")
                && own_row.contains("W4_SCHEDULER_MUTEX_LEAK.md")
                && own_row.contains("w4-scheduler-mutex-leak.cmd.txt"),
            "own TRACKER row is missing a required cell"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_w4_scheduler_mutex_leak\","));
        assert!(lib.contains("\"| w4-scheduler-mutex-leak |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_w4_scheduler_mutex_leak;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits("pub mod r_w4_scheduler_mutex_leak;"));
        assert!(successor_admits("| w4-scheduler-mutex-leak |"));
        // Central recount cell re-based on this head (+37 kernel/src
        // LoC, all in sched/scheduler.rs).
        assert!(
            lib.contains("\"recount:kernel_loc\" => \"161_421\", /* Re-aim (sweep-w16-census): kernel/src recount 161_249 -> 161_421 at sweep tip; 248 files / 645 unsafe / 141 asm */" /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */),
            "central recount cell not re-based to this head"
        );
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w4-scheduler-mutex-leak", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (merge-w5-sharedframe-uc-iomem): +3 uc-iomem END rows */ /* Re-aim (merge-w4-sharedframe-1gib): +3 1gib END rows */ /* Re-aim (merge-w4-scheduler-mutex-leak): merged-tip census */ /* Re-aim (w4-scheduler-mutex-leak): +1 END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_w4_scheduler_mutex_leak::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
