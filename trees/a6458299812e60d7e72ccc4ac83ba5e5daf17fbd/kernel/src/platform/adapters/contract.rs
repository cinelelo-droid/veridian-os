//! Static-dispatch adapter contract.
//!
//! Adapters parse source-specific bytes and return an immutable
//! [`AdapterOutput`] atomically. They never accept a caller-owned builder
//! and never mutate a `PlatformGraphBuilder` (merge is P2-R1).

use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::fragment::{AdapterFragment, FragmentId};
use crate::platform::FirmwareSource;

/// Emission counters produced by a successful adapter run.
///
/// Counters use checked arithmetic at the call site. Overflow is reported as
/// [`AdapterError::CounterOverflow`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AdapterReport {
    /// Nodes newly inserted into the fragment builder.
    pub nodes_emitted: u32,
    /// Nodes that reused an existing local fragment handle.
    pub nodes_reused: u32,
    /// Relations newly inserted into the fragment builder.
    pub relations_emitted: u32,
}

impl AdapterReport {
    /// Increments `nodes_emitted` with checked overflow.
    pub fn record_node_emitted(&mut self) -> Result<()> {
        self.nodes_emitted = self
            .nodes_emitted
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        Ok(())
    }

    /// Increments `nodes_reused` with checked overflow.
    pub fn record_node_reused(&mut self) -> Result<()> {
        self.nodes_reused = self
            .nodes_reused
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        Ok(())
    }

    /// Increments `relations_emitted` with checked overflow.
    pub fn record_relation_emitted(&mut self) -> Result<()> {
        self.relations_emitted = self
            .relations_emitted
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        Ok(())
    }
}

/// Immutable result of a successful complete adaptation.
///
/// On success the adapter returns a finalized fragment plus a report.
/// On error no builder, fragment, or partial state is accessible to the caller.
pub struct AdapterOutput<const MAX_NODES: usize, const MAX_RELATIONS: usize> {
    fragment: AdapterFragment<MAX_NODES, MAX_RELATIONS>,
    report: AdapterReport,
}

impl<const MAX_NODES: usize, const MAX_RELATIONS: usize> AdapterOutput<MAX_NODES, MAX_RELATIONS> {
    /// Builds an output from a finalized fragment and report.
    ///
    /// Intended for adapter implementations after a successful `finalize`.
    pub(crate) const fn new(
        fragment: AdapterFragment<MAX_NODES, MAX_RELATIONS>,
        report: AdapterReport,
    ) -> Self {
        AdapterOutput { fragment, report }
    }

    /// Borrowed immutable fragment produced by the adaptation.
    pub const fn fragment(&self) -> &AdapterFragment<MAX_NODES, MAX_RELATIONS> {
        &self.fragment
    }

    /// Borrowed emission report.
    pub const fn report(&self) -> &AdapterReport {
        &self.report
    }

    /// Consumes the output into its parts.
    pub fn into_parts(self) -> (AdapterFragment<MAX_NODES, MAX_RELATIONS>, AdapterReport) {
        (self.fragment, self.report)
    }
}

/// Contract for a firmware/discovery description adapter.
///
/// Static dispatch is deliberate: implementations are monomorphized and must
/// not require object safety, `dyn`, `Box`, or trait objects.
///
/// A successful `adapt` creates its own builder internally, finalizes it, and
/// returns [`AdapterOutput`]. A failed adaptation exposes no partial fragment.
pub trait PlatformDescriptionAdapter<I> {
    /// Firmware source this adapter claims to produce.
    fn source(&self) -> FirmwareSource;

    /// Parses `input` and returns a finalized fragment plus report atomically.
    ///
    /// The adapter owns builder construction. Callers never supply a builder
    /// and cannot finalize partial emission after an error.
    fn adapt<const MAX_NODES: usize, const MAX_RELATIONS: usize>(
        &self,
        fragment_id: FragmentId,
        input: I,
    ) -> Result<AdapterOutput<MAX_NODES, MAX_RELATIONS>>;
}
