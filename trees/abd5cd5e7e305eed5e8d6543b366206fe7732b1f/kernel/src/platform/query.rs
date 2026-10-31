//! Finalized graph query view and insertion-order iterators.
//!
//! High-level semantic queries are available only through
//! [`FinalizedGraphView`], obtained from a finalized, structurally
//! revalidated graph.
//!
//! # Order contract
//!
//! Query results preserve **storage/insertion order** of the live
//! `PlatformGraph`. They never claim canonical order. Consumers that need
//! discovery-order-independent equality must use the crate's
//! canonical snapshot API (separate module; not used by queries).
//!
//! # Allocation
//!
//! This module is `no_std`, heap-free, and uses no trait objects.
//!
//! # Provenance filtering
//!
//! [`FinalizedGraphView::nodes_from_provenance_source`] filters by
//! `PlatformNode::provenance().source` (diagnostic discovery origin),
//! **not** by `FirmwareNode.source` (semantic firmware-object identity).

use crate::platform::error::{PlatformError, Result};
use crate::platform::graph::{NodeIter, PlatformGraph, RelationIter};
use crate::platform::id::{GraphId, NodeId};
use crate::platform::node::{CpuNode, DeviceNode, NodeKind, PlatformNode, SemanticKey};
use crate::platform::provenance::FirmwareSource;
use crate::platform::relation::{Relation, RelationKind, SingularRelationFamily, singular_binding};
use core::iter::FusedIterator;

/// Validated, read-only view of a finalized platform graph for operational queries.
///
/// Construction re-runs structural validation and checks storage-count
/// consistency. The view never exposes mutable access and does not implement
/// `Deref` to `PlatformGraph`.
///
/// Result order is storage/insertion order, not canonical order.
pub struct FinalizedGraphView<'a, const MAX_NODES: usize, const MAX_RELATIONS: usize> {
    graph: &'a PlatformGraph<MAX_NODES, MAX_RELATIONS>,
}

