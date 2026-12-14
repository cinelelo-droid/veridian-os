//! Scheduler placement invariants shared by scheduler entry points.
//!
//! This module is deliberately allocation- and hardware-free so its boundary
//! checks can be exercised by the host invariant harness.

#![allow(dead_code)] // The full state model is consumed by the isolated host harness.

/// Number of run queues supported by the current scheduler topology.
pub const CORE_QUEUE_COUNT: usize = 4;

/// Whether a CPU index identifies a scheduler run queue.
#[inline]
pub const fn valid_cpu(cpu: usize) -> bool {
    cpu < CORE_QUEUE_COUNT
}

/// Validate a thread's externally visible placement.
///
/// A thread can be queued, running, or neither, but cannot be simultaneously
/// present on a run queue and executing on a CPU. Both locations must refer to
/// configured scheduler CPUs.
#[inline]
pub const fn placement_is_valid(queued_on: Option<usize>, running_on: Option<usize>) -> bool {
    match (queued_on, running_on) {
        (Some(_), Some(_)) => false,
        (Some(cpu), None) | (None, Some(cpu)) => valid_cpu(cpu),
        (None, None) => true,
    }
}

/// Outcome required when a runnable thread is handed to a remote CPU.
///
/// The scheduler must not make a thread visible on both queues. If the bounded
/// remote mailbox refuses the handoff, the source keeps the only runnable
/// placement and the caller rolls its migration metadata back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteDispatch {
    EnqueueTarget,
    RetainSource,
}

/// Classify a remote runnable-thread handoff without touching hardware.
///
/// This policy is shared by scheduler paths that use the bounded SMP mailbox
/// and is host-testable independently of APIC/IPI delivery.
#[inline]
pub const fn remote_dispatch(
    source_cpu: usize,
    target_cpu: usize,
    mailbox_accepted: bool,
) -> Result<RemoteDispatch, PlacementError> {
    if !valid_cpu(source_cpu) || !valid_cpu(target_cpu) {
        return Err(PlacementError::InvalidCpu);
    }
    if source_cpu == target_cpu {
        return Err(PlacementError::SameCpu);
    }
    if mailbox_accepted {
        Ok(RemoteDispatch::EnqueueTarget)
    } else {
        Ok(RemoteDispatch::RetainSource)
    }
}

/// Errors returned by the hardware-independent run-queue placement model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementError {
    InvalidCpu,
    SameCpu,
    AlreadyQueued,
    AlreadyRunning,
    NotQueued,
    NotRunning,
    Blocked,
    NotBlocked,
    Destroyed,
}

/// Minimal state machine for one thread's scheduler placement.
///
/// This is intentionally independent of locks and CPU registers. Scheduler
/// entry points use the same CPU-boundary policy, while this state machine is
/// host-tested for forbidden queue/running/block/destroy transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThreadPlacement {
    queued_on: Option<usize>,
    running_on: Option<usize>,
    blocked: bool,
    destroyed: bool,
}

impl ThreadPlacement {
    pub const fn new() -> Self {
        Self {
            queued_on: None,
            running_on: None,
            blocked: false,
            destroyed: false,
        }
    }

    pub const fn queued_on(&self) -> Option<usize> {
        self.queued_on
    }

    pub const fn running_on(&self) -> Option<usize> {
        self.running_on
    }

    pub const fn is_valid(&self) -> bool {
        placement_is_valid(self.queued_on, self.running_on)
            && (!self.blocked || (self.queued_on.is_none() && self.running_on.is_none()))
            && (!self.destroyed
                || (self.queued_on.is_none() && self.running_on.is_none() && !self.blocked))
    }

    pub fn enqueue(&mut self, cpu: usize) -> Result<(), PlacementError> {
        if !valid_cpu(cpu) {
            return Err(PlacementError::InvalidCpu);
        }
        if self.destroyed {
            return Err(PlacementError::Destroyed);
        }
        if self.blocked {
            return Err(PlacementError::Blocked);
        }
        if self.running_on.is_some() {
            return Err(PlacementError::AlreadyRunning);
        }
        if self.queued_on.is_some() {
            return Err(PlacementError::AlreadyQueued);
        }
        self.queued_on = Some(cpu);
        Ok(())
    }

