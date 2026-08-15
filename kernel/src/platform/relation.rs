//! Explicit relations between nodes.
//!
//! Relations carry the semantics. We avoid duplicating the same fact
//! both in node fields and in relations unless performance demands it
//! (not the case in P0/P1).

use crate::platform::id::NodeId;
use crate::platform::node::NodeKind;
use core::fmt;

/// Kinds of relations in the platform graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RelationKind {
    /// Numa contains Cpu/MemoryRegion/Device/Iommu; Bus contains subordinate Bus/Device;
    /// Firmware contains subordinate Firmware. Exact inverse of ChildOf.
    Contains,
    /// The inverse of Contains: Cpu/MemoryRegion/Device/Iommu belongs to Numa;
    /// subordinate Bus/Device belongs to Bus; subordinate Firmware belongs to Firmware.
    /// Derived directly from the Contains matrix (exact inverse).
    ChildOf,
    /// Device or subordinate bus is attached to a bus.
    AttachedToBus,
    /// CPU, memory region, device, or IOMMU belongs to a NUMA domain.
    BelongsToNuma,
    /// CPU, device, timer, bus, or IOMMU is served by an interrupt domain.
    ServedByInterruptDomain,
    /// DMA traffic associated with a device or bus is managed by an IOMMU.
    ManagedByIommu,
    /// A device or firmware object is backed by a memory region.
    BackedByMemory,
    /// A node (except Firmware) was described / discovered via this firmware object.
    /// Firmware source is explicitly rejected.
    DescribedByFirmware,
    /// Two nodes of the exact same kind (different IDs) are aliases for the same logical entity.
    /// Self-edges are forbidden at a higher level.
    AliasOf,
}

/// A directed relation from source to target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Relation {
    /// Semantic kind of the edge (compatibility matrix applies at insertion).
    pub kind: RelationKind,
    /// Origin endpoint; must belong to the same graph as `target`.
    pub source: NodeId,
    /// Destination endpoint; must belong to the same graph as `source`.
    pub target: NodeId,
    /// Reserved extension bits. Must be zero in P1.
    pub flags: u16,
}

impl Relation {
    /// Constructs a directed relation with `flags = 0`.
    ///
    /// Does not validate kind compatibility or endpoint ownership; the
    /// builder and structural validation enforce those contracts.
    pub fn new(kind: RelationKind, source: NodeId, target: NodeId) -> Self {
        Relation {
            kind,
            source,
            target,
            flags: 0,
        }
    }

    /// True if this is a self-edge.
    pub fn is_self_edge(&self) -> bool {
        self.source == self.target && !self.source.is_invalid()
    }
}

impl fmt::Display for Relation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}({} -> {})", self.kind, self.source, self.target)
    }
}

/// Returns whether `kind` is allowed from `source` to `target`.
///
/// This is a thin wrapper delegating to the central matrix on `RelationKind`.
pub fn is_relation_compatible(kind: RelationKind, source: NodeKind, target: NodeKind) -> bool {
    kind.accepts(source, target)
}

impl RelationKind {
    /// Private helper: returns whether `parent` may directly contain `child`
    /// under the Contains relation. Used to derive ChildOf as the exact inverse.
    const fn contains_accepts(parent: NodeKind, child: NodeKind) -> bool {
        matches!(
            (parent, child),
            (NodeKind::Numa, NodeKind::Cpu)
                | (NodeKind::Numa, NodeKind::MemoryRegion)
                | (NodeKind::Numa, NodeKind::Device)
                | (NodeKind::Numa, NodeKind::Iommu)
                | (NodeKind::Bus, NodeKind::Bus)
                | (NodeKind::Bus, NodeKind::Device)
                | (NodeKind::Firmware, NodeKind::Firmware)
        )
    }

