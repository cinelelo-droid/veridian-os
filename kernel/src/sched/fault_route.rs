//! # EXP-FAULT (A-EXP-FAULT-1) — typed fault delivery to userland
//!
//! Pure policy + the leaf delivery queue for the row-91
//! `SYS_TCB_SET_FAULT_NOTIFICATION` route (ADR `docs/adr/EXP-FAULT.md`).
//!
//! Nothing in this file takes `THREADS`, `CORE_QUEUES` or `CAP_SPACE`:
//! the callers (`interrupts.rs::handle_user_fault`, the row-91 dispatch
//! arm, `scheduler::drain_pending_fault_deliveries`) read the TCB views
//! under their own holds and pass them in by value. That keeps every
//! decision host-executable (the r01a harness mounts this file at
//! `crate::fault_route`) and keeps the exception path free of
//! `CAP_SPACE` (ADR D7).
//!
//! Lock discipline of the queue: `PENDING_FAULT_DELIVERIES` is a leaf.
//! It is taken bare from ring-3 exception context (IF=0, no other kernel
//! lock held by the faulting CPU) and swapped out by the drain inside
//! `without_interrupts`; no ISR ever touches it, and nothing is taken
//! while it is held.

use crate::cap::capability::Capability;
use spin::Mutex;

/// A victim's fault route (row 91). `handler_idx`/`handler_gen` name the
/// thread that performed the bind — the handler (ADR D1). The badge is
/// stamped at bind; the delivery ORs only this word.
#[derive(Clone)]
pub struct FaultRoute {
    pub notification: Capability,
    pub badge: u64,
    pub handler_idx: usize,
    pub handler_gen: u64,
}

/// Scheduler state classes the policy needs. The callers map the real
/// `ThreadState` onto this (the host mirror has no `Faulted`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeerState {
    /// Currently executing (`ThreadState::Running`).
    Running,
    /// Parked on a fault (`Faulted` / `BlockedOnException`).
    Faulted,
    /// Terminal park (`Inactive`) — never runs again.
    Terminal,
    /// `Suspended` by capability authority.
    Suspended,
    /// Ready or blocked on IPC/notification/reclaim — alive.
    Other,
}

/// One thread slot as observed under its `THREADS` hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeerView {
    pub present: bool,
    pub generation: u64,
    pub dying: bool,
    pub state: PeerState,
}

impl PeerView {
    /// An empty slot (no occupant).
    pub const ABSENT: PeerView = PeerView {
        present: false,
        generation: 0,
        dying: false,
        state: PeerState::Terminal,
    };
}

/// The victim-side fields the drain revalidates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VictimView {
    pub peer: PeerView,
    pub fault_seq: u64,
    pub fault_inflight: bool,
}

/// ADR D5: is the recorded handler incarnation still able to serve a
/// fault? The slot must hold the exact generation the bind captured,
/// not be marked `dying`, and not be parked terminally or on a fault of
/// its own (a Faulted handler is exactly the loop L2 breaks).
pub fn handler_live(view: PeerView, expected_gen: u64) -> bool {
    view.present
        && view.generation == expected_gen
        && !view.dying
        && !matches!(view.state, PeerState::Terminal | PeerState::Faulted)
}

/// Exception-time verdict (`handle_user_fault`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultVerdict {
    /// Queue a deferred notification delivery, park `Faulted`.
    Deliver,
    /// L1/L2: kill now — `KILLED | EXIT_REASON_FAULT_LOOP`, no delivery.
    KillLoop,
    /// D5: kill now — `KILLED | EXIT_REASON_FAULT_UNDELIVERABLE`.
    KillUndeliverable,
    /// No row-91 route: the legacy row-26 endpoint / `park_faulted` path.
    Legacy,
}