    pub fn begin_running(&mut self, cpu: usize) -> Result<(), PlacementError> {
        if !valid_cpu(cpu) {
            return Err(PlacementError::InvalidCpu);
        }
        if self.destroyed {
            return Err(PlacementError::Destroyed);
        }
        if self.queued_on != Some(cpu) {
            return Err(PlacementError::NotQueued);
        }
        self.queued_on = None;
        self.running_on = Some(cpu);
        Ok(())
    }

    pub fn stop_running(&mut self) -> Result<(), PlacementError> {
        if self.running_on.is_none() {
            return Err(PlacementError::NotRunning);
        }
        self.running_on = None;
        Ok(())
    }

    pub fn block(&mut self) -> Result<(), PlacementError> {
        if self.destroyed {
            return Err(PlacementError::Destroyed);
        }
        if self.queued_on.is_some() || self.running_on.is_some() {
            return Err(PlacementError::AlreadyQueued);
        }
        self.blocked = true;
        Ok(())
    }

    pub fn wake(&mut self) -> Result<(), PlacementError> {
        if self.destroyed {
            return Err(PlacementError::Destroyed);
        }
        if !self.blocked {
            return Err(PlacementError::NotBlocked);
        }
        self.blocked = false;
        Ok(())
    }

    pub fn migrate_queued(&mut self, target_cpu: usize) -> Result<(), PlacementError> {
        if !valid_cpu(target_cpu) {
            return Err(PlacementError::InvalidCpu);
        }
        if self.queued_on.is_none() {
            return Err(PlacementError::NotQueued);
        }
        self.queued_on = Some(target_cpu);
        Ok(())
    }

    pub fn destroy(&mut self) {
        self.queued_on = None;
        self.running_on = None;
        self.blocked = false;
        self.destroyed = true;
    }
}

/// Ownership states used to reason about a single legitimate TCB while it is
/// woken or handed between scheduler CPUs. This model is intentionally
/// allocation- and hardware-free; the runtime scheduler remains the authority
/// for actual TCB and run-queue mutation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmpOwnershipState {
    Created,
    Runnable(usize),
    Running(usize),
    Blocked,
    MigrationRequested { source: usize, destination: usize },
    InTransit { source: usize, destination: usize },
    QueuedAtDestination(usize),
    Destroyed,
}

/// Identifies one delivery attempt without exposing mailbox internals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MigrationMessage {
    pub message_id: u64,
    pub tcb_id: usize,
    pub source_cpu: usize,
    pub destination_cpu: usize,
    pub sequence: u64,
    /// a-tcb-corr (F-TCB-1-1): the producing TCB's slot `generation`,
    /// stamped by `begin_remote_migration` at produce-time. The drain
    /// consults it against the live occupant so a stranded message can
    /// never deliver a recycled slot's next thread. `0` marks an
    /// unstamped (model/test) message — real generations start at 1, so
    /// an unstamped value fails the drain consult closed.
    pub generation: u64,
    pub checksum: u64,
}

impl MigrationMessage {
    pub const fn new(
        message_id: u64,
        tcb_id: usize,
        source_cpu: usize,
        destination_cpu: usize,
    ) -> Self {
        let sequence = message_id;
        let checksum = message_id
            ^ (tcb_id as u64).wrapping_mul(0x9e37_79b9)
            ^ ((source_cpu as u64) << 16)
            ^ ((destination_cpu as u64) << 32)
            ^ sequence.rotate_left(17);
        Self {
            message_id,
            tcb_id,
            source_cpu,
            destination_cpu,
            sequence,
            generation: 0,
            checksum,
        }
    }

    pub const fn for_tcb(
        tcb_id: usize,
        source_cpu: usize,
        destination_cpu: usize,
        local_sequence: u64,
    ) -> Self {
        Self::new(
            ((tcb_id as u64) << 32) | local_sequence,
            tcb_id,
            source_cpu,
            destination_cpu,
        )
    }