    /// Returns true if a relation of this kind may exist from a node of kind
    /// `source` to a node of kind `target`.
    ///
    /// This is the single central authority for the strict relation compatibility
    /// matrix (P1-R2A). All call sites (builder, validation) must use this.
    ///
    /// The matrix is conservative and explicit. No wildcards.
    pub const fn accepts(self, source: NodeKind, target: NodeKind) -> bool {
        match self {
            RelationKind::AttachedToBus => matches!(
                (source, target),
                (NodeKind::Device, NodeKind::Bus) | (NodeKind::Bus, NodeKind::Bus)
            ),
            RelationKind::BelongsToNuma => matches!(
                (source, target),
                (NodeKind::Cpu, NodeKind::Numa)
                    | (NodeKind::MemoryRegion, NodeKind::Numa)
                    | (NodeKind::Device, NodeKind::Numa)
                    | (NodeKind::Iommu, NodeKind::Numa)
            ),
            RelationKind::ServedByInterruptDomain => matches!(
                (source, target),
                (NodeKind::Cpu, NodeKind::InterruptDomain)
                    | (NodeKind::Device, NodeKind::InterruptDomain)
                    | (NodeKind::Timer, NodeKind::InterruptDomain)
                    | (NodeKind::Bus, NodeKind::InterruptDomain)
                    | (NodeKind::Iommu, NodeKind::InterruptDomain)
            ),
            RelationKind::ManagedByIommu => matches!(
                (source, target),
                (NodeKind::Device, NodeKind::Iommu) | (NodeKind::Bus, NodeKind::Iommu)
            ),
            RelationKind::BackedByMemory => matches!(
                (source, target),
                (NodeKind::Device, NodeKind::MemoryRegion)
                    | (NodeKind::Firmware, NodeKind::MemoryRegion)
            ),
            RelationKind::DescribedByFirmware => {
                // Firmware as source is rejected (see Fase.md 5.6)
                if matches!((source, target), (NodeKind::Firmware, NodeKind::Firmware)) {
                    false
                } else {
                    matches!(target, NodeKind::Firmware)
                }
            }
            RelationKind::AliasOf => {
                // Same kind only; self-edges rejected separately in builder/validation.
                matches!(
                    (source, target),
                    (NodeKind::Cpu, NodeKind::Cpu)
                        | (NodeKind::MemoryRegion, NodeKind::MemoryRegion)
                        | (NodeKind::Numa, NodeKind::Numa)
                        | (NodeKind::InterruptDomain, NodeKind::InterruptDomain)
                        | (NodeKind::Timer, NodeKind::Timer)
                        | (NodeKind::Bus, NodeKind::Bus)
                        | (NodeKind::Device, NodeKind::Device)
                        | (NodeKind::Iommu, NodeKind::Iommu)
                        | (NodeKind::Firmware, NodeKind::Firmware)
                )
            }
            RelationKind::Contains => Self::contains_accepts(source, target),
            RelationKind::ChildOf => Self::contains_accepts(target, source),
        }
    }
}

/// Returns true if the relation kind forms a hierarchy that must be acyclic.
pub fn is_hierarchical(kind: RelationKind) -> bool {
    kind.is_hierarchical()
}

impl RelationKind {
    /// Returns true if the relation kind forms a structural hierarchy
    /// (parent/child containment or bus attachment) that must be acyclic.
    pub const fn is_hierarchical(self) -> bool {
        matches!(
            self,
            RelationKind::Contains | RelationKind::ChildOf | RelationKind::AttachedToBus
        )
    }
}

/// Converts a hierarchical relation into its canonical (parent, child) direction
/// regardless of how it was expressed (Contains vs ChildOf vs AttachedToBus).
///
/// Returns None for non-hierarchical relations.
///
/// Semantics:
/// - Contains(parent, child) => (parent, child)
/// - ChildOf(child, parent) => (parent, child)
/// - AttachedToBus(attached, bus) => (bus, attached)
pub fn hierarchical_edge(relation: &Relation) -> Option<(NodeId, NodeId)> {
    if !relation.kind.is_hierarchical() {
        return None;
    }
    match relation.kind {
        RelationKind::Contains => Some((relation.source, relation.target)),
        RelationKind::ChildOf => Some((relation.target, relation.source)),
        RelationKind::AttachedToBus => Some((relation.target, relation.source)),
        _ => None,
    }
}

// -----------------------------------------------------------------------------
// Singular relation families for cardinality (P1-R2B)
// Internal only — not public API.
// -----------------------------------------------------------------------------

/// Internal classification of singular-parent relation families.
/// A subject may have at most one authority per family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SingularRelationFamily {
    /// NUMA domain parent for Cpu / MemoryRegion / Device / Iommu.
    NumaParent,
    /// Bus parent (or attachment point) for Device or subordinate Bus.
    BusParent,
    /// Firmware parent for subordinate Firmware nodes.
    FirmwareParent,
    /// IOMMU manager for Device or Bus.
    IommuManager,
}

/// Normalized representation of a singular binding after collapsing
/// equivalent syntaxes (Contains / ChildOf / BelongsToNuma / AttachedToBus / ManagedByIommu).
///
/// `subject` is the node being governed (the one that must have <=1 authority).
/// `authority` is the governing parent/manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SingularBinding {
    pub family: SingularRelationFamily,
    pub subject: NodeId,
    pub authority: NodeId,
}