/// ADR D4/D5, evaluated in this order:
/// L1 (`inflight`: the previous fault is still being delivered or
/// answered) and L2 (`is_designated_handler`: the faulting thread serves
/// some live route) kill before any route is consulted; then a route
/// whose handler is not live kills; a live handler delivers; no route
/// falls through to the legacy path.
pub fn classify_fault(
    inflight: bool,
    is_designated_handler: bool,
    route_handler: Option<(PeerView, u64)>,
) -> FaultVerdict {
    if inflight || is_designated_handler {
        return FaultVerdict::KillLoop;
    }
    match route_handler {
        None => FaultVerdict::Legacy,
        Some((view, expected_gen)) => {
            if handler_live(view, expected_gen) {
                FaultVerdict::Deliver
            } else {
                FaultVerdict::KillUndeliverable
            }
        }
    }
}

/// Drain-time verdict for one queued entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrainVerdict {
    /// Victim parked on this exact fault and handler live: signal.
    Signal,
    /// Victim still between enqueue and `block_current(Faulted)` on its
    /// CPU: re-queue — never signal before the park (ADR D3).
    Defer,
    /// Entry is stale (victim gone, recycled, dying, re-faulted,
    /// answered, or suspended): drop without any effect.
    Drop,
    /// Victim parked on this fault but the handler is gone: kill.
    KillUndeliverable,
}

/// ADR D3/D4-L5/D5. `entry_gen`/`entry_seq` are the identity the
/// exception stamped into the queued entry.
pub fn classify_drain(
    entry_gen: u64,
    entry_seq: u64,
    victim: VictimView,
    handler: PeerView,
    handler_gen: u64,
) -> DrainVerdict {
    let v = victim.peer;
    if !v.present
        || v.generation != entry_gen
        || v.dying
        || victim.fault_seq != entry_seq
        || !victim.fault_inflight
    {
        return DrainVerdict::Drop;
    }
    match v.state {
        PeerState::Running => DrainVerdict::Defer,
        PeerState::Faulted => {
            if handler_live(handler, handler_gen) {
                DrainVerdict::Signal
            } else {
                DrainVerdict::KillUndeliverable
            }
        }
        PeerState::Terminal | PeerState::Suspended | PeerState::Other => DrainVerdict::Drop,
    }
}

/// Row-91 bind refusals (typed on the wire as `SYS_ERR_FAULT_*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultBindError {
    /// `SYS_ERR_FAULT_BADGE`: badge/notification presence mismatch.
    Badge,
    /// `SYS_ERR_FAULT_LOOP`: self-handler or a 2-cycle.
    Loop,
}

/// ADR D1/D4-L3. `notification_present` is `RSI != 0`.
/// `caller_route_handler` is the `(handler_idx, handler_gen)` of the
/// CALLER's own route, if any. Clearing (`RSI == 0`, badge 0) is always
/// accepted here.
pub fn validate_bind(
    victim: (usize, u64),
    caller: (usize, u64),
    notification_present: bool,
    badge: u64,
    caller_route_handler: Option<(usize, u64)>,
) -> Result<(), FaultBindError> {
    if notification_present != (badge != 0) {
        return Err(FaultBindError::Badge);
    }
    if !notification_present {
        return Ok(());
    }
    if victim.0 == caller.0 {
        return Err(FaultBindError::Loop);
    }
    if caller_route_handler == Some(victim) {
        return Err(FaultBindError::Loop);
    }
    Ok(())
}

/// corr-exp-fault (F-EXPFAULT-REV-4): serializes row-91 binds from the
/// caller-route read (2-cycle check) through the victim-route write, so
/// two concurrent binds can never both pass the check and build a
/// 2-cycle. Leaf; thread context only (syscall, IF=0); order
/// `FAULT_BIND_LOCK -> THREADS`; never taken in exception context.
pub static FAULT_BIND_LOCK: Mutex<()> = Mutex::new(());

/// One deferred fault delivery (ADR D2).
#[derive(Clone)]
pub struct PendingFaultDelivery {
    pub victim_idx: usize,
    pub victim_gen: u64,
    pub seq: u64,
    pub route: FaultRoute,
}

/// One entry per victim slot at most (coalesce on `victim_idx`), so the
/// production thread-table size bounds the queue (the scheduler asserts
/// `PENDING_FAULT_DELIVERIES_MAX >= MAX_THREADS` at compile time).
pub const PENDING_FAULT_DELIVERIES_MAX: usize = 256;

