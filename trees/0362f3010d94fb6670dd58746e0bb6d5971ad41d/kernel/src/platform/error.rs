//! Explicit, stable, comparable error types.
//!
//! Per spec: no `panic!`, `unwrap()`, or `expect()` on normal library paths.
//! All failures return these errors. Errors are deterministic.

use core::fmt;

/// Result alias used throughout the crate.
pub type Result<T> = core::result::Result<T, PlatformError>;

/// All errors that the platform model can return.
///
/// These are deliberately exhaustive and stable.
/// New variants may be added in future phases but existing discriminants
/// and semantics must remain compatible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformError {
    // Capacity
    /// The node capacity of the graph has been exhausted.
    NodeCapacityExceeded,
    /// The relation capacity of the graph has been exhausted.
    RelationCapacityExceeded,
    /// `MAX_NODES` exceeds the number of slots representable by the `u16`
    /// field of `NodeId` (more than 65_536 slots).
    UnsupportedNodeCapacity,

    // Identifiers and handles
    /// The provided NodeId is not a valid handle for this graph.
    InvalidNodeId,
    /// The NodeId refers to a slot that was reused (stale generation).
    StaleNodeHandle,
    /// The provided NodeId belongs to a different graph/builder.
    ForeignNodeId,

    // Node existence / duplication
    /// A node with the given semantic key already exists (policy dependent).
    DuplicateNode,
    /// A node with a conflicting semantic key was supplied.
    ConflictingNode,
    /// The referenced node does not exist.
    NodeNotFound,
    /// The NodeId is valid and live, but does not have the NodeKind required by the query.
    UnexpectedNodeKind,

    // Relations
    /// A relation of this kind already exists between the same pair.
    DuplicateRelation,
    /// The relation is semantically incompatible with the node kinds involved.
    IncompatibleRelation,
    /// One or both endpoints of the relation do not exist.
    PendingRelation,
    /// A self-edge was supplied where it is not permitted for this kind.
    SelfRelationForbidden,
    /// A cycle would be introduced in a hierarchical relation.
    HierarchicalCycle,
    /// Multiple parents were supplied for a node that allows only one.
    MultipleParentsForbidden,

    // Properties and values
    /// A numeric property (address, length, etc.) overflowed.
    AddressOverflow,
    /// An interval was empty (length == 0) where a positive length is required.
    EmptyInterval,
    /// Two memory regions overlap in a way forbidden by policy.
    InvalidMemoryOverlap,
    /// A PCI BDF (bus/device/function) is out of range.
    InvalidPciBdf,
    /// A required or supplied property value is invalid for its kind.
    InvalidProperty,
    /// A bitmask or capability set contains bits that are invalid in this context.
    InvalidBitmask,

    // Graph state
    /// Attempted mutation after the graph was finalized.
    MutationAfterFinalize,
    /// The graph has not been finalized.
    NotFinalized,
    /// Finalization failed because the structure is invalid.
    FinalizationFailed,
    /// Canonicalization produced an inconsistent result.
    CanonicalizationFailure,

    // General
    /// A platform-level inconsistency was detected.
    InconsistentModel,
    /// An operation is not permitted in the current state.
    InvalidOperation,

    // Interrupt routing
    /// The bounded interrupt-route table has no free slot.
    InterruptRouteCapacityExceeded,
    /// A source is already registered in the interrupt-route table.
    DuplicateInterruptSource,
    /// No route exists for the requested interrupt source.
    InterruptRouteNotFound,
    /// A processor/vector pair is already owned by another route.
    VectorCollision,
    /// A route targets a logical processor absent from the active topology.
    InvalidProcessor,
    /// The bounded logical-processor topology has no free slot.
    ProcessorCapacityExceeded,
    /// A logical processor is already present in the topology.
    DuplicateProcessor,

    // Static device and IOMMU topology
    /// The bounded device tree has no free device slot.
    DeviceCapacityExceeded,
    /// A device identity is already registered in the device tree.
    DuplicateDevice,
    /// The bounded IOMMU table has no free unit slot.
    IommuCapacityExceeded,
    /// An IOMMU unit identifier is already registered.
    DuplicateIommuUnit,
    /// An IOMMU scope overlaps another registered scope.
    IommuScopeCollision,
}