impl<'a, const MAX_NODES: usize, const MAX_RELATIONS: usize>
    FinalizedGraphView<'a, MAX_NODES, MAX_RELATIONS>
{
    /// Construct a view after the caller has already validated the graph.
    ///
    /// Prefer [`PlatformGraph::query_view`]; this constructor is crate-internal.
    pub(crate) const fn from_validated(graph: &'a PlatformGraph<MAX_NODES, MAX_RELATIONS>) -> Self {
        FinalizedGraphView { graph }
    }

    /// Graph identity of the underlying finalized graph.
    #[inline]
    pub const fn graph_id(&self) -> GraphId {
        self.graph.graph_id()
    }

    /// Number of live nodes in the underlying graph.
    #[inline]
    pub const fn node_count(&self) -> usize {
        self.graph.node_count()
    }

    /// Number of live relations in the underlying graph.
    #[inline]
    pub const fn relation_count(&self) -> usize {
        self.graph.relation_count()
    }

    /// Lookup a live node by id (same error precedence as `PlatformGraph::get_node`).
    #[inline]
    pub fn get_node(&self, id: NodeId) -> Result<&'a PlatformNode> {
        self.graph.get_node(id)
    }

    /// Iterate live nodes in storage/insertion order (not canonical order).
    pub fn iter_nodes(&self) -> impl Clone + FusedIterator<Item = (NodeId, &'a PlatformNode)> + 'a {
        self.graph.iter_nodes()
    }

    /// Iterate live relations in storage/insertion order (not canonical order).
    pub fn iter_relations(&self) -> impl Clone + FusedIterator<Item = &'a Relation> + 'a {
        self.graph.iter_relations()
    }

    /// Nodes of the given kind, in insertion order. Zero-allocation filter.
    pub fn nodes_of_kind(
        &self,
        kind: NodeKind,
    ) -> impl Clone + FusedIterator<Item = (NodeId, &'a PlatformNode)> + 'a {
        NodesOfKindIter {
            inner: self.graph.iter_nodes(),
            kind,
        }
    }

    /// Find the unique live node with the given minimal semantic key.
    ///
    /// Returns `Ok(None)` when absent, `Ok(Some(...))` when exactly one match
    /// is found. If more than one live node shares the key (should be
    /// impossible after structural validation), returns
    /// [`PlatformError::InconsistentModel`] rather than silently returning the
    /// first match.
    ///
    /// Search is linear over insertion order (no binary search on the live graph).
    pub fn find_by_semantic_key(
        &self,
        key: &SemanticKey,
    ) -> Result<Option<(NodeId, &'a PlatformNode)>> {
        let mut found: Option<(NodeId, &'a PlatformNode)> = None;
        for (id, node) in self.graph.iter_nodes() {
            if node.semantic_key() == *key {
                if found.is_some() {
                    return Err(PlatformError::InconsistentModel);
                }
                found = Some((id, node));
            }
        }
        Ok(found)
    }

    /// Nodes whose **diagnostic** provenance source matches `source`.
    ///
    /// Compares `node.provenance().source` only. Does **not** compare
    /// `FirmwareNode.source` (semantic firmware-object identity).
    pub fn nodes_from_provenance_source(
        &self,
        source: FirmwareSource,
    ) -> impl Clone + FusedIterator<Item = (NodeId, &'a PlatformNode)> + 'a {
        NodesFromSourceIter {
            inner: self.graph.iter_nodes(),
            source,
        }
    }

    /// Stored relations of the given kind (syntactic filter, no normalization).
    ///
    /// Insertion order is preserved.
    pub fn relations_of_kind(
        &self,
        kind: RelationKind,
    ) -> impl Clone + FusedIterator<Item = &'a Relation> + 'a {
        RelationsOfKindIter {
            inner: self.graph.iter_relations(),
            kind,
        }
    }

    /// Relations whose stored `source` endpoint equals `source`.
    ///
    /// Validates the id first (`get_node`); does not require a specific kind.
    /// Relations where the node is only the target are excluded.
    pub fn relations_from(
        &self,
        source: NodeId,
    ) -> Result<impl Clone + FusedIterator<Item = &'a Relation> + 'a> {
        let _ = self.graph.get_node(source)?;
        Ok(RelationsFromIter {
            inner: self.graph.iter_relations(),
            endpoint: source,
        })
    }

    /// Relations whose stored `target` endpoint equals `target`.
    ///
    /// Validates the id first (`get_node`); does not require a specific kind.
    /// Relations where the node is only the source are excluded.
    pub fn relations_to(
        &self,
        target: NodeId,
    ) -> Result<impl Clone + FusedIterator<Item = &'a Relation> + 'a> {
        let _ = self.graph.get_node(target)?;
        Ok(RelationsToIter {
            inner: self.graph.iter_relations(),
            endpoint: target,
        })
    }

    /// Devices directly bound to `bus` via any BusParent singular syntax.
    ///
    /// Accepts equivalent forms:
    /// - `Device AttachedToBus Bus`
    /// - `Bus Contains Device`
    /// - `Device ChildOf Bus`
    ///
    /// Uses the internal singular-binding normalizer for the bus-parent family
    /// (`AttachedToBus` / `Contains` / `ChildOf` equivalent forms).
    /// Subordinate buses are not returned (query name is devices-only).
    ///
    /// Items are fallible: endpoint or type inconsistencies surface as
    /// `Err` and terminate the iterator.
    pub fn devices_on_bus(
        &self,
        bus: NodeId,
    ) -> Result<impl Clone + FusedIterator<Item = Result<(NodeId, &'a DeviceNode)>> + 'a> {
        let node = self.graph.get_node(bus)?;
        if node.kind() != NodeKind::Bus {
            return Err(PlatformError::UnexpectedNodeKind);
        }
        Ok(DevicesOnBusIter {
            graph: self.graph,
            inner: self.graph.iter_relations(),
            authority: bus,
            terminated: false,
        })
    }

    /// CPUs belonging to `numa` via any NumaParent singular syntax.
    ///
    /// Accepts:
    /// - `Cpu BelongsToNuma Numa`
    /// - `Numa Contains Cpu`
    /// - `Cpu ChildOf Numa`
    ///
    /// Memory regions, devices, and IOMMUs bound to the same NUMA node are not returned.
    pub fn cpus_in_numa(
        &self,
        numa: NodeId,
    ) -> Result<impl Clone + FusedIterator<Item = Result<(NodeId, &'a CpuNode)>> + 'a> {
        let node = self.graph.get_node(numa)?;
        if node.kind() != NodeKind::Numa {
            return Err(PlatformError::UnexpectedNodeKind);
        }
        Ok(CpusInNumaIter {
            graph: self.graph,
            inner: self.graph.iter_relations(),
            authority: numa,
            terminated: false,
        })
    }

    /// Devices managed by `iommu` via IommuManager singular bindings.
    ///
    /// Buses managed by the same IOMMU are not returned (devices only).
    pub fn devices_managed_by_iommu(
        &self,
        iommu: NodeId,
    ) -> Result<impl Clone + FusedIterator<Item = Result<(NodeId, &'a DeviceNode)>> + 'a> {
        let node = self.graph.get_node(iommu)?;
        if node.kind() != NodeKind::Iommu {
            return Err(PlatformError::UnexpectedNodeKind);
        }
        Ok(DevicesManagedByIommuIter {
            graph: self.graph,
            inner: self.graph.iter_relations(),
            authority: iommu,
            terminated: false,
        })
    }
}

// -----------------------------------------------------------------------------
// Shared singular-binding match (no silent error drops)
// -----------------------------------------------------------------------------

/// Attempt to resolve a relation as a singular subject under `authority`.
///
/// - `None` — relation does not match family/authority/expected kind (skip)
/// - `Some(Ok((id, node)))` — matching subject of the expected kind
/// - `Some(Err(e))` — endpoint resolution failed (caller must terminate)
fn match_singular_subject<'a, const N: usize, const R: usize>(
    graph: &'a PlatformGraph<N, R>,
    rel: &Relation,
    family: SingularRelationFamily,
    authority: NodeId,
    expected_kind: NodeKind,
) -> Option<Result<(NodeId, &'a PlatformNode)>> {
    let src = match graph.get_node(rel.source) {
        Ok(n) => n,
        Err(e) => return Some(Err(e)),
    };
    let tgt = match graph.get_node(rel.target) {
        Ok(n) => n,
        Err(e) => return Some(Err(e)),
    };
    let bind = singular_binding(rel, src.kind(), tgt.kind())?;
    if bind.family != family || bind.authority != authority {
        return None;
    }
    let subject = match graph.get_node(bind.subject) {
        Ok(n) => n,
        Err(e) => return Some(Err(e)),
    };
    if subject.kind() != expected_kind {
        // e.g. subordinate Bus under BusParent when querying devices only
        return None;
    }
    Some(Ok((bind.subject, subject)))
}

fn as_device_node(node: &PlatformNode) -> Result<&DeviceNode> {
    match node {
        PlatformNode::Device(d) => Ok(d),
        _ => Err(PlatformError::InconsistentModel),
    }
}

fn as_cpu_node(node: &PlatformNode) -> Result<&CpuNode> {
    match node {
        PlatformNode::Cpu(c) => Ok(c),
        _ => Err(PlatformError::InconsistentModel),
    }
}

// -----------------------------------------------------------------------------
// Private filter iterators (not re-exported)
// -----------------------------------------------------------------------------

#[derive(Clone)]
struct NodesOfKindIter<'a, const N: usize, const R: usize> {
    inner: NodeIter<'a, N, R>,
    kind: NodeKind,
}

impl<'a, const N: usize, const R: usize> Iterator for NodesOfKindIter<'a, N, R> {
    type Item = (NodeId, &'a PlatformNode);

    fn next(&mut self) -> Option<Self::Item> {
        let kind = self.kind;
        self.inner.by_ref().find(|(_, node)| node.kind() == kind)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let (_lo, hi) = self.inner.size_hint();
        (0, hi)
    }
}

impl<'a, const N: usize, const R: usize> FusedIterator for NodesOfKindIter<'a, N, R> {}

#[derive(Clone)]
struct NodesFromSourceIter<'a, const N: usize, const R: usize> {
    inner: NodeIter<'a, N, R>,
    source: FirmwareSource,
}

impl<'a, const N: usize, const R: usize> Iterator for NodesFromSourceIter<'a, N, R> {
    type Item = (NodeId, &'a PlatformNode);

    fn next(&mut self) -> Option<Self::Item> {
        let source = self.source;
        self.inner
            .by_ref()
            .find(|(_, node)| node.provenance().source == source)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let (_lo, hi) = self.inner.size_hint();
        (0, hi)
    }
}

impl<'a, const N: usize, const R: usize> FusedIterator for NodesFromSourceIter<'a, N, R> {}

#[derive(Clone)]
struct RelationsOfKindIter<'a, const N: usize, const R: usize> {
    inner: RelationIter<'a, N, R>,
    kind: RelationKind,
}

impl<'a, const N: usize, const R: usize> Iterator for RelationsOfKindIter<'a, N, R> {
    type Item = &'a Relation;

    fn next(&mut self) -> Option<Self::Item> {
        let kind = self.kind;
        self.inner.by_ref().find(|rel| rel.kind == kind)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let (_lo, hi) = self.inner.size_hint();
        (0, hi)
    }
}

impl<'a, const N: usize, const R: usize> FusedIterator for RelationsOfKindIter<'a, N, R> {}

#[derive(Clone)]
struct RelationsFromIter<'a, const N: usize, const R: usize> {
    inner: RelationIter<'a, N, R>,
    endpoint: NodeId,
}

impl<'a, const N: usize, const R: usize> Iterator for RelationsFromIter<'a, N, R> {
    type Item = &'a Relation;

    fn next(&mut self) -> Option<Self::Item> {
        let endpoint = self.endpoint;
        self.inner.by_ref().find(|rel| rel.source == endpoint)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let (_lo, hi) = self.inner.size_hint();
        (0, hi)
    }
}

impl<'a, const N: usize, const R: usize> FusedIterator for RelationsFromIter<'a, N, R> {}

#[derive(Clone)]
struct RelationsToIter<'a, const N: usize, const R: usize> {
    inner: RelationIter<'a, N, R>,
    endpoint: NodeId,
}

impl<'a, const N: usize, const R: usize> Iterator for RelationsToIter<'a, N, R> {
    type Item = &'a Relation;

    fn next(&mut self) -> Option<Self::Item> {
        let endpoint = self.endpoint;
        self.inner.by_ref().find(|rel| rel.target == endpoint)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let (_lo, hi) = self.inner.size_hint();
        (0, hi)
    }
}

impl<'a, const N: usize, const R: usize> FusedIterator for RelationsToIter<'a, N, R> {}

// -----------------------------------------------------------------------------
// Fallible typed singular iterators
// -----------------------------------------------------------------------------

#[derive(Clone)]
struct DevicesOnBusIter<'a, const N: usize, const R: usize> {
    graph: &'a PlatformGraph<N, R>,
    inner: RelationIter<'a, N, R>,
    authority: NodeId,
    terminated: bool,
}

impl<'a, const N: usize, const R: usize> Iterator for DevicesOnBusIter<'a, N, R> {
    type Item = Result<(NodeId, &'a DeviceNode)>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.terminated {
            return None;
        }
        for rel in self.inner.by_ref() {
            match match_singular_subject(
                self.graph,
                rel,
                SingularRelationFamily::BusParent,
                self.authority,
                NodeKind::Device,
            ) {
                None => continue,
                Some(Err(e)) => {
                    self.terminated = true;
                    return Some(Err(e));
                }
                Some(Ok((id, node))) => match as_device_node(node) {
                    Ok(d) => return Some(Ok((id, d))),
                    Err(e) => {
                        self.terminated = true;
                        return Some(Err(e));
                    }
                },
            }
        }
        None
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.terminated {
            return (0, Some(0));
        }
        let (_lo, hi) = self.inner.size_hint();
        (0, hi)
    }
}

