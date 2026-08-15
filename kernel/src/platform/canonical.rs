//! Complete canonical snapshot reconstruction.
//!
//! `PlatformGraph` retains insertion order and stable `NodeId`s after finalize.
//! Canonical order lives only in `CanonicalSnapshot`, derived afterwards.
//!
//! Construction strategy (no heap, no second NodeId→index map):
//! 1. Structural revalidation of the finalized graph
//! 2. Collect full `SemanticNode` forms into the snapshot node array
//! 3. Sort the occupied prefix (`O(N log N)`)
//! 4. Resolve relation endpoints by binary search on the sorted prefix
//! 5. Normalize singular relations via `relation::singular_binding`
//! 6. Sort relations (`O(R log R)`), reject silent loss / duplicates
//!
//! Complexity of the snapshot phase: `O(N log N) + O(R log N) + O(R log R)`.

use crate::platform::error::{PlatformError, Result};
use crate::platform::graph::PlatformGraph;
use crate::platform::relation::{Relation, RelationKind, SingularRelationFamily, singular_binding};
use core::cmp::Ordering;
use core::fmt;

/// Single physical definition of a complete canonical node (no provenance).
pub use crate::platform::node::SemanticNode as CanonicalNode;

/// Normalized relation kind used inside a canonical snapshot.
///
/// Singular families collapse equivalent syntaxes (Contains / ChildOf /
/// BelongsToNuma / AttachedToBus / ManagedByIommu) into one kind with
/// orientation `source = subject`, `target = authority`.
///
/// Non-singular kinds preserve stored direction. In particular, `AliasOf`
/// is **not** treated as symmetric: `AliasOf(A, B)` and `AliasOf(B, A)`
/// remain distinct in the snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CanonicalRelationKind {
    /// NUMA parent binding (subject → authority).
    NumaParent,
    /// Bus parent / attachment binding (subject → authority).
    BusParent,
    /// Firmware parent binding (subject → authority).
    FirmwareParent,
    /// IOMMU manager binding (subject → authority).
    IommuManager,
    /// Non-singular: served by interrupt domain (stored direction).
    ServedByInterruptDomain,
    /// Non-singular: backed by memory (stored direction).
    BackedByMemory,
    /// Non-singular: described by firmware (stored direction).
    DescribedByFirmware,
    /// Non-singular: alias (stored direction; not symmetric in P1).
    AliasOf,
}

/// A relation in the canonical snapshot.
///
/// `source_index` / `target_index` are positions into the ordered
/// `CanonicalNode` sequence of the owning snapshot (not `NodeId`s).
///
/// `flags` is preserved for completeness and future format stability.
/// In P1, structural revalidation rejects non-zero flags before a
/// snapshot is built, so a successful snapshot always has `flags == 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CanonicalRelation {
    /// Normalized relation kind.
    pub kind: CanonicalRelationKind,
    /// Index of the source endpoint in the ordered node sequence.
    pub source_index: u32,
    /// Index of the target endpoint in the ordered node sequence.
    pub target_index: u32,
    /// Relation flags (must be zero on any snapshot from a valid P1 graph).
    pub flags: u16,
}

/// Comparable, complete, order-independent snapshot of a finalized graph.
///
/// Builder capacities are **not** part of the semantic identity: use
/// [`semantically_eq`](Self::semantically_eq) to compare across different
/// const-generic capacities.
///
/// Equality (`PartialEq` / `Eq` / `Ord`) compares only the occupied prefixes.
#[derive(Clone)]
pub struct CanonicalSnapshot<const MAX_NODES: usize, const MAX_RELATIONS: usize> {
    nodes: [Option<CanonicalNode>; MAX_NODES],
    node_count: usize,
    relations: [Option<CanonicalRelation>; MAX_RELATIONS],
    relation_count: usize,
}