impl fmt::Display for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlatformError::NodeCapacityExceeded => write!(f, "node capacity exceeded"),
            PlatformError::RelationCapacityExceeded => write!(f, "relation capacity exceeded"),
            PlatformError::UnsupportedNodeCapacity => {
                write!(f, "node capacity is not representable by NodeId")
            }
            PlatformError::InvalidNodeId => write!(f, "invalid node id"),
            PlatformError::StaleNodeHandle => write!(f, "stale node handle"),
            PlatformError::ForeignNodeId => write!(f, "foreign node id"),
            PlatformError::DuplicateNode => write!(f, "duplicate node"),
            PlatformError::ConflictingNode => write!(f, "conflicting node"),
            PlatformError::NodeNotFound => write!(f, "node not found"),
            PlatformError::UnexpectedNodeKind => write!(f, "unexpected node kind"),
            PlatformError::DuplicateRelation => write!(f, "duplicate relation"),
            PlatformError::IncompatibleRelation => write!(f, "incompatible relation"),
            PlatformError::PendingRelation => write!(f, "pending relation (endpoint missing)"),
            PlatformError::SelfRelationForbidden => write!(f, "self-relation forbidden"),
            PlatformError::HierarchicalCycle => write!(f, "hierarchical cycle detected"),
            PlatformError::MultipleParentsForbidden => write!(f, "multiple parents forbidden"),
            PlatformError::AddressOverflow => write!(f, "address arithmetic overflow"),
            PlatformError::EmptyInterval => write!(f, "empty interval (length must be > 0)"),
            PlatformError::InvalidMemoryOverlap => write!(f, "invalid memory region overlap"),
            PlatformError::InvalidPciBdf => {
                write!(f, "invalid PCI BDF (device > 31 or function > 7)")
            }
            PlatformError::InvalidProperty => write!(f, "invalid property value"),
            PlatformError::InvalidBitmask => write!(f, "invalid bitmask"),
            PlatformError::MutationAfterFinalize => write!(f, "mutation after finalize"),
            PlatformError::NotFinalized => write!(f, "graph not finalized"),
            PlatformError::FinalizationFailed => write!(f, "finalization failed"),
            PlatformError::CanonicalizationFailure => write!(f, "canonicalization failure"),
            PlatformError::InconsistentModel => write!(f, "inconsistent model"),
            PlatformError::InvalidOperation => write!(f, "invalid operation"),
            PlatformError::InterruptRouteCapacityExceeded => {
                write!(f, "interrupt route capacity exceeded")
            }
            PlatformError::DuplicateInterruptSource => {
                write!(f, "interrupt source already routed")
            }
            PlatformError::InterruptRouteNotFound => write!(f, "interrupt route not found"),
            PlatformError::VectorCollision => write!(f, "interrupt vector collision"),
            PlatformError::InvalidProcessor => write!(f, "invalid logical processor"),
            PlatformError::ProcessorCapacityExceeded => {
                write!(f, "logical processor capacity exceeded")
            }
            PlatformError::DuplicateProcessor => write!(f, "logical processor already present"),
            PlatformError::DeviceCapacityExceeded => write!(f, "device capacity exceeded"),
            PlatformError::DuplicateDevice => write!(f, "device identity already registered"),
            PlatformError::IommuCapacityExceeded => write!(f, "IOMMU capacity exceeded"),
            PlatformError::DuplicateIommuUnit => write!(f, "IOMMU unit already registered"),
            PlatformError::IommuScopeCollision => write!(f, "IOMMU scope collision"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    extern crate std;
    use std::format;

    #[test]
    fn errors_are_copy_eq_and_deterministic() {
        let e1 = PlatformError::NodeCapacityExceeded;
        let e2 = e1;
        assert_eq!(e1, e2);
        assert_eq!(e1 as u8, PlatformError::NodeCapacityExceeded as u8);
    }

    #[test]
    fn display_does_not_panic() {
        let _ = format!("{}", PlatformError::HierarchicalCycle);
        let _ = format!("{}", PlatformError::InvalidPciBdf);
    }
}