    pub const fn checksum_is_valid(self) -> bool {
        self.checksum
            == self.message_id
                ^ (self.tcb_id as u64).wrapping_mul(0x9e37_79b9)
                ^ ((self.source_cpu as u64) << 16)
                ^ ((self.destination_cpu as u64) << 32)
                ^ self.sequence.rotate_left(17)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmpOwnershipError {
    InvalidCpu,
    SameCpu,
    InvalidState,
    DuplicateWake,
    AlreadyMigrating,
    StaleMessage,
    DuplicateMessage,
    Destroyed,
}

/// Deterministic ownership and delivery model for R0.1C.2 regressions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpOwnershipModel {
    tcb_id: usize,
    state: SmpOwnershipState,
    next_message_id: u64,
    pending_message: Option<MigrationMessage>,
    last_wake_event: Option<u64>,
    accepted_wakeups: u64,
    rejected_wakeups: u64,
}

impl SmpOwnershipModel {
    pub const fn new(tcb_id: usize) -> Self {
        Self {
            tcb_id,
            state: SmpOwnershipState::Created,
            next_message_id: 1,
            pending_message: None,
            last_wake_event: None,
            accepted_wakeups: 0,
            rejected_wakeups: 0,
        }
    }

    pub const fn state(&self) -> SmpOwnershipState {
        self.state
    }

    pub const fn accepted_wakeups(&self) -> u64 {
        self.accepted_wakeups
    }

    pub const fn rejected_wakeups(&self) -> u64 {
        self.rejected_wakeups
    }

    pub const fn is_valid(&self) -> bool {
        match self.state {
            SmpOwnershipState::Created
            | SmpOwnershipState::Blocked
            | SmpOwnershipState::Destroyed => self.pending_message.is_none(),
            SmpOwnershipState::Runnable(cpu)
            | SmpOwnershipState::Running(cpu)
            | SmpOwnershipState::QueuedAtDestination(cpu) => {
                valid_cpu(cpu) && self.pending_message.is_none()
            }
            SmpOwnershipState::MigrationRequested {
                source,
                destination,
            }
            | SmpOwnershipState::InTransit {
                source,
                destination,
            } => {
                valid_cpu(source)
                    && valid_cpu(destination)
                    && source != destination
                    && self.pending_message.is_some()
            }
        }
    }

    pub fn make_runnable(&mut self, cpu: usize) -> Result<(), SmpOwnershipError> {
        if !valid_cpu(cpu) {
            return Err(SmpOwnershipError::InvalidCpu);
        }
        match self.state {
            SmpOwnershipState::Created | SmpOwnershipState::QueuedAtDestination(_) => {
                self.state = SmpOwnershipState::Runnable(cpu);
                Ok(())
            }
            SmpOwnershipState::Destroyed => Err(SmpOwnershipError::Destroyed),
            _ => Err(SmpOwnershipError::InvalidState),
        }
    }

    pub fn begin_running(&mut self, cpu: usize) -> Result<(), SmpOwnershipError> {
        if self.state != SmpOwnershipState::Runnable(cpu) {
            return Err(if self.state == SmpOwnershipState::Destroyed {
                SmpOwnershipError::Destroyed
            } else {
                SmpOwnershipError::InvalidState
            });
        }
        self.state = SmpOwnershipState::Running(cpu);
        Ok(())
    }

    /// Model the scheduler handoff used by a self-requested migration.  The
    /// TCB becomes runnable on its source before any remote message exists.
    pub fn yield_running(&mut self) -> Result<(), SmpOwnershipError> {
        let SmpOwnershipState::Running(cpu) = self.state else {
            return Err(if self.state == SmpOwnershipState::Destroyed {
                SmpOwnershipError::Destroyed
            } else {
                SmpOwnershipError::InvalidState
            });
        };
        self.state = SmpOwnershipState::Runnable(cpu);
        Ok(())
    }

    pub fn block_running(&mut self) -> Result<(), SmpOwnershipError> {
        if !matches!(self.state, SmpOwnershipState::Running(_)) {
            return Err(SmpOwnershipError::InvalidState);
        }
        self.state = SmpOwnershipState::Blocked;
        Ok(())
    }

    pub fn wake(&mut self, event_id: u64, cpu: usize) -> Result<(), SmpOwnershipError> {
        if !valid_cpu(cpu) {
            return Err(SmpOwnershipError::InvalidCpu);
        }
        if self.state == SmpOwnershipState::Destroyed {
            return Err(SmpOwnershipError::Destroyed);
        }
        if self.last_wake_event == Some(event_id) {
            self.rejected_wakeups += 1;
            return Err(SmpOwnershipError::DuplicateWake);
        }
        if self.state != SmpOwnershipState::Blocked {
            self.rejected_wakeups += 1;
            return Err(SmpOwnershipError::InvalidState);
        }
        self.last_wake_event = Some(event_id);
        self.accepted_wakeups += 1;
        self.state = SmpOwnershipState::Runnable(cpu);
        Ok(())
    }