impl<const N: usize, const R: usize> CanonicalSnapshot<N, R> {
    /// Derive a complete canonical snapshot from a finalized graph.
    ///
    /// Does not mutate the graph. Structural errors from revalidation are
    /// returned unchanged (not remapped to `CanonicalizationFailure`).
    pub fn from_graph(graph: &PlatformGraph<N, R>) -> Result<Self> {
        if !graph.is_finalized() {
            return Err(PlatformError::NotFinalized);
        }

        // Revalidate autonomously; preserve original structural error kinds.
        crate::platform::validation::validate_structural(graph)?;

        let mut nodes: [Option<CanonicalNode>; N] = [None; N];
        let mut node_count = 0usize;

        for (_id, node) in graph.iter_nodes() {
            if node_count >= N {
                return Err(PlatformError::CanonicalizationFailure);
            }
            nodes[node_count] = Some(node.semantic_form());
            node_count += 1;
        }

        if node_count != graph.node_count() {
            return Err(PlatformError::CanonicalizationFailure);
        }

        // Sort only the occupied prefix (all Some). Deterministic.
        nodes[..node_count].sort_unstable();

        // Adjacent equal entries after sort ⇒ semantic ambiguity in endpoints.
        if node_count >= 2 {
            for i in 0..(node_count - 1) {
                if nodes[i] == nodes[i + 1] {
                    return Err(PlatformError::CanonicalizationFailure);
                }
            }
        }

        let mut relations: [Option<CanonicalRelation>; R] = [None; R];
        let mut relation_count = 0usize;

        for rel in graph.iter_relations() {
            if relation_count >= R {
                return Err(PlatformError::CanonicalizationFailure);
            }
            let crel = map_relation(graph, &nodes, node_count, rel)?;
            relations[relation_count] = Some(crel);
            relation_count += 1;
        }

        if relation_count != graph.relation_count() {
            return Err(PlatformError::CanonicalizationFailure);
        }

        relations[..relation_count].sort_unstable();

        if relation_count >= 2 {
            for i in 0..(relation_count - 1) {
                if relations[i] == relations[i + 1] {
                    return Err(PlatformError::CanonicalizationFailure);
                }
            }
        }

        Ok(CanonicalSnapshot {
            nodes,
            node_count,
            relations,
            relation_count,
        })
    }

    /// Number of canonical nodes in this snapshot.
    pub const fn node_count(&self) -> usize {
        self.node_count
    }

    /// Number of canonical relations in this snapshot.
    pub const fn relation_count(&self) -> usize {
        self.relation_count
    }

    /// Iterate occupied canonical nodes in sorted order.
    pub fn iter_nodes(&self) -> impl Iterator<Item = &CanonicalNode> {
        self.nodes[..self.node_count]
            .iter()
            .filter_map(|n| n.as_ref())
    }

    /// Iterate occupied canonical relations in sorted order.
    pub fn iter_relations(&self) -> impl Iterator<Item = &CanonicalRelation> {
        self.relations[..self.relation_count]
            .iter()
            .filter_map(|r| r.as_ref())
    }

    /// Returns the node at the given sorted index, if in range.
    pub fn node_at(&self, index: usize) -> Option<&CanonicalNode> {
        if index < self.node_count {
            self.nodes[index].as_ref()
        } else {
            None
        }
    }

    /// Returns the relation at the given sorted index, if in range.
    pub fn relation_at(&self, index: usize) -> Option<&CanonicalRelation> {
        if index < self.relation_count {
            self.relations[index].as_ref()
        } else {
            None
        }
    }

    /// Semantic equality across different snapshot capacities.
    ///
    /// Compares the occupied node and relation sequences only.
    /// Capacity constants are not part of the semantics.
    pub fn semantically_eq<const OTHER_N: usize, const OTHER_R: usize>(
        &self,
        other: &CanonicalSnapshot<OTHER_N, OTHER_R>,
    ) -> bool {
        if self.node_count != other.node_count || self.relation_count != other.relation_count {
            return false;
        }
        self.iter_nodes()
            .zip(other.iter_nodes())
            .all(|(a, b)| a == b)
            && self
                .iter_relations()
                .zip(other.iter_relations())
                .all(|(a, b)| a == b)
    }
}

impl<const N: usize, const R: usize> PartialEq for CanonicalSnapshot<N, R> {
    fn eq(&self, other: &Self) -> bool {
        if self.node_count != other.node_count || self.relation_count != other.relation_count {
            return false;
        }
        self.nodes[..self.node_count] == other.nodes[..other.node_count]
            && self.relations[..self.relation_count] == other.relations[..other.relation_count]
    }
}