impl<'a, const N: usize, const R: usize> FusedIterator for DevicesOnBusIter<'a, N, R> {}

#[derive(Clone)]
struct CpusInNumaIter<'a, const N: usize, const R: usize> {
    graph: &'a PlatformGraph<N, R>,
    inner: RelationIter<'a, N, R>,
    authority: NodeId,
    terminated: bool,
}

impl<'a, const N: usize, const R: usize> Iterator for CpusInNumaIter<'a, N, R> {
    type Item = Result<(NodeId, &'a CpuNode)>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.terminated {
            return None;
        }
        for rel in self.inner.by_ref() {
            match match_singular_subject(
                self.graph,
                rel,
                SingularRelationFamily::NumaParent,
                self.authority,
                NodeKind::Cpu,
            ) {
                None => continue,
                Some(Err(e)) => {
                    self.terminated = true;
                    return Some(Err(e));
                }
                Some(Ok((id, node))) => match as_cpu_node(node) {
                    Ok(c) => return Some(Ok((id, c))),
                    Err(e) => {
                        self.terminated = true;
                        return Some(Err(e));
                    }
                },
            }
        }
        None
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.terminated {
            return (0, Some(0));
        }
        let (_lo, hi) = self.inner.size_hint();
        (0, hi)
    }
}