    pub fn request_migration(&mut self, destination: usize) -> Result<(), SmpOwnershipError> {
        if !valid_cpu(destination) {
            return Err(SmpOwnershipError::InvalidCpu);
        }
        let SmpOwnershipState::Runnable(source) = self.state else {
            return Err(match self.state {
                SmpOwnershipState::Destroyed => SmpOwnershipError::Destroyed,
                SmpOwnershipState::MigrationRequested { .. }
                | SmpOwnershipState::InTransit { .. } => SmpOwnershipError::AlreadyMigrating,
                _ => SmpOwnershipError::InvalidState,
            });
        };
        if source == destination {
            return Err(SmpOwnershipError::SameCpu);
        }
        let message_id = ((self.tcb_id as u64) << 32) | self.next_message_id;
        let message = MigrationMessage::new(message_id, self.tcb_id, source, destination);
        self.next_message_id += 1;
        self.pending_message = Some(message);
        self.state = SmpOwnershipState::MigrationRequested {
            source,
            destination,
        };
        Ok(())
    }

    pub fn begin_transit(&mut self) -> Result<MigrationMessage, SmpOwnershipError> {
        let SmpOwnershipState::MigrationRequested {
            source,
            destination,
        } = self.state
        else {
            return Err(SmpOwnershipError::InvalidState);
        };
        self.state = SmpOwnershipState::InTransit {
            source,
            destination,
        };
        self.pending_message.ok_or(SmpOwnershipError::InvalidState)
    }

    pub fn receive_message(&mut self, message: MigrationMessage) -> Result<(), SmpOwnershipError> {
        let SmpOwnershipState::InTransit {
            source,
            destination,
        } = self.state
        else {
            return Err(if self.state == SmpOwnershipState::Destroyed {
                SmpOwnershipError::StaleMessage
            } else {
                SmpOwnershipError::DuplicateMessage
            });
        };
        if self.pending_message != Some(message)
            || !message.checksum_is_valid()
            || message.tcb_id != self.tcb_id
            || message.source_cpu != source
            || message.destination_cpu != destination
        {
            return Err(SmpOwnershipError::StaleMessage);
        }
        self.pending_message = None;
        self.state = SmpOwnershipState::QueuedAtDestination(destination);
        Ok(())
    }

    pub fn rollback_to_source(&mut self) -> Result<(), SmpOwnershipError> {
        let (source, _) = match self.state {
            SmpOwnershipState::MigrationRequested {
                source,
                destination,
            }
            | SmpOwnershipState::InTransit {
                source,
                destination,
            } => (source, destination),
            _ => return Err(SmpOwnershipError::InvalidState),
        };
        self.pending_message = None;
        self.state = SmpOwnershipState::Runnable(source);
        Ok(())
    }

    pub fn destroy(&mut self) {
        self.pending_message = None;
        self.state = SmpOwnershipState::Destroyed;
    }
}

/// orch4-smprace: the scheduler-relevant shape of the state a thread finds
/// on its own TCB when it parks itself (`block_current`). Mirrors the
/// `ThreadState` classes the park consults; hardware-free so the host
/// harness drives the exact production decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParkState {
    Running,
    /// A wake already landed (the waker flipped the wait to Ready and
    /// queued the TCB) while this thread was still executing.
    Ready,
    BlockedOnSend,
    BlockedOnReceive,
    /// Any other parkable class (notification, exception, reclaim,
    /// faulted).
    OtherBlocked,
    Suspended,
    /// Inactive and every class the park never overwrites.
    Other,
}

/// What the self-park must do with the observed state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParkAction {
    /// Publish the requested state and switch away.
    PublishRequested,
    /// Switch away but keep the observed state: either a mark the park
    /// must honor (Suspended) or a wait a remote peer already advanced
    /// (a CALL's send leg committed into reply-wait).
    KeepObserved,
    /// The wake won the race with the park: restore Running, unlink the
    /// thread's own ready-queue node, and return without switching.
    ConsumeEarlyWake,
    /// Not parkable; return without switching (pre-existing behaviour).
    Refuse,
}

