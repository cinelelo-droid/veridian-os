//! SMP worker start handshake — pure policy (host-tested by
//! `kernel/tests/r01a-host/src/llm_worker_start.rs` via `#[path]`).
//!
//! The master used to poll `WORKER_READY_BITS` for at most 1024
//! `yield_now()`s per worker. Under QEMU TCG with the host oversubscribed
//! (4 vCPUs on 2 host CPUs plus a parallel lane) a freshly started worker
//! routinely needed longer than that to reach its wait loop, so the master
//! gave up and the run lost SMP coverage (`SMP workers online: <3`). Worse,
//! the budget was measured in master yields — every yield also competes
//! with the worker it is waiting for — so the outcome depended on load,
//! not on time.
//!
//! New handshake: the worker sets its READY bit and then SIGNALs the
//! master's worker notification with `ready_signal_bit(worker)` (the high
//! half, disjoint from the per-job done bits `1 << worker`). The master
//! BLOCKS in `wait_timeout` on that notification in fixed slices, so it
//! burns no CPU the worker needs, and gives up only after
//! `START_WAIT_SLICES` slices have expired by the kernel timer — a
//! wall-clock bound (5 s per worker), independent of how many times the
//! master is scheduled. Early wakes (spurious returns, a latched word) do
//! not consume time budget but are bounded separately, and a refused wait
//! (timer queue exhausted / cap failure) degrades to a yield so the loop
//! can never spin unbounded.
//!
//! A worker the master gives up on is marked in an abandoned mask before
//! any job is published; `worker_must_park` makes it park forever on its
//! own start notification (which the master never signals) instead of
//! running jobs — keeping the f644e47fa invariant (an uncounted worker
//! must never touch `row_range(m, idx + 1, active + 1)`, which lies past
//! the end of A/C) and additionally stopping it from yield-spinning on the
//! APs for the rest of the boot.

/// Per-job done bits use `1 << worker`; readiness uses the high half.
pub const READY_SIGNAL_SHIFT: u32 = 32;
/// One blocking wait slice.
pub const START_WAIT_SLICE_US: u64 = 100_000;
/// Expired slices before the master gives up on a worker (5 s total).
pub const START_WAIT_SLICES: u32 = 50;
/// Bound on non-timeout returns (spurious wake, refused wait) per worker.
pub const START_WAIT_MAX_EARLY_WAKES: u32 = 4096;

/// Mirror of `veridian_shared::syscall_abi::SYS_ERR_IPC_TIMEOUT`.
pub const SYS_ERR_IPC_TIMEOUT: u64 = u64::MAX - 1;
/// Mirror of `veridian_shared::syscall_abi::SYS_ERR_TIMER_EXHAUSTED`.
pub const SYS_ERR_TIMER_EXHAUSTED: u64 = u64::MAX - 11;

pub fn ready_signal_bit(worker: usize) -> u64 {
    debug_assert!(worker < READY_SIGNAL_SHIFT as usize);
    1u64 << (READY_SIGNAL_SHIFT as usize + worker)
}

/// How a `wait_timeout` call returned.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WaitReturn {
    /// Woke with a notification word (possibly spurious / unrelated).
    Woke,
    /// The slice expired.
    TimedOut,
    /// The kernel refused to block (timer queue exhausted, cap failure):
    /// the caller must yield instead.
    Refused,
}

pub fn classify_wait(ret: u64) -> WaitReturn {
    match ret {
        SYS_ERR_IPC_TIMEOUT => WaitReturn::TimedOut,
        SYS_ERR_TIMER_EXHAUSTED | u64::MAX => WaitReturn::Refused,
        _ => WaitReturn::Woke,
    }
}

/// Remaining budget for one worker's start handshake.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct StartBudget {
    slices_left: u32,
    early_left: u32,
}

impl StartBudget {
    pub const fn new() -> Self {
        Self {
            slices_left: START_WAIT_SLICES,
            early_left: START_WAIT_MAX_EARLY_WAKES,
        }
    }

    /// Account one wait return; `false` = budget exhausted, give up.
    pub fn charge(&mut self, ret: WaitReturn) -> bool {
        match ret {
            WaitReturn::TimedOut => {
                self.slices_left = self.slices_left.saturating_sub(1);
            }
            WaitReturn::Woke | WaitReturn::Refused => {
                self.early_left = self.early_left.saturating_sub(1);
            }
        }
        self.slices_left != 0 && self.early_left != 0
    }
}

/// Must worker `idx` stay out of jobs (park for good)? True when the
/// master abandoned it, or when it is not counted in the job's active set.
pub fn worker_must_park(idx: usize, abandoned_bits: u64, active_workers: usize) -> bool {
    (idx < 64 && abandoned_bits & (1u64 << idx) != 0) || idx >= active_workers
}
