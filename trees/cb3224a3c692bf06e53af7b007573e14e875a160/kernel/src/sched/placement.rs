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