/// The park decision, made under the caller's CORE_QUEUES + THREADS hold.
///
/// Two SMP rules this encodes (a uniprocessor can reach neither through a
/// thread-context waker, because the peer cannot run inside the window
/// between a door op publishing the wait and the caller parking):
///
/// 1. `BlockedOnReceive` observed while parking as `BlockedOnSend` is the
///    receiver's commit on another CPU (`ipc_deposit_and_commit` turns a
///    queued CALL into reply-wait). Regressing it to `BlockedOnSend` makes
///    the server's reply leg (which requires `BlockedOnReceive`) discard
///    the reply: the caller then waits forever, or until its deadline.
/// 2. `Ready` observed means the waker already queued this TCB on its own
///    CPU (`assigned_on_this_cpu`). The wake is consumed in place: state
///    back to Running and the node unlinked, so the running thread is
///    never Ready + queued (which would make its NEXT park a no-op and its
///    next syscall return a phantom result).
#[inline]
pub const fn park_action(
    observed: ParkState,
    requested: ParkState,
    assigned_on_this_cpu: bool,
) -> ParkAction {
    match observed {
        ParkState::Suspended => ParkAction::KeepObserved,
        ParkState::BlockedOnReceive if matches!(requested, ParkState::BlockedOnSend) => {
            ParkAction::KeepObserved
        }
        ParkState::Running
        | ParkState::BlockedOnSend
        | ParkState::BlockedOnReceive
        | ParkState::OtherBlocked => ParkAction::PublishRequested,
        ParkState::Ready
            if assigned_on_this_cpu
                && matches!(
                    requested,
                    ParkState::BlockedOnSend
                        | ParkState::BlockedOnReceive
                        | ParkState::OtherBlocked
                ) =>
        {
            ParkAction::ConsumeEarlyWake
        }
        // A Ready node queued on another CPU (an affinity write landed in
        // the window) is not this queue's to unlink: pre-existing refuse.
        ParkState::Ready => ParkAction::Refuse,
        // The pre-existing `s == state` arm (e.g. an exit re-parking an
        // already-Inactive TCB); every other class is not parkable.
        ParkState::Other if matches!(requested, ParkState::Other) => ParkAction::PublishRequested,
        ParkState::Other => ParkAction::Refuse,
    }
}

/// orch4-smprace: may the wake of `server` publish the waker's CALL
/// reply-wait first? Only when the server owes its reply to exactly the
/// waker incarnation (`reply_owed` + generation, stamped by this CALL's
/// commit), the waker is inside SYS_CALL, still Running and on no IPC
/// queue, and its reply link is free or already names this server. The
/// publish installs the state the CALL door installs right after the
/// wake; doing it BEFORE the server can run on another CPU is what keeps
/// a fast reply from finding the caller "not waiting".
#[inline]
pub const fn call_reply_wait_publishable(
    server_owes_waker: bool,
    waker_in_call: bool,
    waker_running_unqueued: bool,
    waker_reply_link_free_or_same: bool,
) -> bool {
    server_owes_waker && waker_in_call && waker_running_unqueued && waker_reply_link_free_or_same
}

/// orch4-smprace: round-robin initial placement. `ticket` is a
/// monotonically increasing draw; the result is the `ticket`-th online
/// CPU in cyclic order, so successive draws spread over every online core
/// regardless of how many are offline. CPU 0 when none reports online
/// (the BSP is always runnable).
#[inline]
pub fn next_round_robin_cpu(ticket: usize, online: impl Fn(usize) -> bool) -> usize {
    let count = (0..CORE_QUEUE_COUNT).filter(|&cpu| online(cpu)).count();
    if count == 0 {
        return 0;
    }
    let mut nth = ticket % count;
    for cpu in 0..CORE_QUEUE_COUNT {
        if online(cpu) {
            if nth == 0 {
                return cpu;
            }
            nth -= 1;
        }
    }
    0
}

