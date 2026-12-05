//! F-12 (PLAN-PHASE28 28.3): the push-side LAPIC-oneshot re-arm
//! decision for a per-core `timer_queue`.
//!
//! `schedule_next_timer` is the only other writer of the oneshot and it
//! runs on scheduler passes (timer tick, execute_switch, start). A
//! `timer_queue` push that lands while the hardware is masked — or that
//! installs a head earlier than the armed instant — must re-program the
//! timer under the push's own queue lock: no scheduler pass is
//! guaranteed before this CPU halts, and a stranded head deadline can
//! never lapse (the armed-IPC-deadline freeze; `SVC_PACER_TCB` existed
//! solely to keep the pipeline warm). These are the pure decisions
//! behind `push_timer_event`, kept dependency-free so the host suite
//! (`r28_3`) pins the exact production logic.

/// The local-tick instant the oneshot is armed for, or `None` when the
/// hardware is masked: `set_oneshot(0)` masks the LVT and zeroes the
/// initial count, and `last_programmed_delay` records the last value
/// programmed — `0` only ever means "disarmed".
pub const fn armed_point(local_ticks: u64, last_programmed_delay: u64) -> Option<u64> {
    match last_programmed_delay {
        0 => None,
        delay => Some(local_ticks.saturating_add(delay)),
    }
}

/// True when a queue head of `head_deadline` is not yet covered by the
/// armed oneshot — the timer is masked or programmed for a strictly
/// later instant. A head equal to the armed instant is already covered:
/// the pending IRQ fires at that deadline and the tick re-arms.
pub const fn head_needs_oneshot(
    head_deadline: u64,
    local_ticks: u64,
    last_programmed_delay: u64,
) -> bool {
    match armed_point(local_ticks, last_programmed_delay) {
        None => true,
        Some(point) => head_deadline < point,
    }
}

/// The oneshot delay for a head `head_deadline`: already-expired heads
/// get 1µs so the drain runs on the very next tick (matching
/// `schedule_next_timer`'s expired-head clamp).
pub const fn head_delay(head_deadline: u64, local_ticks: u64) -> u64 {
    let delay = head_deadline.saturating_sub(local_ticks);
    if delay == 0 { 1 } else { delay }
}

/// IPC Fase 5 — the BSP idle heartbeat (µs). When a BSP scheduler pass
/// has nothing to pace (`delay == 0`), `schedule_next_timer` arms this
/// interval instead of masking the LAPIC, so the published scheduler
/// clock (`TelemetryData.sched_now_us`, the BSP `local_ticks` face)
/// keeps tracking real time while the machine is quiet. Non-BSP cores
/// keep the mask — their clocks are never published.
pub const IDLE_CLOCK_HEARTBEAT_US: u64 = 1_000;

/// IPC Fase 5 — convert an ABI deadline to a remaining budget.
///
/// R15 carries an absolute instant in µs on the published scheduler
/// clock (`sched_now_us`); the per-core `timer_queue` lives in the
/// owning core's `local_ticks` domain, so the arm subtracts the
/// published instant first and the per-core epoch never enters the
/// wire (rates are equal: every core programs µs through the shared
/// `LAPIC_TICKS_10MS`). `None` = the deadline has already lapsed —
/// the caller resolves it as an immediate `SYS_ERR_IPC_TIMEOUT`
/// without queueing a wait.
pub const fn deadline_remaining(deadline_us: u64, now_us: u64) -> Option<u64> {
    let remaining = deadline_us.saturating_sub(now_us);
    if remaining == 0 {
        None
    } else {
        Some(remaining)
    }
}
