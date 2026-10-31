//! # LANE-09 live timer-queue exhaustion probe
//!
//! Feature `lane09-timer-queue-probe` (default OFF — production builds
//! carry no probe code). QEMU gate:
//!   tools/ci-boot-smoke.ps1 -Markers lane09-timer-queue `
//!       -KernelFeatures lane09-timer-queue-probe
//!
//! The kernel has no `alloc` heap — every runtime structure is a
//! fixed-capacity `heapless` collection or a static array. The per-core
//! `timer_queue` (`heapless::BinaryHeap`, `MAX_TIMERS` = 256) is the
//! scheduler's bounded deadline book and the closest analogue of a heap
//! allocation: a full queue used to make `arm_ipc_timeout` silently arm
//! nothing, degrading a caller-requested bounded IPC wait into an
//! unbounded block — the OOM wedge class this lane kills elsewhere.
//!
//! ## What this proves
//!
//! On the real `arm_ipc_timeout` path (not a model):
//!
//! 1. A live arm lands (`idle0` is the current BSP thread after
//!    `sched::init` — the probe runs before timer IRQs exist, so no
//!    expiry can race).
//! 2. Filling the rest of the queue with STALE events (deadline values
//!    no TCB's `ipc_deadline` matches) saturates it — the push refuses.
//! 3. A second `arm_ipc_timeout` hits the refusal, runs the stale purge
//!    under the queue lock (drops every stale event, keeps the live one),
//!    retries, and returns `true` — the bounded wait is honoured.
//! 4. Cleanup drains the queue and clears `idle0`'s armed fields so the
//!    rest of boot is the post-probe liveness proof.
//!
//! The post-purge refusal arm (`SYS_ERR_TIMER_EXHAUSTED`) stays
//! defensive: with `MAX_TIMERS >= MAX_THREADS` and one armed deadline
//! per thread, a full queue always contains a purgeable stale entry —
//! the host suite pins that argument. This probe therefore exercises
//! fill → refuse → purge → retry, not the residual refusal.
//!
//! ## Marker chain (ordered; `verdict=FAIL` is a global reject marker)
//!
//! ```text
//! [LANE09] timer-queue: begin cpu=<C> cap=<MAX_TIMERS>
//! [LANE09] timer-queue: live-arm ok=yes deadline=<D1>
//! [LANE09] timer-queue: stale-fill filled=<N> refused=yes
//! [LANE09] timer-queue: re-arm-after-purge ok=yes len=<L>
//! [LANE09] timer-queue: cleanup drained=yes deadline-clear=yes
//! [LANE09] timer-queue: verdict=PASS
//! ```
//! (`[MM] timer queue full on cpu=<C> — purged stale events (kept=<K>)`
//! is emitted by the production arm path itself between the stale-fill
//! and re-arm markers.)

use super::scheduler::{self, CORE_QUEUES, MAX_TIMERS, TimerEvent};

/// Distinct deadline range for the synthetic stale events: real armed
/// deadlines are `local_ticks + timeout_us` (local_ticks is 0 at this
/// boot point), so the `0xDEAD_9xxx_xxxx_xxxx` band can never alias a
/// live deadline.
const STALE_DEADLINE_BASE: u64 = 0xDEAD_9000_0000_0000;
const ARM_US_1: u64 = 1_000_000;
const ARM_US_2: u64 = 2_000_000;

pub fn run() {
    let cpu = crate::mm::tlb::current_cpu_index();
    crate::serial_println!(
        "[LANE09] timer-queue: begin cpu={} cap={}",
        cpu,
        MAX_TIMERS
    );
    let mut fail: Option<&'static str> = None;

    // ── 1. live arm through the real path ────────────────────────────
    // `sched::init` made the BSP idle thread `current` — `arm_ipc_timeout`
    // resolves it through `current_thread_idx`, the same lookup the
    // syscall dispatch sites use.
    let current_idx = scheduler::current_thread_idx();
    let armed = scheduler::arm_ipc_timeout(ARM_US_1);
    let armed_deadline = current_idx
        .and_then(|idx| scheduler::with_tcb_mut(idx, |tcb| tcb.ipc_deadline))
        .unwrap_or(0);
    crate::serial_println!(
        "[LANE09] timer-queue: live-arm ok={} deadline={}",
        armed,
        armed_deadline
    );
    if !armed || armed_deadline == 0 {
        fail = Some("live arm refused or deadline not recorded");
    }

    // ── 2. saturate the queue with stale events ──────────────────────
    let mut filled = 0usize;
    let mut refused = false;
    {
        let mut q = CORE_QUEUES[cpu].lock();
        // Events naming the CURRENT (armed) thread with deadline values no
        // armed `ipc_deadline` matches — the shape a re-armed wait leaves
        // behind, which is exactly the stale class the purge reclaims.
        let stale_idx = current_idx.unwrap_or(0);
        for i in 0..(MAX_TIMERS + 8) {
            let evt = TimerEvent {
                deadline: STALE_DEADLINE_BASE + i as u64,
                thread_idx: stale_idx,
            };
            if q.timer_queue.push(evt).is_err() {
                refused = true;
                break;
            }
            filled += 1;
        }
    }
    crate::serial_println!(
        "[LANE09] timer-queue: stale-fill filled={} refused={}",
        filled,
        refused
    );
    if fail.is_none() && (!refused || filled + 1 != MAX_TIMERS) {
        // One slot is held by the live event armed in step 1.
        fail = Some("queue did not fill to exactly MAX_TIMERS-1 stale events");
    }

    // ── 3. re-arm: refusal -> stale purge -> retry must succeed ──────
    let rearmed = scheduler::arm_ipc_timeout(ARM_US_2);
    let len_after = CORE_QUEUES[cpu].lock().timer_queue.len();
    crate::serial_println!(
        "[LANE09] timer-queue: re-arm-after-purge ok={} len={}",
        rearmed,
        len_after
    );
    if fail.is_none() && (!rearmed || len_after != 2) {
        fail = Some("post-purge re-arm failed or live event not kept");
    }

    // ── 4. cleanup: drain every event + clear idle's armed fields ────
    {
        let mut q = CORE_QUEUES[cpu].lock();
        while q.timer_queue.pop().is_some() {}
    }
    let cleared = current_idx
        .and_then(|idx| {
            scheduler::with_tcb_mut(idx, |tcb| {
                tcb.ipc_deadline = 0;
                tcb.ipc_timed_out = false;
                tcb.ipc_deadline == 0 && !tcb.ipc_timed_out
            })
        })
        .unwrap_or(false);
    let drained = CORE_QUEUES[cpu].lock().timer_queue.is_empty();
    crate::serial_println!(
        "[LANE09] timer-queue: cleanup drained={} deadline-clear={}",
        drained,
        cleared
    );
    if fail.is_none() && (!drained || !cleared) {
        fail = Some("cleanup left timer state behind");
    }

    match fail {
        None => crate::serial_println!("[LANE09] timer-queue: verdict=PASS"),
        Some(why) => crate::serial_println!("[LANE09] timer-queue: verdict=FAIL ({})", why),
    }
}