static PENDING_FAULT_DELIVERIES: Mutex<
    heapless::Vec<PendingFaultDelivery, PENDING_FAULT_DELIVERIES_MAX>,
> = Mutex::new(heapless::Vec::new());

/// Publish flag — stored AFTER the push (`flag ⇒ entry`).
static PENDING_FAULT_DELIVERY_FLAG: core::sync::atomic::AtomicBool =
    core::sync::atomic::AtomicBool::new(false);

static PENDING_FAULT_DELIVERIES_DROPPED: core::sync::atomic::AtomicU64 =
    core::sync::atomic::AtomicU64::new(0);

/// Queue `entry`. A queued entry for the same victim SLOT is replaced —
/// the newest fault of the slot's current occupant wins (L5
/// at-most-once): an older entry of the same slot is stale by
/// construction (an earlier `seq`, or an earlier incarnation the slot no
/// longer holds); an entry older than the queued one is discarded as
/// stale. Returns `false` only on overflow; the caller fails
/// closed (kills the victim with `EXIT_REASON_FAULT_UNDELIVERABLE`) and
/// the drop is counted.
pub fn queue_pending_fault_delivery(entry: PendingFaultDelivery) -> bool {
    // corr-exp-fault (F-EXPFAULT-REV-1): the leaf lock is taken only with
    // interrupts off, so no holder can be preempted under it while a
    // same-CPU ring-3 exception (IF=0) spins on it.
    #[cfg(target_os = "none")]
    let queued = crate::arch::x86_64::interrupts::without_interrupts(|| push_locked(entry));
    #[cfg(not(target_os = "none"))]
    let queued = push_locked(entry);
    if queued {
        PENDING_FAULT_DELIVERY_FLAG.store(true, core::sync::atomic::Ordering::Release);
    } else {
        PENDING_FAULT_DELIVERIES_DROPPED.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    }
    queued
}

fn push_locked(entry: PendingFaultDelivery) -> bool {
    {
        let mut queue = PENDING_FAULT_DELIVERIES.lock();
        match queue
            .iter_mut()
            .find(|q| q.victim_idx == entry.victim_idx)
        {
            Some(existing) => {
                // Generations are globally monotonic (`NEXT_GENERATION`)
                // and `fault_seq` is per incarnation, so `(gen, seq)`
                // orders a slot's faults. Never let an older entry (a
                // drain's Defer re-queue) overwrite a newer one.
                if (entry.victim_gen, entry.seq) >= (existing.victim_gen, existing.seq) {
                    *existing = entry;
                }
                true
            }
            None => queue.push(entry).is_ok(),
        }
    }
}

/// Take every queued entry (empty when the flag is clear). The swap
/// runs inside `without_interrupts` on bare metal.
pub fn take_pending_fault_deliveries(
) -> heapless::Vec<PendingFaultDelivery, PENDING_FAULT_DELIVERIES_MAX> {
    let mut work = heapless::Vec::new();
    if !PENDING_FAULT_DELIVERY_FLAG.swap(false, core::sync::atomic::Ordering::Acquire) {
        return work;
    }
    #[cfg(target_os = "none")]
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        core::mem::swap(&mut work, &mut *PENDING_FAULT_DELIVERIES.lock());
    });
    #[cfg(not(target_os = "none"))]
    core::mem::swap(&mut work, &mut *PENDING_FAULT_DELIVERIES.lock());
    work
}

/// Evidence: queued entries right now.
#[allow(dead_code)]
pub fn pending_fault_delivery_count() -> usize {
    #[cfg(target_os = "none")]
    return crate::arch::x86_64::interrupts::without_interrupts(|| PENDING_FAULT_DELIVERIES.lock().len());
    #[cfg(not(target_os = "none"))]
    PENDING_FAULT_DELIVERIES.lock().len()
}

/// Evidence: entries the full queue refused.
#[allow(dead_code)]
pub fn pending_fault_deliveries_dropped() -> u64 {
    PENDING_FAULT_DELIVERIES_DROPPED.load(core::sync::atomic::Ordering::Relaxed)
}