// orch4-smprace host model (r01a mounts this file; the kernel build
// never compiles `cfg(test)`). Doc: docs/validation/2026-12-14-smp-corridas.md.
//
//
// A door op publishes the caller's wait (state + queue link) under
// CAP_SPACE, drops the hold, arms the deadline, and only then parks
// (`block_current`). With caller and peer on different CPUs the peer runs
// INSIDE that window. Two defects followed, both modelled here over the
// production decision `placement::park_action`:
//
// 1. CALL send-leg: the remote receiver pops the queued caller and
// commits it into reply-wait (`BlockedOnReceive` + `reply_thread`).
// The caller's park, requested as `BlockedOnSend`, used to overwrite
// it; the server's reply leg (requires `BlockedOnReceive`) then
// discarded the reply -> caller stranded until its deadline, or
// forever without one.
// 2. Early wake: the waker flips the wait to Ready and queues the TCB on
// the caller's CPU while it still runs. The park used to refuse and
// leave the running thread Ready + queued; its NEXT park then saw
// Ready again and returned at once -> a syscall returned before its
// reply (phantom result), the reply itself was discarded.
// 3. CALL delivered to a waiting receiver: the door woke the server
// BEFORE publishing its own reply-wait. A server on another CPU
// replied inside the gap, `reply_leg` found the caller Running and
// discarded the reply; the caller then parked forever (init's
// fastpath-latency CALL). The wake now publishes the reply-wait
// first (`placement::call_reply_wait_publishable`).
// 4. CALL two-hold window: driven over the real endpoint in
// kernel/tests/r01a-host/src/r_ipc_fase0.rs (`smprace_call_fallback`).
// Plus the round-robin user-thread placement (`next_round_robin_cpu`).
#[cfg(test)]
mod smp_race_tests {
    use super::{call_reply_wait_publishable, park_action, ParkAction, ParkState};

