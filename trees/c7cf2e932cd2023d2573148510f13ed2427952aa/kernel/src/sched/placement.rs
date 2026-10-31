//! Scheduler placement invariants shared by scheduler entry points.
//!
//! This module is deliberately allocation- and hardware-free so its boundary
//! checks can be exercised by the host invariant harness.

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
