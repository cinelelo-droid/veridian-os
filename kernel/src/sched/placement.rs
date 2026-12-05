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
    /// Occupant generation at request time. Slot reuse cannot validate a late
    /// message against the new occupant.
    pub tcb_generation: u64,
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
        Self::new_identified(message_id, tcb_id, 0, source_cpu, destination_cpu)
    }

    pub const fn new_identified(
        message_id: u64,
        tcb_id: usize,
        tcb_generation: u64,
        source_cpu: usize,
        destination_cpu: usize,
    ) -> Self {
        let sequence = message_id;
        let checksum = message_id
            ^ (tcb_id as u64).wrapping_mul(0x9e37_79b9)
            ^ tcb_generation.rotate_left(29)
            ^ ((source_cpu as u64) << 16)
            ^ ((destination_cpu as u64) << 32)
            ^ sequence.rotate_left(17);
        Self {
            message_id,
            tcb_id,
            tcb_generation,
            source_cpu,
            destination_cpu,
            sequence,
            generation: 0,
            checksum,
        }
    }

    pub const fn for_tcb(
        tcb_id: usize,
        tcb_generation: u64,
        source_cpu: usize,
        destination_cpu: usize,
        local_sequence: u64,
    ) -> Self {
        Self::new_identified(
            ((tcb_id as u64) << 32) | local_sequence,
            tcb_id,
            tcb_generation,
            source_cpu,
            destination_cpu,
        )
    }

    pub const fn checksum_is_valid(self) -> bool {
        self.checksum
            == self.message_id
                ^ (self.tcb_id as u64).wrapping_mul(0x9e37_79b9)
                ^ self.tcb_generation.rotate_left(29)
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
        let message =
            MigrationMessage::new_identified(message_id, self.tcb_id, 0, source, destination);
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
