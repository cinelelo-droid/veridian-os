//! # virtio-blk IRQ wait ladder — pure drain/wait/ack policy (lane-08
//! IRQ stage-1)
//!
//! This module holds the *decision table* for the ring-3 virtio-blk
//! driver's interrupt completion path, factored so the driver and the
//! r01a-host suite execute the same code. It is allocation-free,
//! syscall-free `no_std` policy: the caller supplies the volatile
//! used-ring read, the bounded notification wait, and the bookkeeping
//! ack as closures, and this module owns the ordering.
//!
//! ## Ordering contract (drain-then-ack)
//!
//! For one in-flight request the driver sequence is:
//!
//! 1. submit descriptors, `virtio_notify` the device;
//! 2. read `used.idx` — if the completion already landed, finish
//!    without touching the notification (the fast path below);
//! 3. otherwise wait on the IRQ notification with a bounded deadline;
//! 4. on ANY wait return (real wake, spurious badge, or timeout) read
//!    `used.idx` again BEFORE issuing the bookkeeping ack —
//!    the device-side observation arbitrates, the ack is line parity;
//! 5. a completion ends the ladder; a wake without completion is a
//!    spurious/shared-vector interrupt and burns one bounded wait;
//!    a timeout or wait failure ends the IRQ path for this request.
//!
//! Because the notification word is latched kernel-side
//! (`ipc::notification::Notification::signal` ORs the badge before any
//! waiter is consulted), a completion that lands between step 2 and the
//! `SYS_WAIT` entry is consumed immediately by that wait — the
//! check-then-sleep window cannot lose a wakeup. The only remaining
//! risk is a *dead line* (MSI-X never programmed, or the interrupt
//! storm never delivered): the bounded wait converts that into a
//! `FallBackToPoll` verdict and the caller's legacy poll loop, which
//! stays compiled and unchanged, is the correctness floor.
//!
//! ## Why the driver owns nothing here
//!
//! Everything this module needs is injected as closures precisely so
//! the ordering — drain before ack, bounded waits, spurious-wake
//! re-wait — is the only thing under test, with no MMIO, no syscall
//! ABI, and no thread state. The r01a-host suite scripts the closures
//! with a recorded op log and pins the order; the driver binds them to
//! `read::<u16>(used.idx)`, `wait_timeout(notif, us)`, and
//! `virtio_read_isr + irq_ack`.

#![allow(dead_code)]

/// One notification wait as the driver's wrapper reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitOutcome {
    /// `SYS_WAIT` returned with a notification word (a real IRQ wake or
    /// a spurious/coalesced badge — the used ring arbitrates which).
    Woke,
    /// The bounded wait expired (`SYS_ERR_IPC_TIMEOUT`): no interrupt
    /// arrived inside the deadline.
    TimedOut,
    /// The wait call itself failed (`u64::MAX` — cap lookup refused).
    /// Treated as fatal for the IRQ path, not retryable.
    Failed,
}

/// How the ladder ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitVerdict {
    /// `used.idx` reached the expected value while inside the IRQ path.
    Delivered,
    /// The bounded ladder finished without observing the completion
    /// (dead line, timeout, or wait failure). The caller MUST run its
    /// polling fallback — the completion may still be in flight or may
    /// already be visible on the ring.
    FallBackToPoll,
}

/// Run the bounded IRQ wait ladder for one in-flight request.
///
/// * `expected` — the `used.idx` value that means "my request
///   completed" (the caller's pre-submit index + 1).
/// * `max_waits` — bound on notification waits before giving up; every
///   wake (real or spurious) consumes one.
/// * `timeout_us` — per-wait deadline handed to `wait`.
/// * `read_used` — volatile read of the device-committed `used.idx`.
/// * `wait` — one bounded `SYS_WAIT`; maps the raw return onto
///   [`WaitOutcome`].
/// * `ack` — bookkeeping line ack (`virtio_read_isr` + `SYS_IRQ_ACK`
///   in the driver). Invoked exactly once per wait, AFTER the drain
///   read — never before.
///
/// Returns [`WaitVerdict::Delivered`] iff `read_used()` observed
/// `expected`; otherwise [`WaitVerdict::FallBackToPoll`]. The caller
/// decides what to do with the verdict — this function never blocks
/// beyond `max_waits * timeout_us` and never loops on a dead line.
pub fn wait_for_used_idx(
    expected: u16,
    max_waits: u32,
    timeout_us: u64,
    read_used: &mut impl FnMut() -> u16,
    wait: &mut impl FnMut(u64) -> WaitOutcome,
    ack: &mut impl FnMut(),
) -> WaitVerdict {
    // Pre-drain: a completion committed before the first wait never
    // touches the notification at all (and latched badges left over
    // from a previous request are consumed by the first real wait, not
    // mistaken for this request's wake — the used-ring check is the
    // only arbiter of completion).
    if read_used() == expected {
        return WaitVerdict::Delivered;
    }
    for _ in 0..max_waits {
        let outcome = wait(timeout_us);
        // Drain-then-ack: observe the ring before the bookkeeping ack
        // so an arriving completion is attributed to the drain, never
        // hidden behind an ack-ordered re-mask.
        let complete = read_used() == expected;
        ack();
        if complete {
            return WaitVerdict::Delivered;
        }
        match outcome {
            // A wake without a completion is a spurious or shared-vector
            // badge (config-change coalescing shares the MSI-X entry):
            // bounded re-wait.
            WaitOutcome::Woke => {}
            // TimedOut/Failed: this line is not delivering. Poll takes
            // over rather than re-parking on a dead notification.
            WaitOutcome::TimedOut | WaitOutcome::Failed => {
                return WaitVerdict::FallBackToPoll;
            }
        }
    }
    WaitVerdict::FallBackToPoll
}