impl<'a, const N: usize, const R: usize> FusedIterator for CpusInNumaIter<'a, N, R> {}

#[derive(Clone)]
struct DevicesManagedByIommuIter<'a, const N: usize, const R: usize> {
    graph: &'a PlatformGraph<N, R>,
    inner: RelationIter<'a, N, R>,
    authority: NodeId,
    terminated: bool,
}

impl<'a, const N: usize, const R: usize> Iterator for DevicesManagedByIommuIter<'a, N, R> {
    type Item = Result<(NodeId, &'a DeviceNode)>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.terminated {
            return None;
        }
        for rel in self.inner.by_ref() {
            match match_singular_subject(
                self.graph,
                rel,
                SingularRelationFamily::IommuManager,
                self.authority,
                NodeKind::Device,
            ) {
                None => continue,
                Some(Err(e)) => {
                    self.terminated = true;
                    return Some(Err(e));
                }
                Some(Ok((id, node))) => match as_device_node(node) {
                    Ok(d) => return Some(Ok((id, d))),
                    Err(e) => {
                        self.terminated = true;
                        return Some(Err(e));
                    }
                },
            }
        }
        None
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.terminated {
            return (0, Some(0));
        }
        let (_lo, hi) = self.inner.size_hint();
        (0, hi)
    }
}

