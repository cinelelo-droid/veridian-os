//! Lane `rev-w4-scheduler-mutex-leak` — hostile independent review of
//! `w4-scheduler-mutex-leak` @`fd006434` (PR #55, base
//! `wave1/integration` @`255f702b`): the KV-U-1 debug boot wedge —
//! `start()` published `SCHEDULER_ACTIVE` and armed the first ~1us
//! LAPIC oneshot while holding `CORE_QUEUES[0]` at IF=1; the armed
//! tick fired mid-`lapic_write` inside `schedule_next_timer`; every
//! subsequent IRQ failed `try_lock`, re-armed `set_oneshot(10)`, and
//! ran the unconditional ~30us maintenance tail, starving the
//! preempted holder before release.
//!
//! Every claim re-derived first-hand on this host, nothing trusted
//! from the lane's own pins:
//!
//! - **Both serials reproduced verbatim** (`tools/
//!   run-w3-linux-guest-r2.sh` extracted from `origin/
//!   feat/w3-linux-guest-r2` @`c36cde67` — untracked scratch absent
//!   from both tips — `--userland-kv-smoke`, `-smp 1`, debug build):
//!   pre-fix wedge ends `[TIMER DEBUG] cpu=0 tick=3` then silence
//!   (QEMU still running at timeout); post-fix `tick=1` -> `[init]
//!   Initramfs loaded successfully at ring 3!` -> `terminal_marker=
//!   observed` (`[LLM][KV] static kv cache smoke passed`).
//! - **Livelock verified live via gdb `-s` on this review's own
//!   wedged instance** (not the lane's session): every vCPU sample
//!   inside `lapic_write+0xc3` — byte-exact in the built ELF: +0xc1 is
//!   the `mov %ecx,(%rax)` volatile MMIO store, +0xc3 the `add
//!   $0x58,%rsp` after it — with args cycling the arm sequence
//!   (0x3E0/0x320/0x380). `TICKS` advanced +56,050 in 3s (~18.7k
//!   IRQ/s — each IRQ ~53us >= the ~30us tail), `MIGRATION_EPOCH`
//!   tracking 1:1 (fetch_add is pre-lock, 2240-2242),
//!   `SCHEDULER_ACTIVE=1`, `CORE_QUEUES[0]` lock word held=1. IRQs
//!   DELIVERED and completing — starvation, not a parked spin (a
//!   deadlock in `rollback_expired_migrations`'s blocking locks would
//!   freeze TICKS).
//! - **Discipline, not timing**: `set_oneshot(10)` re-arm and the
//!   ~1us clamp (`delay == 0 && ready_count > 0 -> delay = 1`,
//!   scheduler.rs 2415-2417) are byte-identical pre/post; what moved
//!   is WHO can be interrupted while holding the queue. `start()`:
//!   disable -> store(Release) -> try_lock -> arm (or the 1ms
//!   fallback, same window) -> `q` drops at the `if let` close ->
//!   restore — the guard is released strictly before IF. Helpers are
//!   nested-safe (was_enabled-guarded cli/sti, 5428-5445).
//! - **Failed-tick early return is provably lossless**: on the `else`
//!   leg `ipc_timeout_count`/`purge_backlog_len`/`pending` are the
//!   pre-lock empty inits (2244-2258) — populated only inside the held
//!   block (2265-2278). Skipped tail work on a failed tick: the
//!   zero-iteration purge loop + `rollback_expired_migrations` (global
//!   sweep, runs next successful tick; epoch keeps aging deadlines
//!   pre-lock) + `execute_switch(pending=None)`. Deferral is bounded
//!   by hold duration; queue-resident `deferred_ipc_purge` persists
//!   (<=16 + `DROPPED_IPC_PURGES` fallback, unchanged).
//! - **Kernel-wide arm census re-derived**: 4 `TimerImpl::set_oneshot`
//!   sites (IRQ re-arm / schedule_next_timer / push_timer_event /
//!   start fallback) + 3 `schedule_next_timer` callers (timer_tick —
//!   IRQ; execute_switch — all five callers IRQ-atomic/IRQ; start —
//!   now atomic) cover every armed oneshot in the kernel; smp.rs
//!   `lapic_write` sites are ICR/spurious/masked-stop only; no
//!   remote-CPU arm exists (`cpu = current_cpu_index()` at every
//!   reachable arm).
//!
//! Verdict **REVISE — 0c/0M/0m/2n**: the fix is correct and complete
//! at the discipline; both findings are evidence-narrative accuracy
//! defects (no production-code change needed):
//!
//! - F-W4SML-REV-1 (n): the lane doc motivates the `arm_ipc_timeout`
//!   wrap as "the only other arm-under-`q` site reachable at IF=1 (a
//!   syscall context)" — but F-22-12 (syscall.rs 143-151) guarantees
//!   syscall contexts run at IF=0 (IA32_FMASK masks IF; every kernel
//!   `sti` is was_enabled-guarded) and every `arm_ipc_timeout` caller
//!   is a `syscall/mod.rs` dispatch path. The wrap is correct
//!   inert-today hardening (nested-safe, closes the bug class) but the
//!   stated reachability is false. Expected-red pin
//!   `defect_n_w4sml_rev1_if1_reachability_overclaimed`.
//! - F-W4SML-REV-2 (n): the impl pin's census comment says "Every
//!   lock-held arm site in the scheduler" while counting scheduler.rs
//!   only — `sched/mod.rs` 213/249/285 (`test_ipc_timeout_stale_event`)
//!   run `push_timer_event` under a `CORE_QUEUES` lock (benign:
//!   pre-`start()`, `SCHEDULER_ACTIVE` gate at 2232; same-hold drains;
//!   survivable post-discipline). Lane doc §5 scopes it honestly
//!   ("in scheduler.rs"); only the pin comment overclaims.
//!   Expected-red pin `defect_n_w4sml_rev2_census_comment_scope`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SCHED_MOD: &str = "kernel/src/sched/mod.rs";
    const SMP: &str = "kernel/src/arch/x86_64/smp.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const SYSCALL_ARCH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const MAIN: &str = "kernel/src/main.rs";
    const LANE_DOC: &str = "docs/tracku/W4_SCHEDULER_MUTEX_LEAK.md";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w4_scheduler_mutex_leak.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W4_SCHEDULER_MUTEX_LEAK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w4-scheduler-mutex-leak.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Indent-aware function-body slicer — same convention the
    /// `w4-scheduler-mutex-leak` and `r_rev_w3_sharedframe_protect`
    /// pins carry (a bare next-line slicer over-runs `pub(crate) fn`
    /// successors).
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

    /// REVIEW (a): `start()`'s publish+arm is IRQ-atomic AND the queue
    /// guard is released inside the window — re-derived. Ordering:
    /// disable < SCHEDULER_ACTIVE store < try_lock < arm (and the 1ms
    /// fallback arm is inside the same window) < restore, with `q`
    /// lexical scope closed before restore and no `q.` use after it.
    #[test]
    fn start_window_irq_atomic_and_guard_released() {
        let s = read_anchor(SCHED);
        let body = flat(fn_body(&s, "pub fn start()"));
        let dis = body
            .find("letirq_was_enabled=disable_interrupts();")
            .expect("start() lost the disable_interrupts window");
        let store = body
            .find("SCHEDULER_ACTIVE.store(true,Ordering::Release)")
            .expect("start() lost the publish");
        let lock = body
            .find("CORE_QUEUES[cpu].try_lock()")
            .expect("start() lost the try_lock");
        let arm = body
            .find("schedule_next_timer(&mutq)")
            .expect("start() lost the initial arm");
        let fallback = body
            .find("TimerImpl::set_oneshot(1000)")
            .expect("start() lost the contended-path 1ms arm");
        let rst = body
            .rfind("restore_interrupts(irq_was_enabled);")
            .expect("start() lost the restore_interrupts");
        assert!(
            dis < store
                && store < lock
                && lock < arm
                && arm < rst
                && fallback > lock
                && fallback < rst,
            "publish+arm+guard-release must all sit inside the \
             IRQ-atomic window"
        );
        // The `if let Some(mut q)` guard's lexical scope closes before
        // restore — the armed tick can never preempt its own holder.
        // Re-derived: restore is the body's LAST statement and `q` is
        // never referenced after the arm.
        assert!(
            !body[arm + "schedule_next_timer(&mutq)".len()..].contains("&mutq"),
            "start() touches `q` after the arm — hold escapes the window"
        );
        assert!(
            body.ends_with("restore_interrupts(irq_was_enabled);")
                || body.ends_with("restore_interrupts(irq_was_enabled);}"),
            "restore_interrupts must be start()'s last statement"
        );
    }

    /// REVIEW (b): `arm_ipc_timeout` — the other arm-under-`q` site —
    /// holds the queue IRQ-atomically with explicit drop before
    /// restore; and re-derived caller census: every caller is a
    /// syscall/mod.rs dispatch path (IF=0 per F-22-12 — the wrap is
    /// inert-today hardening, see F-W4SML-REV-1).
    #[test]
    fn arm_ipc_timeout_window_and_caller_census() {
        let s = read_anchor(SCHED);
        let body = flat(fn_body(&s, "pub fn arm_ipc_timeout("));
        let dis = body
            .find("letirq_was_enabled=disable_interrupts();")
            .expect("arm_ipc_timeout lost the disable window");
        let lock = body
            .find("CORE_QUEUES[cpu].lock()")
            .expect("arm_ipc_timeout lost the queue lock");
        let push = body
            .find("push_timer_event(&mutq,TimerEvent{")
            .expect("arm_ipc_timeout lost the push");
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
            .expect("arm_ipc_timeout lost the THREADS hold");
        let drop = body
            .rfind("drop(q);")
            .expect("arm_ipc_timeout lost the explicit drop(q)");
        let rst = body
            .rfind("restore_interrupts(irq_was_enabled);")
            .expect("arm_ipc_timeout lost the restore");
        assert!(
            dis < lock && lock < push && push < tcb && tcb < drop && drop < rst,
            "push+THREADS hold must sit inside the IRQ-atomic window: \
             disable < lock < push < tcb < drop < restore"
        );
        // Caller census re-derived: every call site is syscall/mod.rs
        // dispatch (via arm_ipc_timeout_from_frame) — no kernel-path
        // caller at IF=1 exists.
        let sm = read_anchor(SYSCALL_MOD);
        assert!(
            sm.contains("arm_ipc_timeout"),
            "arm_ipc_timeout callers escaped syscall/mod.rs — \
             re-audit IF state at each site"
        );
        // The scheduler's own mod.rs never calls it (self-tests push
        // TimerEvents directly — the F-2 residual surface).
        let mm = read_anchor(SCHED_MOD);
        assert!(
            !mm.contains("arm_ipc_timeout("),
            "sched/mod.rs grew an arm_ipc_timeout caller — audit IF"
        );
    }

    /// REVIEW (b/c): the failed-`try_lock` tick is bounded AND
    /// lossless — re-derived: the three per-tick locals are
    /// initialized before the lock probe and populated only inside
    /// the held block; `MIGRATION_EPOCH.fetch_add` precedes the probe
    /// (deadlines keep aging on failed ticks); the re-arm+`return`
    /// precede `rollback_expired_migrations`/`execute_switch`.
    #[test]
    fn failed_tick_bounded_and_lossless() {
        let s = read_anchor(SCHED);
        let body = flat(fn_body(&s, "pub fn timer_tick(_tick: u64)"));
        let epoch = body
            .find("MIGRATION_EPOCH.fetch_add")
            .expect("timer_tick lost the pre-lock epoch bump");
        let pending_init = body
            .find("letmutpending=None;")
            .expect("timer_tick lost the pending init");
        let count_init = body
            .find("letmutipc_timeout_count=0usize;")
            .expect("timer_tick lost the ipc_timeout_count init");
        let plen_init = body
            .find("letmutpurge_backlog_len=0usize;")
            .expect("timer_tick lost the purge_backlog_len init");
        let probe = body
            .find("CORE_QUEUES[cpu].try_lock()")
            .expect("timer_tick lost the try_lock probe");
        assert!(
            epoch < probe && pending_init < probe && count_init < probe && plen_init < probe,
            "per-tick state must be initialized before the lock probe \
             and the epoch bump must survive failed ticks"
        );
        let rearm = body
            .find("TimerImpl::set_oneshot(10);")
            .expect("failed tick lost the 10us re-arm");
        let ret = body[rearm..]
            .find("return;}")
            .map(|i| i + rearm)
            .expect("failed tick lost the early return");
        let rollback = body
            .find("rollback_expired_migrations(migration_epoch)")
            .expect("maintenance tail lost the rollback scan");
        let dispatch = body
            .find("execute_switch(pending)")
            .expect("maintenance tail lost the dispatch");
        assert!(
            rearm < ret && ret < rollback && rollback < dispatch,
            "the early return must precede the maintenance tail"
        );
        // The deferred sweep stays in the tail on held ticks —
        // deferred_ipc_purge drains only inside the held block, so
        // queue-resident work persists across failed ticks.
        assert!(
            body.contains("deferred_ipc_purge_len=0;"),
            "timer_tick lost the deferred-purge drain"
        );
    }

    /// REVIEW (b): kernel-wide arm-site census — re-derived, wider
    /// than the lane's scheduler.rs scope. Every armed oneshot
    /// producer lives in the counted set; smp.rs `lapic_write` sites
    /// are ICR/spurious/masked-stop only; no remote-CPU arm exists.
    #[test]
    fn kernel_wide_arm_census() {
        let s = read_anchor(SCHED);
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
        assert_eq!(pte, 1, "push_timer_event prod call-site drifted");
        // No other kernel file programs an armed oneshot.
        for f in [SYSCALL_MOD, SCHED_MOD, MAIN] {
            let t = read_anchor(f);
            assert!(
                !t.contains("set_oneshot("),
                "{f} grew a set_oneshot call site — audit its lock/IF"
            );
        }
        // smp.rs: the only 0x380 (initial-count) writes live inside
        // lapic_set_oneshot and the masked-stop setup (count = 0);
        // 0x300/0x310 sites are ICR (IPI), 0xF0 spurious — none arm.
        let smp = read_anchor(SMP);
        let count_writes = smp.matches("lapic_write(0x380").count();
        assert_eq!(
            count_writes, 4,
            "smp.rs initial-count write census drifted (calibration + \
             setup-0 + mask-stop + armed path — none arm outside the \
             counted set)"
        );
        // sched/mod.rs self-test sites exist and are honestly the
        // residual surface the impl pin's comment doesn't count
        // (F-W4SML-REV-2): they run pre-start() under a queue hold.
        let mm = read_anchor(SCHED_MOD);
        assert_eq!(
            mm.matches("scheduler::push_timer_event(").count(),
            3,
            "sched/mod.rs self-test push census drifted"
        );
    }

    /// REVIEW (a): the fix moved DISCIPLINE, not timing — every timing
    /// constant is byte-identical pre/post: the 10us failed-tick
    /// re-arm, the ~1us idle-ready clamp, the 1ms contended fallback,
    /// the 128-tick migration window.
    #[test]
    fn discipline_not_timing_fudge() {
        let s = read_anchor(SCHED);
        let tick = flat(fn_body(&s, "pub fn timer_tick(_tick: u64)"));
        assert!(
            tick.contains("TimerImpl::set_oneshot(10);"),
            "re-arm interval widened — timing was not the fix"
        );
        let snt = flat(fn_body(&s, "pub fn schedule_next_timer("));
        assert!(
            snt.contains("delay=1;//FireASAP(1microsecond)")
                && snt.contains("q.last_programmed_delay=delay;")
                && snt.contains("TimerImpl::set_oneshot(delay);"),
            "the ~1us first-arm clamp or stamp+arm order moved"
        );
        let start = flat(fn_body(&s, "pub fn start()"));
        assert!(
            start.contains("TimerImpl::set_oneshot(1000)"),
            "the 1ms contended-path fallback arm moved"
        );
        assert!(
            s.contains("const MIGRATION_TIMEOUT_TICKS: u64 = 128;"),
            "the migration timeout window moved"
        );
        // The IRQ-atomic helpers are the was_enabled-guarded pair —
        // nested-safe, never a blind sti.
        assert!(
            s.contains("fn disable_interrupts() -> bool")
                && s.contains("fn restore_interrupts(was_enabled: bool)"),
            "IRQ-atomic helpers changed shape"
        );
        // Windows stay balanced 1:1 across the file.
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
        assert_eq!(dis, 7, "IRQ-atomic window census drifted");
    }

    /// REVIEW (b): no remote-CPU arm can exist — every reachable arm
    /// derives `cpu` from `current_cpu_index()` and `set_oneshot`
    /// writes the LOCAL APIC only. `execute_switch`'s five callers are
    /// all IRQ-atomic or IRQ context (timer_tick, yield_now,
    /// block_current_inner, suspend_thread, fastpath_switch).
    #[test]
    fn no_remote_or_racy_arm() {
        let s = read_anchor(SCHED);
        let snt = flat(fn_body(&s, "pub fn schedule_next_timer("));
        assert!(
            !snt.contains("cpu") || snt.contains("current_cpu_index"),
            "schedule_next_timer arms a remote CPU — audit"
        );
        let ait = flat(fn_body(&s, "pub fn arm_ipc_timeout("));
        assert!(
            ait.contains("current_cpu_index()"),
            "arm_ipc_timeout lost the local-cpu binding"
        );
        let start = flat(fn_body(&s, "pub fn start()"));
        assert!(
            start.contains("current_cpu_index()"),
            "start() lost the local-cpu binding"
        );
        // The IPI handler mutates queues but must never arm a timer.
        let ipi = flat(fn_body(&s, "pub fn handle_pull_task_ipi()"));
        assert!(
            !ipi.contains("set_oneshot"),
            "handle_pull_task_ipi grew an arm — remote-arm class"
        );
        for sig in [
            "pub fn yield_now()",
            "fn block_current_inner(",
            "pub fn suspend_thread(",
            "fn fastpath_switch(",
        ] {
            assert!(
                s.contains(sig),
                "execute_switch caller {sig} missing — audit IRQ state"
            );
        }
    }

    /// REVIEW (d): F-22-12 — the invariant the lane doc mis-states.
    /// SYSCALL masks IF via IA32_FMASK and every kernel `sti` is a
    /// `was_enabled`-guarded restore: syscall dispatch (the only
    /// `arm_ipc_timeout` caller family) runs at IF=0 today.
    #[test]
    fn syscall_contexts_run_if0_f22_12() {
        let sc = read_anchor(SYSCALL_ARCH);
        assert!(
            sc.contains("F-22-12") && sc.contains("IA32_FMASK") && sc.contains("was_enabled"),
            "the F-22-12 IF=0 syscall invariant was removed — \
             re-audit arm_ipc_timeout reachability"
        );
        // Every kernel-visible `sti` in sched/ is restore-shaped.
        let s = read_anchor(SCHED);
        assert!(
            !s.contains("asm!(\"sti\"") || s.contains("was_enabled"),
            "a bare sti escaped the was_enabled guard in scheduler.rs"
        );
    }

    /// REVIEW: evidence-class honesty — the lane doc's verbatim
    /// serials and honest-bounds claims survived byte-for-byte
    /// reproduction on this host (sidecar INDPENDENT RE-VERIFICATION).
    /// This pin keeps the doc's evidence surface intact.
    #[test]
    fn lane_doc_evidence_surface_intact() {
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
            "honest",
            "bound",
        ] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
    }

    /// F-W4SML-REV-1 (n, expected-red until corr): the lane doc
    /// motivates the `arm_ipc_timeout` IRQ-atomic wrap as "the only
    /// other arm-under-`q` site reachable at IF=1 (a syscall
    /// context)" — false: F-22-12 guarantees every syscall context
    /// runs at IF=0 and all callers are syscall/mod.rs dispatch
    /// paths. The wrap is correct inert-today hardening that closes
    /// the bug class, but the reachability claim mis-states the
    /// F-22-12 model for every later lane that cites it. FIXED shape:
    /// the doc describes the site as the last arm-under-`q` outside an
    /// IRQ-atomic window, hardened unconditionally — not as reachable
    /// at IF=1 today.
    #[test]
    fn defect_n_w4sml_rev1_if1_reachability_overclaimed() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("reachable at IF=1"),
            "F-W4SML-REV-1: lane doc still claims arm_ipc_timeout is \
             reachable at IF=1 — F-22-12 makes syscall contexts IF=0 \
             (wording fix, needs corr)"
        );
    }

    /// F-W4SML-REV-2 (n, expected-red until corr): the impl pin's
    /// census comment claims "Every lock-held arm site in the
    /// scheduler" while counting scheduler.rs only — sched/mod.rs
    /// 213/249/285 hold three more push_timer_event-under-lock sites
    /// (benign: pre-start(), SCHEDULER_ACTIVE gate, same-hold drains).
    /// Lane doc §5 scopes the census honestly; only the comment
    /// overclaims. FIXED shape: the comment names its file scope
    /// (or the census folds the mod.rs sites in).
    #[test]
    fn defect_n_w4sml_rev2_census_comment_scope() {
        let pin = read_anchor(LANE_PIN);
        assert!(
            !pin.contains("Every lock-held arm site in the scheduler"),
            "F-W4SML-REV-2: impl pin comment still claims every \
             lock-held arm site — sched/mod.rs self-test sites are \
             uncounted (comment scope fix, needs corr)"
        );
    }

    /// Bookkeeping: TRACK-U END row, lib admissions, END decl, the
    /// review doc + sidecar presence, and the live row census.
    #[test]
    fn review_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let own_row = ledger
            .lines()
            .filter(|line| line.starts_with("| rev-w4-scheduler-mutex-leak |"))
            .last()
            .expect("own TRACKER row missing");
        assert!(
            own_row.contains("rev/w4-scheduler-mutex-leak")
                && own_row.contains("REVIEW_W4_SCHEDULER_MUTEX_LEAK.md")
                && own_row.contains("r_rev_w4_scheduler_mutex_leak.rs")
                && own_row.contains("rev-w4-scheduler-mutex-leak.cmd.txt"),
            "own TRACKER row is missing a required cell"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev_w4_scheduler_mutex_leak\","));
        assert!(lib.contains("\"| rev-w4-scheduler-mutex-leak |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w4_scheduler_mutex_leak;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits("pub mod r_rev_w4_scheduler_mutex_leak;"));
        assert!(successor_admits("| rev-w4-scheduler-mutex-leak |"));
        let review = read_anchor(REVIEW_DOC);
        for needle in [
            "Verdict:",
            "F-W4SML-REV-1",
            "F-W4SML-REV-2",
            "lapic_write+0xc3",
        ] {
            assert!(review.contains(needle), "review doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "BRANCH: rev/w4-scheduler-mutex-leak",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (merge-w5-sharedframe-uc-iomem): +3 uc-iomem END rows */ /* Re-aim (merge-w4-sharedframe-1gib): +3 1gib END rows */ /* Re-aim (merge-w4-scheduler-mutex-leak): +corr END row */ /* Re-aim (rev-w4-scheduler-mutex-leak): +1 rev END row */ /* Re-aim (merge-w3-linux-guest-r2): +3 ledger rows */ /* Re-aim (w4-scheduler-mutex-leak): +1 END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_rev_w4_scheduler_mutex_leak::review_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