    /// One TCB, one endpoint, two CPUs: the caller's CPU owns `queued`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Caller {
        state: ParkState,
        queued_on_own_cpu: bool,
        reply_thread: bool,
        parked: bool,
    }

    impl Caller {
        fn running() -> Self {
            Self {
                state: ParkState::Running,
                queued_on_own_cpu: false,
                reply_thread: false,
                parked: false,
            }
        }

        /// The caller's own `block_current(requested)`.
        fn park(&mut self, requested: ParkState) -> ParkAction {
            let action = park_action(self.state, requested, true);
            match action {
                ParkAction::PublishRequested => {
                    self.state = requested;
                    self.parked = true;
                }
                ParkAction::KeepObserved => self.parked = true,
                ParkAction::ConsumeEarlyWake => {
                    self.state = ParkState::Running;
                    self.queued_on_own_cpu = false;
                }
                ParkAction::Refuse => {}
            }
            action
        }
    }

    /// Remote receiver: `ipc_deposit_and_commit` on a queued CALL.
    fn remote_commit_call(c: &mut Caller) {
        assert_eq!(c.state, ParkState::BlockedOnSend);
        c.state = ParkState::BlockedOnReceive;
        c.reply_thread = true;
    }

    /// Remote server: `reply_leg` -- delivers only to a reply-waiter.
    fn remote_reply(c: &mut Caller) -> bool {
        if c.state == ParkState::BlockedOnReceive && c.reply_thread {
            c.state = ParkState::Ready;
            c.queued_on_own_cpu = true;
            c.reply_thread = false;
            true
        } else {
            c.reply_thread = false; // the discard arm
            false
        }
    }

    #[test]
    fn committed_reply_wait_survives_the_late_send_park() {
        let mut c = Caller::running();
        c.state = ParkState::BlockedOnSend; // door op: queued sender
        remote_commit_call(&mut c); // peer CPU, inside the window
        assert_eq!(c.park(ParkState::BlockedOnSend), ParkAction::KeepObserved);
        assert_eq!(c.state, ParkState::BlockedOnReceive, "reply-wait regressed");
        assert!(remote_reply(&mut c), "reply discarded: caller stranded");
        assert_eq!(c.state, ParkState::Ready);
    }

    #[test]
    fn early_wake_is_consumed_and_the_next_park_really_parks() {
        let mut c = Caller::running();
        // CALL delivered to a waiting receiver; it pairs the caller and
        // replies from another CPU before the caller parks.
        c.state = ParkState::BlockedOnReceive;
        c.reply_thread = true;
        assert!(remote_reply(&mut c));
        assert_eq!(c.park(ParkState::BlockedOnReceive), ParkAction::ConsumeEarlyWake);
        assert_eq!(c.state, ParkState::Running);
        assert!(!c.queued_on_own_cpu, "running thread left on its ready queue");
        assert!(!c.parked);
        // The next wait must park, not return a phantom result.
        c.state = ParkState::BlockedOnReceive;
        c.reply_thread = true;
        assert_eq!(c.park(ParkState::BlockedOnReceive), ParkAction::PublishRequested);
        assert!(c.parked);
    }

    #[test]
    fn pre_existing_classes_are_unchanged() {
        use ParkState::*;
        for req in [BlockedOnSend, BlockedOnReceive, OtherBlocked, Other] {
            for obs in [Running, BlockedOnSend, OtherBlocked] {
                assert_eq!(park_action(obs, req, true), ParkAction::PublishRequested);
            }
            assert_eq!(park_action(Suspended, req, true), ParkAction::KeepObserved);
        }
        // BlockedOnReceive is only kept against a BlockedOnSend request.
        assert_eq!(
            park_action(BlockedOnReceive, BlockedOnReceive, true),
            ParkAction::PublishRequested
        );
        assert_eq!(
            park_action(BlockedOnReceive, OtherBlocked, true),
            ParkAction::PublishRequested
        );
        // An exit park (Other) never consumes a wake; a Ready node on a
        // foreign queue is never unlinked from this one.
        assert_eq!(park_action(Ready, Other, true), ParkAction::Refuse);
        assert_eq!(park_action(Ready, BlockedOnReceive, false), ParkAction::Refuse);
        assert_eq!(park_action(Other, Other, true), ParkAction::PublishRequested);
        assert_eq!(park_action(Other, BlockedOnSend, true), ParkAction::Refuse);
    }

    #[test]
    fn production_park_routes_through_the_model() {
        let src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
        let start = src.find("fn block_current_inner(").expect("block_current_inner");
        let len = src[start..]
            .find("fn park_state_of(")
            .expect("park_state_of follows block_current_inner");
        let body = &src[start..start + len];
        assert!(body.contains("placement::park_action("));
        assert!(body.contains("remove_from_ready_queues_inner(&mut q, cur_idx)"));
    }

    /// The delivered-CALL door, with the server on another CPU replying
    /// at the worst instant: right after the wake, before the door's own
    /// reply-link write and park.
    fn delivered_call(publish_before_wake: bool) -> (Caller, bool) {
        let mut c = Caller::running();
        if publish_before_wake && call_reply_wait_publishable(true, true, true, true) {
            c.state = ParkState::BlockedOnReceive;
            c.reply_thread = true;
        }
        // wake(server) -> server replies on its own CPU now.
        let delivered = remote_reply(&mut c);
        // The door resumes: reply link, then park.
        c.reply_thread = true;
        c.park(ParkState::BlockedOnReceive);
        if c.state == ParkState::Running {
            c.reply_thread = false; // ConsumeEarlyWake's link clear
        }
        (c, delivered)
    }

    #[test]
    fn delivered_call_reply_survives_a_remote_fast_reply() {
        let (old, old_delivered) = delivered_call(false);
        assert!(!old_delivered, "pre-fix ordering must model the discard");
        assert!(old.parked && old.state == ParkState::BlockedOnReceive, "stranded");

        let (c, delivered) = delivered_call(true);
        assert!(delivered, "reply discarded");
        assert!(!c.parked && c.state == ParkState::Running && !c.reply_thread);
        assert!(!c.queued_on_own_cpu);
    }

    #[test]
    fn reply_wait_publish_is_narrow() {
        assert!(call_reply_wait_publishable(true, true, true, true));
        for i in 0..15u8 {
            let b = |k: u8| i & (1 << k) != 0;
            assert!(!call_reply_wait_publishable(b(0), b(1), b(2), b(3)));
        }
    }

    #[test]
    fn round_robin_placement_spreads_over_online_cpus() {
        use super::next_round_robin_cpu;
        let all = |_: usize| true;
        let picks: Vec<usize> = (0..8).map(|t| next_round_robin_cpu(t, all)).collect();
        assert_eq!(picks, vec![0, 1, 2, 3, 0, 1, 2, 3]);
        // CPU 2 offline: it is skipped, nobody else starves.
        let no2 = |c: usize| c != 2;
        let picks: Vec<usize> = (0..6).map(|t| next_round_robin_cpu(t, no2)).collect();
        assert_eq!(picks, vec![0, 1, 3, 0, 1, 3]);
        // Nothing online (pre-SMP): the BSP.
        assert_eq!(next_round_robin_cpu(5, |_| false), 0);
    }
}