impl<'a, const N: usize, const R: usize> FusedIterator for DevicesManagedByIommuIter<'a, N, R> {}

// -----------------------------------------------------------------------------
// Unit tests (view integrity + precise errors)
// -----------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::attributes::{
        ArchitectureClass, BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
        InterruptDomainClass, MemoryAttributes, MemoryKind,
    };
    use crate::platform::builder::PlatformGraphBuilder;
    use crate::platform::canonical::CanonicalSnapshot;
    use crate::platform::graph::NodeSlot;
    use crate::platform::node::{
        BusNode, CpuNode, DeviceNode, FirmwareNode, InterruptDomainNode, IommuUnitNode,
        MemoryRegionNode, NumaNode, TimerSourceNode,
    };
    use crate::platform::provenance::Provenance;
    use crate::platform::relation::{Relation, RelationKind};
    use core::fmt::Write;

    const N: usize = 16;
    const R: usize = 32;

    fn synth() -> Provenance {
        Provenance::synthetic(0, 0)
    }

    fn cpu(hw: u64) -> PlatformNode {
        PlatformNode::Cpu(CpuNode::new(
            0,
            hw,
            EnabledState::Enabled,
            false,
            ArchitectureClass::Synthetic,
            synth(),
        ))
    }

    fn numa(domain: u32) -> PlatformNode {
        PlatformNode::Numa(NumaNode {
            domain_id: domain,
            enabled: EnabledState::Enabled,
            provenance: synth(),
        })
    }

    fn bus(id: u32) -> PlatformNode {
        PlatformNode::Bus(BusNode {
            bus_id: id,
            class: BusClass::Platform,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: true,
            provenance: synth(),
        })
    }

    fn device(dev: u8) -> PlatformNode {
        PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Pci {
                segment: 0,
                bus: 0,
                device: dev,
                function: 0,
            },
            DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
            synth(),
        ))
    }

    #[test]
    fn query_view_rejects_not_finalized() {
        let g: PlatformGraph<N, R> = PlatformGraph::try_new(GraphId::new(1)).unwrap();
        assert_eq!(g.query_view().err(), Some(PlatformError::NotFinalized));
    }

    #[test]
    fn query_view_preserves_foreign_endpoint_error() {
        let mut g_a: PlatformGraph<N, R> = PlatformGraph::try_new(GraphId::new(10)).unwrap();
        let mut g_b: PlatformGraph<N, R> = PlatformGraph::try_new(GraphId::new(20)).unwrap();
        let foreign = g_a.insert_node(cpu(1)).unwrap();
        let local = g_b.insert_node(numa(0)).unwrap();
        {
            let slots = g_b.raw_relations_mut();
            for slot in slots.iter_mut() {
                if slot.is_none() {
                    *slot = Some(Relation::new(RelationKind::BelongsToNuma, foreign, local));
                    break;
                }
            }
        }
        g_b.finalize_internal().unwrap();
        assert_eq!(g_b.query_view().err(), Some(PlatformError::ForeignNodeId));
    }

    #[test]
    fn query_view_preserves_invalid_bitmask() {
        let mut g: PlatformGraph<N, R> = PlatformGraph::try_new(GraphId::new(30)).unwrap();
        let c = g.insert_node(cpu(1)).unwrap();
        let n = g.insert_node(numa(0)).unwrap();
        let mut rel = Relation::new(RelationKind::BelongsToNuma, c, n);
        rel.flags = 1;
        g.insert_relation(rel).unwrap();
        g.finalize_internal().unwrap();
        assert_eq!(g.query_view().err(), Some(PlatformError::InvalidBitmask));
    }

    #[test]
    fn query_view_detects_inconsistent_node_count() {
        let mut g: PlatformGraph<N, R> = PlatformGraph::try_new(GraphId::new(40)).unwrap();
        let id = g.insert_node(cpu(1)).unwrap();
        g.raw_nodes_mut()[id.slot() as usize] = NodeSlot::default();
        g.finalize_internal().unwrap();
        assert_eq!(g.query_view().err(), Some(PlatformError::InconsistentModel));
    }

    #[test]
    fn query_view_detects_inconsistent_relation_count() {
        let mut g: PlatformGraph<N, R> = PlatformGraph::try_new(GraphId::new(41)).unwrap();
        let c = g.insert_node(cpu(1)).unwrap();
        let n = g.insert_node(numa(0)).unwrap();
        g.insert_relation(Relation::new(RelationKind::BelongsToNuma, c, n))
            .unwrap();
        // Clear relation slot without adjusting relation_count.
        for slot in g.raw_relations_mut().iter_mut() {
            if slot.is_some() {
                *slot = None;
                break;
            }
        }
        g.finalize_internal().unwrap();
        assert_eq!(g.query_view().err(), Some(PlatformError::InconsistentModel));
    }

    #[test]
    fn query_view_does_not_modify_graph() {
        let mut b: PlatformGraphBuilder<N, R> =
            PlatformGraphBuilder::try_new(GraphId::new(50)).unwrap();
        let c = b.add_node(cpu(1)).unwrap();
        let n = b.add_node(numa(0)).unwrap();
        b.add_relation(Relation::new(RelationKind::BelongsToNuma, c, n))
            .unwrap();
        let g = b.finalize().unwrap();

        let gid = g.graph_id();
        let nc = g.node_count();
        let rc = g.relation_count();
        let nodes_before: [(NodeId, SemanticKey); 2] = {
            let mut keys = [(NodeId::INVALID, SemanticKey::Numa { domain_id: 0 }); 2];
            let mut i = 0;
            for (id, node) in g.iter_nodes() {
                keys[i] = (id, node.semantic_key());
                i += 1;
            }
            assert_eq!(i, 2);
            keys
        };

        let before = CanonicalSnapshot::from_graph(&g).unwrap();

        {
            let view = g.query_view().unwrap();
            assert_eq!(view.graph_id(), gid);
            assert_eq!(view.node_count(), nc);
            assert_eq!(view.relation_count(), rc);
            let _ = view.nodes_of_kind(NodeKind::Cpu).count();
            let _ = view.relations_of_kind(RelationKind::BelongsToNuma).count();
            let _ = view.cpus_in_numa(n).unwrap().count();
            let _ = view.find_by_semantic_key(&SemanticKey::Cpu {
                architecture: ArchitectureClass::Synthetic,
                hardware_id: 1,
            });
        }

        let after = CanonicalSnapshot::from_graph(&g).unwrap();
        assert_eq!(before, after);

        assert_eq!(g.graph_id(), gid);
        assert_eq!(g.node_count(), nc);
        assert_eq!(g.relation_count(), rc);
        let mut i = 0;
        for (id, node) in g.iter_nodes() {
            assert_eq!(nodes_before[i].0, id);
            assert_eq!(nodes_before[i].1, node.semantic_key());
            i += 1;
        }
        assert_eq!(i, 2);
    }

    #[test]
    fn fallible_semantic_iterator_surfaces_error_and_terminates() {
        // Local graph with a valid Bus; foreign graph supplies a Device id.
        let mut g_local: PlatformGraph<N, R> = PlatformGraph::try_new(GraphId::new(70)).unwrap();
        let bus_id = g_local.insert_node(bus(0)).unwrap();

        let mut g_foreign: PlatformGraph<N, R> = PlatformGraph::try_new(GraphId::new(71)).unwrap();
        let foreign_dev = g_foreign.insert_node(device(1)).unwrap();

        // Inject a form-compatible relation with a foreign endpoint.
        // Deliberately bypass builder validation so query_view would reject
        // the graph; from_validated is for internal callers that already
        // asserted structural validity.
        {
            let slots = g_local.raw_relations_mut();
            for slot in slots.iter_mut() {
                if slot.is_none() {
                    *slot = Some(Relation::new(
                        RelationKind::AttachedToBus,
                        foreign_dev,
                        bus_id,
                    ));
                    break;
                }
            }
        }
        g_local.finalize_internal().unwrap();

        let view = FinalizedGraphView::from_validated(&g_local);
        let mut iter = view.devices_on_bus(bus_id).unwrap();

        assert_eq!(iter.next(), Some(Err(PlatformError::ForeignNodeId)));
        assert_eq!(iter.next(), None);
        assert_eq!(iter.next(), None);
        assert_eq!(iter.size_hint(), (0, Some(0)));
    }

    #[test]
    fn unexpected_node_kind_after_valid_id() {
        let mut b: PlatformGraphBuilder<N, R> =
            PlatformGraphBuilder::try_new(GraphId::new(60)).unwrap();
        let c = b.add_node(cpu(1)).unwrap();
        let n = b.add_node(numa(0)).unwrap();
        b.add_relation(Relation::new(RelationKind::BelongsToNuma, c, n))
            .unwrap();
        let g = b.finalize().unwrap();
        let view = g.query_view().unwrap();
        assert_eq!(
            view.devices_on_bus(c).err(),
            Some(PlatformError::UnexpectedNodeKind)
        );
        assert_eq!(
            view.cpus_in_numa(c).err(),
            Some(PlatformError::UnexpectedNodeKind)
        );
    }

    #[test]
    fn node_id_errors_precede_unexpected_kind() {
        let mut b: PlatformGraphBuilder<N, R> =
            PlatformGraphBuilder::try_new(GraphId::new(61)).unwrap();
        let c = b.add_node(cpu(1)).unwrap();
        let n = b.add_node(numa(0)).unwrap();
        b.add_relation(Relation::new(RelationKind::BelongsToNuma, c, n))
            .unwrap();
        let g = b.finalize().unwrap();
        let view = g.query_view().unwrap();

        assert_eq!(
            view.devices_on_bus(NodeId::INVALID).err(),
            Some(PlatformError::InvalidNodeId)
        );

        let mut other: PlatformGraphBuilder<N, R> =
            PlatformGraphBuilder::try_new(GraphId::new(999)).unwrap();
        let foreign = other.add_node(bus(0)).unwrap();
        assert_eq!(
            view.devices_on_bus(foreign).err(),
            Some(PlatformError::ForeignNodeId)
        );
    }

    #[test]
    fn stale_and_not_found_on_relations_from() {
        let mut b: PlatformGraphBuilder<N, R> =
            PlatformGraphBuilder::try_new(GraphId::new(76)).unwrap();
        let live = b.add_node(cpu(42)).unwrap();
        let g = b.finalize().unwrap();
        let view = g.query_view().unwrap();

        // NodeNotFound: same graph_id, empty high slot.
        let missing = NodeId::new(g.graph_id(), 15, 1);
        assert_eq!(
            view.relations_from(missing).err(),
            Some(PlatformError::NodeNotFound)
        );

        // StaleNodeHandle: correct slot of live node, wrong generation.
        let wrong_gen = NodeId::new(g.graph_id(), live.slot(), live.generation().wrapping_add(1));
        assert_eq!(
            view.relations_from(wrong_gen).err(),
            Some(PlatformError::StaleNodeHandle)
        );
    }

    #[test]
    fn display_unexpected_node_kind() {
        let mut buf = DisplayBuf::new();
        match write!(&mut buf, "{}", PlatformError::UnexpectedNodeKind) {
            Ok(()) => {}
            Err(_) => core::panic!("display write failed"),
        }
        assert_eq!(buf.as_str(), "unexpected node kind");
    }

    /// Tiny fixed buffer Display helper for unit tests (no heap / no std).
    struct DisplayBuf {
        data: [u8; 64],
        len: usize,
    }

    impl DisplayBuf {
        fn new() -> Self {
            DisplayBuf {
                data: [0; 64],
                len: 0,
            }
        }
        fn as_str(&self) -> &str {
            core::str::from_utf8(&self.data[..self.len]).unwrap_or_default()
        }
    }

    impl Write for DisplayBuf {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            let bytes = s.as_bytes();
            if self.len + bytes.len() > self.data.len() {
                return Err(core::fmt::Error);
            }
            self.data[self.len..self.len + bytes.len()].copy_from_slice(bytes);
            self.len += bytes.len();
            Ok(())
        }
    }

    #[test]
    fn all_nine_kinds_present_in_fixture_for_key_lookup() {
        let mut b: PlatformGraphBuilder<32, 64> =
            PlatformGraphBuilder::try_new(GraphId::new(80)).unwrap();
        let p = synth();
        let ids = [
            b.add_node(cpu(1)).unwrap(),
            b.add_node(PlatformNode::MemoryRegion(MemoryRegionNode::new(
                0x1000,
                0x1000,
                MemoryKind::Usable,
                MemoryAttributes::empty(),
                p,
            )))
            .unwrap(),
            b.add_node(numa(0)).unwrap(),
            b.add_node(PlatformNode::InterruptDomain(InterruptDomainNode {
                domain_id: 0,
                class: InterruptDomainClass::Global,
                supports_edge: true,
                supports_level: true,
                supports_active_high: true,
                supports_active_low: true,
                msi_capable: false,
                provenance: p,
            }))
            .unwrap(),
            b.add_node(PlatformNode::Timer(TimerSourceNode {
                timer_id: 0,
                scope: 0,
                frequency_hz: Some(1000),
                monotonic: true,
                periodic: false,
                per_cpu: false,
                provenance: p,
            }))
            .unwrap(),
            b.add_node(bus(0)).unwrap(),
            b.add_node(device(1)).unwrap(),
            b.add_node(PlatformNode::Iommu(IommuUnitNode {
                unit_id: 0,
                input_address_width: 48,
                output_address_width: 48,
                coherency: true,
                interrupt_remapping: false,
                page_size_mask: 1 << 12,
                provenance: p,
            }))
            .unwrap(),
            b.add_node(PlatformNode::Firmware(FirmwareNode {
                source: FirmwareSource::Acpi,
                source_instance: 0,
                source_object: 1,
                object_tag: 0,
                provenance: p,
            }))
            .unwrap(),
        ];
        let g = b.finalize().unwrap();
        let view = g.query_view().unwrap();
        for id in ids {
            let node = view.get_node(id).unwrap();
            let key = node.semantic_key();
            let found = view.find_by_semantic_key(&key).unwrap().unwrap();
            assert_eq!(found.0, id);
        }
        assert!(
            view.find_by_semantic_key(&SemanticKey::Numa { domain_id: 99 })
                .unwrap()
                .is_none()
        );
    }
}