impl<const N: usize, const R: usize> Eq for CanonicalSnapshot<N, R> {}

impl<const N: usize, const R: usize> PartialOrd for CanonicalSnapshot<N, R> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<const N: usize, const R: usize> Ord for CanonicalSnapshot<N, R> {
    fn cmp(&self, other: &Self) -> Ordering {
        match self.nodes[..self.node_count].cmp(&other.nodes[..other.node_count]) {
            Ordering::Equal => {
                self.relations[..self.relation_count].cmp(&other.relations[..other.relation_count])
            }
            other => other,
        }
    }
}

impl<const N: usize, const R: usize> fmt::Debug for CanonicalSnapshot<N, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CanonicalSnapshot")
            .field("node_count", &self.node_count)
            .field("nodes", &&self.nodes[..self.node_count])
            .field("relation_count", &self.relation_count)
            .field("relations", &&self.relations[..self.relation_count])
            .finish()
    }
}

/// Locate a semantic node in the sorted occupied prefix.
///
/// Indices are converted with checked `u32::try_from` (no silent casts).
fn canonical_node_index<const N: usize>(
    nodes: &[Option<CanonicalNode>; N],
    node_count: usize,
    node: CanonicalNode,
) -> Result<u32> {
    match nodes[..node_count].binary_search(&Some(node)) {
        Ok(index) => u32::try_from(index).map_err(|_| PlatformError::CanonicalizationFailure),
        Err(_) => Err(PlatformError::CanonicalizationFailure),
    }
}

fn family_to_kind(family: SingularRelationFamily) -> CanonicalRelationKind {
    match family {
        SingularRelationFamily::NumaParent => CanonicalRelationKind::NumaParent,
        SingularRelationFamily::BusParent => CanonicalRelationKind::BusParent,
        SingularRelationFamily::FirmwareParent => CanonicalRelationKind::FirmwareParent,
        SingularRelationFamily::IommuManager => CanonicalRelationKind::IommuManager,
    }
}

