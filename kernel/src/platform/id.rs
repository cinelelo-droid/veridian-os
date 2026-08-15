//! Typed NodeId with generation for stale-handle detection.
//!
//! Per spec:
//! - No raw indices exposed publicly.
//! - Explicitly representable invalid ID.
//! - Stale handle detection.
//! - No silent conversions.
//! - `usize` never appears in public platform data.

use core::fmt;
use core::hash::Hash;

/// Explicit graph identity. The owner of a graph must assign distinct GraphIds
/// to simultaneously live graphs. GraphId is **not** part of canonical snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GraphId(pub u32);

impl GraphId {
    /// Constructs a graph identity from a numeric tag chosen by the owner.
    ///
    /// Distinct live graphs must receive distinct values; the model does not
    /// allocate graph IDs itself.
    pub const fn new(id: u32) -> Self {
        GraphId(id)
    }

    /// Sentinel graph identity used only by the invalid [`NodeId`] handle.
    ///
    /// Do not assign this value to a real graph.
    pub const fn invalid() -> Self {
        GraphId(u32::MAX)
    }
}

/// Generation counter used to detect reuse of a slot.
/// Starts at 1 for valid handles. 0 is reserved for the invalid sentinel.
pub const INVALID_GENERATION: u16 = 0;

/// Maximum number of node slots representable by the `u16` field of [`NodeId`].
///
/// Indices `0..=65_535` are valid when generation is non-zero. The invalid
/// sentinel remains distinguished by `generation == 0`, not by slot value.
pub const MAX_REPRESENTABLE_NODE_SLOTS: usize = (u16::MAX as usize) + 1;

/// Returns `true` when `capacity` is fully representable by a [`NodeId`] slot.
///
/// Capacities above [`MAX_REPRESENTABLE_NODE_SLOTS`] would truncate on
/// conversion to `u16` and are therefore rejected at construction time.
#[inline]
pub const fn node_capacity_is_representable(capacity: usize) -> bool {
    capacity <= MAX_REPRESENTABLE_NODE_SLOTS
}

/// A typed, generation-protected identifier for a node in a `PlatformGraph`.
///
/// This is the only public way to refer to nodes after insertion.
/// It is `Copy`, `Eq`, `Ord`, but ordering is not semantic identity.
///
/// A NodeId is only valid for the graph that issued it (identified by graph_id).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId {
    graph_id: GraphId,
    /// Internal slot (never exposed as a public index for lookup).
    slot: u16,
    /// Generation. Changes on reuse of the slot.
    generation: u16,
}

impl NodeId {
    /// The single invalid / null handle.
    /// All operations with this handle must fail explicitly.
    pub const INVALID: NodeId = NodeId {
        graph_id: GraphId::invalid(),
        slot: u16::MAX,
        generation: INVALID_GENERATION,
    };

    /// Construct a new valid handle (internal to the crate).
    ///
    /// Only the builder/graph implementation is allowed to call this.
    #[doc(hidden)]
    pub(crate) const fn new(graph_id: GraphId, slot: u16, generation: u16) -> Self {
        debug_assert!(generation != INVALID_GENERATION || slot == u16::MAX);
        NodeId {
            graph_id,
            slot,
            generation,
        }
    }

    /// Returns the graph this NodeId belongs to.
    #[inline]
    pub const fn graph_id(self) -> GraphId {
        self.graph_id
    }

    /// Returns true if this handle is the explicit invalid sentinel.
    #[inline]
    pub const fn is_invalid(self) -> bool {
        self.generation == INVALID_GENERATION
    }

    /// Returns the internal slot. Only for use inside the crate implementation.
    #[inline]
    #[doc(hidden)]
    pub(crate) const fn slot(self) -> u16 {
        self.slot
    }

    /// Returns the generation. Only for use inside the crate implementation.
    #[inline]
    #[doc(hidden)]
    pub(crate) const fn generation(self) -> u16 {
        self.generation
    }

    /// Create an invalid handle for tests (explicit).
    #[cfg(test)]
    pub const fn invalid_for_test() -> Self {
        Self::INVALID
    }
}

impl Default for NodeId {
    fn default() -> Self {
        Self::INVALID
    }
}

impl fmt::Debug for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_invalid() {
            f.write_str("NodeId(INVALID)")
        } else {
            write!(
                f,
                "NodeId(g={}, slot={}, gen={})",
                self.graph_id.0, self.slot, self.generation
            )
        }
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_invalid() {
            write!(f, "<invalid>")
        } else {
            write!(
                f,
                "N{:04x}.{:04x}@g{}",
                self.slot, self.generation, self.graph_id.0
            )
        }
    }
}

// Prevent accidental construction from raw numbers in user code.
mod sealed {
    #[allow(dead_code)]
    pub trait Sealed {}
}
impl sealed::Sealed for NodeId {}

#[cfg(test)]
mod tests {
    use super::*;

    extern crate std;
    use std::format;

    #[test]
    fn invalid_is_explicit_and_detectable() {
        let inv = NodeId::INVALID;
        assert!(inv.is_invalid());
        assert_eq!(inv, NodeId::INVALID);
        assert_ne!(inv, NodeId::new(crate::platform::GraphId::new(0), 0, 1));
    }

    #[test]
    fn valid_handles_are_not_invalid() {
        let h = NodeId::new(crate::platform::GraphId::new(0), 7, 3);
        assert!(!h.is_invalid());
        assert_eq!(h.slot(), 7);
        assert_eq!(h.generation(), 3);
    }

    #[test]
    fn display_is_deterministic() {
        // Display format is public and stable; we do not assert on Debug
        // representation as it is internal and not part of the ownership contract.
        assert_eq!(format!("{}", NodeId::INVALID), "<invalid>");
        let n = NodeId::new(crate::platform::GraphId::new(0), 1, 1);
        assert!(format!("{:?}", n).contains("NodeId("));
    }

    #[test]
    fn ord_is_stable_for_sorting_helpers() {
        let g = crate::platform::GraphId::new(0);
        let a = NodeId::new(g, 0, 1);
        let b = NodeId::new(g, 1, 1);
        let c = NodeId::new(g, 0, 2);
        assert!(a < b);
        assert!(a < c);
    }

    #[test]
    fn graph_identity_distinguishes_equal_slot_and_generation() {
        // Evidence that GraphId ownership is what distinguishes NodeIds,
        // even when slot and generation match. This test may use internal
        // constructors because it lives inside the crate.
        let graph_a = crate::platform::GraphId::new(1);
        let graph_b = crate::platform::GraphId::new(2);

        let node_a = NodeId::new(graph_a, 0, 1);
        let node_b = NodeId::new(graph_b, 0, 1);

        assert_eq!(node_a.slot(), node_b.slot());
        assert_eq!(node_a.generation(), node_b.generation());
        assert_ne!(node_a.graph_id(), node_b.graph_id());
        assert_ne!(node_a, node_b);
    }
}