/// Returns a normalized SingularBinding if the relation expresses a
/// singular-parent constraint (one authority per family per subject).
///
/// This is the single central normalizer. It must only be called on
/// relations that have already passed the compatibility matrix.
///
/// Non-singular relations (ServedByInterruptDomain, BackedByMemory,
/// DescribedByFirmware, AliasOf) and non-parent Contains/ChildOf return None.
pub(crate) fn singular_binding(
    relation: &Relation,
    source_kind: NodeKind,
    target_kind: NodeKind,
) -> Option<SingularBinding> {
    match relation.kind {
        RelationKind::BelongsToNuma => {
            if is_numa_subject(source_kind) {
                Some(SingularBinding {
                    family: SingularRelationFamily::NumaParent,
                    subject: relation.source,
                    authority: relation.target,
                })
            } else {
                None
            }
        }
        RelationKind::AttachedToBus => {
            if is_bus_subject(source_kind) {
                Some(SingularBinding {
                    family: SingularRelationFamily::BusParent,
                    subject: relation.source,
                    authority: relation.target,
                })
            } else {
                None
            }
        }
        RelationKind::ManagedByIommu => {
            if is_iommu_managed_subject(source_kind) {
                Some(SingularBinding {
                    family: SingularRelationFamily::IommuManager,
                    subject: relation.source,
                    authority: relation.target,
                })
            } else {
                None
            }
        }
        RelationKind::Contains => {
            // parent (source) contains child (target) => authority = source, subject = target
            match source_kind {
                NodeKind::Numa if is_numa_subject(target_kind) => Some(SingularBinding {
                    family: SingularRelationFamily::NumaParent,
                    subject: relation.target,
                    authority: relation.source,
                }),
                NodeKind::Bus if is_bus_subject(target_kind) => Some(SingularBinding {
                    family: SingularRelationFamily::BusParent,
                    subject: relation.target,
                    authority: relation.source,
                }),
                NodeKind::Firmware if target_kind == NodeKind::Firmware => Some(SingularBinding {
                    family: SingularRelationFamily::FirmwareParent,
                    subject: relation.target,
                    authority: relation.source,
                }),
                _ => None,
            }
        }
        RelationKind::ChildOf => {
            // child (source) child-of parent (target) => subject = source, authority = target
            match target_kind {
                NodeKind::Numa if is_numa_subject(source_kind) => Some(SingularBinding {
                    family: SingularRelationFamily::NumaParent,
                    subject: relation.source,
                    authority: relation.target,
                }),
                NodeKind::Bus if is_bus_subject(source_kind) => Some(SingularBinding {
                    family: SingularRelationFamily::BusParent,
                    subject: relation.source,
                    authority: relation.target,
                }),
                NodeKind::Firmware if source_kind == NodeKind::Firmware => Some(SingularBinding {
                    family: SingularRelationFamily::FirmwareParent,
                    subject: relation.source,
                    authority: relation.target,
                }),
                _ => None,
            }
        }
        // Non-singular families: multiple authorities are legitimate.
        RelationKind::ServedByInterruptDomain
        | RelationKind::BackedByMemory
        | RelationKind::DescribedByFirmware
        | RelationKind::AliasOf => None,
    }
}

#[inline]
const fn is_numa_subject(k: NodeKind) -> bool {
    matches!(
        k,
        NodeKind::Cpu | NodeKind::MemoryRegion | NodeKind::Device | NodeKind::Iommu
    )
}

#[inline]
const fn is_bus_subject(k: NodeKind) -> bool {
    matches!(k, NodeKind::Device | NodeKind::Bus)
}

#[inline]
const fn is_iommu_managed_subject(k: NodeKind) -> bool {
    matches!(k, NodeKind::Device | NodeKind::Bus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn self_edge_detection() {
        let id = crate::platform::id::NodeId::new(crate::platform::GraphId::new(0), 1, 1);
        let r = Relation::new(RelationKind::AliasOf, id, id);
        assert!(r.is_self_edge());
    }

    #[test]
    fn compatibility_table_is_central() {
        assert!(is_relation_compatible(
            RelationKind::BelongsToNuma,
            NodeKind::Cpu,
            NodeKind::Numa
        ));
        // MemoryRegion -> Numa is explicitly allowed per the matrix.
        assert!(is_relation_compatible(
            RelationKind::BelongsToNuma,
            NodeKind::MemoryRegion,
            NodeKind::Numa
        ));
    }

    #[test]
    fn hierarchical_edge_normalizes_directions() {
        let g = crate::platform::GraphId::new(1);
        let p = crate::platform::id::NodeId::new(g, 0, 1);
        let c = crate::platform::id::NodeId::new(g, 1, 1);
        let bus = crate::platform::id::NodeId::new(g, 2, 1);
        let dev = crate::platform::id::NodeId::new(g, 3, 1);

        // Contains: source parent -> target child
        let r1 = Relation::new(RelationKind::Contains, p, c);
        assert_eq!(hierarchical_edge(&r1), Some((p, c)));

        // ChildOf: source child -> target parent  => normalized parent,child
        let r2 = Relation::new(RelationKind::ChildOf, c, p);
        assert_eq!(hierarchical_edge(&r2), Some((p, c)));

        // AttachedToBus: source device -> target bus => bus -> device
        let r3 = Relation::new(RelationKind::AttachedToBus, dev, bus);
        assert_eq!(hierarchical_edge(&r3), Some((bus, dev)));

        // Non-hierarchical never produces edge
        let r4 = Relation::new(RelationKind::BelongsToNuma, c, p);
        assert_eq!(hierarchical_edge(&r4), None);
        let r5 = Relation::new(RelationKind::ManagedByIommu, dev, bus);
        assert_eq!(hierarchical_edge(&r5), None);
    }

    #[test]
    fn is_hierarchical_only_for_structural() {
        assert!(RelationKind::Contains.is_hierarchical());
        assert!(RelationKind::ChildOf.is_hierarchical());
        assert!(RelationKind::AttachedToBus.is_hierarchical());
        assert!(!RelationKind::BelongsToNuma.is_hierarchical());
        assert!(!RelationKind::ManagedByIommu.is_hierarchical());
        assert!(!RelationKind::AliasOf.is_hierarchical());
    }
}
