//! Bounded logical-processor topology for platform policy.
//!
//! The topology is deliberately independent of APIC, GIC, SMP startup, and
//! other hardware mechanisms. It records only the logical processor identities
//! that the active platform description permits policy to target.

use crate::platform::error::{PlatformError, Result};

/// A stable logical-processor identity used by platform policy.
///
/// The value is an abstract topology identity, not a hardware register value.
/// Hardware-specific adapters map this identity to their own processor
/// numbering outside the platform model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LogicalProcessor(u32);

impl LogicalProcessor {
    /// Construct a logical-processor identity.
    #[must_use]
    pub const fn new(index: u32) -> Self {
        Self(index)
    }

    /// Return the portable logical-processor index.
    #[must_use]
    pub const fn index(self) -> u32 {
        self.0
    }
}

/// A fixed-capacity set of logical processors present in the active topology.
///
/// The storage is an array of optional entries, so construction and membership
/// checks never allocate and have deterministic upper bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpuTopology<const MAX_PROCESSORS: usize> {
    processors: [Option<LogicalProcessor>; MAX_PROCESSORS],
    count: usize,
}

impl<const MAX_PROCESSORS: usize> CpuTopology<MAX_PROCESSORS> {
    /// Construct an empty topology.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            processors: [None; MAX_PROCESSORS],
            count: 0,
        }
    }

    /// Return the number of processors in the topology.
    #[must_use]
    pub const fn processor_count(self) -> usize {
        self.count
    }

    /// Add a logical processor, rejecting duplicates and capacity overflow.
    pub fn add_processor(&mut self, processor: LogicalProcessor) -> Result<()> {
        if self.contains(processor) {
            return Err(PlatformError::DuplicateProcessor);
        }
        let slot = self
            .processors
            .iter_mut()
            .find(|entry| entry.is_none())
            .ok_or(PlatformError::ProcessorCapacityExceeded)?;
        *slot = Some(processor);
        self.count += 1;
        Ok(())
    }

    /// Return whether the topology contains the supplied logical processor.
    #[must_use]
    pub fn contains(&self, processor: LogicalProcessor) -> bool {
        self.processors
            .iter()
            .flatten()
            .any(|candidate| *candidate == processor)
    }

    /// Iterate over processors in insertion order without allocating.
    pub fn iter(&self) -> impl Iterator<Item = LogicalProcessor> + '_ {
        self.processors.iter().flatten().copied()
    }
}

impl<const MAX_PROCESSORS: usize> Default for CpuTopology<MAX_PROCESSORS> {
    fn default() -> Self {
        Self::new()
    }
}