/// Map one live relation into a complete canonical relation.
///
/// Singular syntaxes are normalized via the central `singular_binding`.
/// Non-singular kinds preserve stored direction. No relation is skipped.
fn map_relation<const N: usize, const R: usize>(
    graph: &PlatformGraph<N, R>,
    nodes: &[Option<CanonicalNode>; N],
    node_count: usize,
    rel: &Relation,
) -> Result<CanonicalRelation> {
    let src_live = graph.get_node(rel.source)?;
    let tgt_live = graph.get_node(rel.target)?;
    let src_kind = src_live.kind();
    let tgt_kind = tgt_live.kind();

    if let Some(bind) = singular_binding(rel, src_kind, tgt_kind) {
        let subject = graph.get_node(bind.subject)?.semantic_form();
        let authority = graph.get_node(bind.authority)?.semantic_form();
        let source_index = canonical_node_index(nodes, node_count, subject)?;
        let target_index = canonical_node_index(nodes, node_count, authority)?;
        return Ok(CanonicalRelation {
            kind: family_to_kind(bind.family),
            source_index,
            target_index,
            flags: rel.flags,
        });
    }

    // Non-singular: map directly and preserve stored direction.
    let kind = match rel.kind {
        RelationKind::ServedByInterruptDomain => CanonicalRelationKind::ServedByInterruptDomain,
        RelationKind::BackedByMemory => CanonicalRelationKind::BackedByMemory,
        RelationKind::DescribedByFirmware => CanonicalRelationKind::DescribedByFirmware,
        RelationKind::AliasOf => CanonicalRelationKind::AliasOf,
        // Hierarchical / singular kinds that failed singular_binding after
        // structural validation passed are an internal inconsistency.
        RelationKind::Contains
        | RelationKind::ChildOf
        | RelationKind::BelongsToNuma
        | RelationKind::AttachedToBus
        | RelationKind::ManagedByIommu => {
            return Err(PlatformError::CanonicalizationFailure);
        }
    };

    let source_index = canonical_node_index(nodes, node_count, src_live.semantic_form())?;
    let target_index = canonical_node_index(nodes, node_count, tgt_live.semantic_form())?;

    Ok(CanonicalRelation {
        kind,
        source_index,
        target_index,
        flags: rel.flags,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::attributes::{
        ArchitectureClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
        InterruptDomainClass, MemoryAttributes, MemoryKind,
    };
    use crate::platform::builder::PlatformGraphBuilder;
    use crate::platform::graph::PlatformGraph;
    use crate::platform::id::GraphId;
    use crate::platform::node::{
        BusNode, CpuNode, DeviceNode, FirmwareNode, InterruptDomainNode, IommuUnitNode,
        MemoryRegionNode, NumaNode, PlatformNode, TimerSourceNode,
    };
    use crate::platform::provenance::{FirmwareSource, Provenance};
    use crate::platform::relation::{Relation, RelationKind};

    #[test]
    fn snapshot_from_empty_finalized_graph() {
        let b: PlatformGraphBuilder<4, 4> =
            PlatformGraphBuilder::try_new(GraphId::new(99)).unwrap();
        let g = b.finalize().unwrap();
        let snap = CanonicalSnapshot::<4, 4>::from_graph(&g).unwrap();
        assert_eq!(snap.node_count(), 0);
        assert_eq!(snap.relation_count(), 0);
    }

    #[test]
    fn from_graph_rejects_not_finalized() {
        let g: PlatformGraph<4, 4> = PlatformGraph::try_new(GraphId::new(1)).unwrap();
        assert_eq!(
            CanonicalSnapshot::<4, 4>::from_graph(&g),
            Err(PlatformError::NotFinalized)
        );
    }

    #[test]
    fn from_graph_detects_inconsistent_node_count() {
        let mut g: PlatformGraph<4, 4> = PlatformGraph::try_new(GraphId::new(2)).unwrap();
        let p = Provenance::synthetic(0, 0);
        let id = g
            .insert_node(PlatformNode::Cpu(CpuNode::new(
                0,
                1,
                EnabledState::Enabled,
                false,
                ArchitectureClass::Synthetic,
                p,
            )))
            .unwrap();
        // Clear the live slot without adjusting node_count.
        g.raw_nodes_mut()[id.slot() as usize] = Default::default();
        g.finalize_internal().unwrap();

        assert_eq!(
            CanonicalSnapshot::<4, 4>::from_graph(&g),
            Err(PlatformError::CanonicalizationFailure)
        );
    }

    #[test]
    fn from_graph_preserves_foreign_endpoint_structural_error() {
        let mut g_a: PlatformGraph<4, 4> = PlatformGraph::try_new(GraphId::new(10)).unwrap();
        let mut g_b: PlatformGraph<4, 4> = PlatformGraph::try_new(GraphId::new(20)).unwrap();
        let p = Provenance::synthetic(0, 0);
        let foreign = g_a
            .insert_node(PlatformNode::Cpu(CpuNode::new(
                0,
                1,
                EnabledState::Enabled,
                false,
                ArchitectureClass::Synthetic,
                p,
            )))
            .unwrap();
        let local = g_b
            .insert_node(PlatformNode::Numa(NumaNode {
                domain_id: 0,
                enabled: EnabledState::Enabled,
                provenance: p,
            }))
            .unwrap();
        // Inject foreign endpoint relation by raw storage (bypasses insert checks).
        {
            let slots = g_b.raw_relations_mut();
            for slot in slots.iter_mut() {
                if slot.is_none() {
                    *slot = Some(Relation::new(RelationKind::BelongsToNuma, foreign, local));
                    break;
                }
            }
        }
        // Keep relation_count consistent with injected occupancy so structural
        // walks see the bad relation (iter_relations scans all Some slots).
        // insert_relation was not used; bump count manually is not available —
        // but iter_relations yields every Some, and validate_structural uses that.
        // relation_count field may be 0 while a Some slot exists: structural still sees it.
        g_b.finalize_internal().unwrap();

        let err = CanonicalSnapshot::<4, 4>::from_graph(&g_b).unwrap_err();
        assert_eq!(err, PlatformError::ForeignNodeId);
    }

    #[test]
    fn from_graph_preserves_invalid_bitmask_for_nonzero_flags() {
        let mut g: PlatformGraph<4, 8> = PlatformGraph::try_new(GraphId::new(30)).unwrap();
        let p = Provenance::synthetic(0, 0);
        let cpu = g
            .insert_node(PlatformNode::Cpu(CpuNode::new(
                0,
                1,
                EnabledState::Enabled,
                false,
                ArchitectureClass::Synthetic,
                p,
            )))
            .unwrap();
        let numa = g
            .insert_node(PlatformNode::Numa(NumaNode {
                domain_id: 0,
                enabled: EnabledState::Enabled,
                provenance: p,
            }))
            .unwrap();
        let mut rel = Relation::new(RelationKind::BelongsToNuma, cpu, numa);
        rel.flags = 1;
        g.insert_relation(rel).unwrap();
        g.finalize_internal().unwrap();

        assert_eq!(
            CanonicalSnapshot::<4, 8>::from_graph(&g),
            Err(PlatformError::InvalidBitmask)
        );
    }

    #[test]
    fn from_graph_rejects_semantic_duplicate_nodes_structurally() {
        // Memory duplicates are detected by structural validation as DuplicateNode.
        let mut g: PlatformGraph<4, 4> = PlatformGraph::try_new(GraphId::new(40)).unwrap();
        let p = Provenance::synthetic(0, 0);
        let m = PlatformNode::MemoryRegion(MemoryRegionNode::new(
            0x1000,
            0x1000,
            MemoryKind::Usable,
            MemoryAttributes::empty(),
            p,
        ));
        let _ = g.insert_node(m).unwrap();
        let _ = g.insert_node(m).unwrap();
        g.finalize_internal().unwrap();

        assert_eq!(
            CanonicalSnapshot::<4, 4>::from_graph(&g),
            Err(PlatformError::DuplicateNode)
        );
    }

    #[test]
    fn semantic_form_matches_semantic_equality_contract() {
        let p1 = Provenance::synthetic(1, 1);
        let p2 = Provenance::acpi_like(9, 9);

        let pairs: [(PlatformNode, PlatformNode); 9] = [
            (
                PlatformNode::Cpu(CpuNode::new(
                    0,
                    1,
                    EnabledState::Enabled,
                    true,
                    ArchitectureClass::X86_64,
                    p1,
                )),
                PlatformNode::Cpu(CpuNode::new(
                    0,
                    1,
                    EnabledState::Enabled,
                    true,
                    ArchitectureClass::X86_64,
                    p2,
                )),
            ),
            (
                PlatformNode::MemoryRegion(MemoryRegionNode::new(
                    0,
                    0x1000,
                    MemoryKind::Usable,
                    MemoryAttributes::empty(),
                    p1,
                )),
                PlatformNode::MemoryRegion(MemoryRegionNode::new(
                    0,
                    0x1000,
                    MemoryKind::Usable,
                    MemoryAttributes::empty(),
                    p2,
                )),
            ),
            (
                PlatformNode::Numa(NumaNode {
                    domain_id: 1,
                    enabled: EnabledState::Enabled,
                    provenance: p1,
                }),
                PlatformNode::Numa(NumaNode {
                    domain_id: 1,
                    enabled: EnabledState::Enabled,
                    provenance: p2,
                }),
            ),
            (
                PlatformNode::InterruptDomain(InterruptDomainNode {
                    domain_id: 0,
                    class: InterruptDomainClass::Global,
                    supports_edge: true,
                    supports_level: true,
                    supports_active_high: true,
                    supports_active_low: false,
                    msi_capable: true,
                    provenance: p1,
                }),
                PlatformNode::InterruptDomain(InterruptDomainNode {
                    domain_id: 0,
                    class: InterruptDomainClass::Global,
                    supports_edge: true,
                    supports_level: true,
                    supports_active_high: true,
                    supports_active_low: false,
                    msi_capable: true,
                    provenance: p2,
                }),
            ),
            (
                PlatformNode::Timer(TimerSourceNode {
                    timer_id: 1,
                    scope: 0,
                    frequency_hz: Some(1000),
                    monotonic: true,
                    periodic: false,
                    per_cpu: false,
                    provenance: p1,
                }),
                PlatformNode::Timer(TimerSourceNode {
                    timer_id: 1,
                    scope: 0,
                    frequency_hz: Some(1000),
                    monotonic: true,
                    periodic: false,
                    per_cpu: false,
                    provenance: p2,
                }),
            ),
            (
                PlatformNode::Bus(BusNode {
                    bus_id: 0,
                    class: crate::platform::attributes::BusClass::Pci,
                    addressing_domain: 0,
                    hotplug_capable: false,
                    dma_capable: true,
                    provenance: p1,
                }),
                PlatformNode::Bus(BusNode {
                    bus_id: 0,
                    class: crate::platform::attributes::BusClass::Pci,
                    addressing_domain: 0,
                    hotplug_capable: false,
                    dma_capable: true,
                    provenance: p2,
                }),
            ),
            (
                PlatformNode::Device(DeviceNode::new(
                    DeviceClass::Network,
                    DeviceLocator::Virtual {
                        transport: 1,
                        identifier: 2,
                    },
                    DeviceCapabilities::from_bits(0),
                    p1,
                )),
                PlatformNode::Device(DeviceNode::new(
                    DeviceClass::Network,
                    DeviceLocator::Virtual {
                        transport: 1,
                        identifier: 2,
                    },
                    DeviceCapabilities::from_bits(0),
                    p2,
                )),
            ),
            (
                PlatformNode::Iommu(IommuUnitNode {
                    unit_id: 0,
                    input_address_width: 48,
                    output_address_width: 48,
                    coherency: true,
                    interrupt_remapping: false,
                    page_size_mask: 1 << 12,
                    provenance: p1,
                }),
                PlatformNode::Iommu(IommuUnitNode {
                    unit_id: 0,
                    input_address_width: 48,
                    output_address_width: 48,
                    coherency: true,
                    interrupt_remapping: false,
                    page_size_mask: 1 << 12,
                    provenance: p2,
                }),
            ),
            (
                PlatformNode::Firmware(FirmwareNode {
                    source: FirmwareSource::Acpi,
                    source_instance: 0,
                    source_object: 7,
                    object_tag: 3,
                    provenance: p1,
                }),
                PlatformNode::Firmware(FirmwareNode {
                    source: FirmwareSource::Acpi,
                    source_instance: 0,
                    source_object: 7,
                    object_tag: 3,
                    provenance: p2,
                }),
            ),
        ];

        for (a, b) in pairs.iter() {
            assert_eq!(
                a.semantic_eq_ignoring_provenance(b),
                a.semantic_form() == b.semantic_form()
            );
            assert!(a.semantic_eq_ignoring_provenance(b));
        }
    }

    #[test]
    fn same_semantic_key_does_not_imply_same_semantic_form() {
        let p = Provenance::synthetic(0, 0);
        let enabled = PlatformNode::Cpu(CpuNode::new(
            0,
            0xABCD,
            EnabledState::Enabled,
            false,
            ArchitectureClass::X86_64,
            p,
        ));
        let disabled = PlatformNode::Cpu(CpuNode::new(
            0,
            0xABCD,
            EnabledState::Disabled,
            false,
            ArchitectureClass::X86_64,
            p,
        ));
        assert_eq!(enabled.semantic_key(), disabled.semantic_key());
        assert_ne!(enabled.semantic_form(), disabled.semantic_form());
        assert!(!enabled.semantic_eq_ignoring_provenance(&disabled));
    }

    #[test]
    fn snapshot_debug_and_read_api_cover_empty_prefix_only() {
        struct Sink;
        impl core::fmt::Write for Sink {
            fn write_str(&mut self, _s: &str) -> core::fmt::Result {
                Ok(())
            }
        }

        let b: PlatformGraphBuilder<8, 8> =
            PlatformGraphBuilder::try_new(GraphId::new(50)).unwrap();
        let g = b.finalize().unwrap();
        let snap = CanonicalSnapshot::<8, 8>::from_graph(&g).unwrap();
        // Empty snapshot: iterators and indexed accessors only expose the occupied prefix.
        assert_eq!(snap.node_count(), 0);
        assert_eq!(snap.relation_count(), 0);
        assert!(snap.iter_nodes().next().is_none());
        assert!(snap.iter_relations().next().is_none());
        assert!(snap.node_at(0).is_none());
        assert!(snap.relation_at(0).is_none());
        // Debug is prefix-only (no trailing capacity dump); exercise without alloc.
        let mut sink = Sink;
        core::fmt::write(&mut sink, format_args!("{:?}", snap)).unwrap();
    }
}
