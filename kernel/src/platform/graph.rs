//! Fixed-capacity platform graph storage.
//!
//! Uses arrays of `Option<T>`. Fully safe, deterministic, no heap, no unsafe.

use crate::platform::error::{PlatformError, Result};
use crate::platform::id::{NodeId, node_capacity_is_representable};
use crate::platform::node::PlatformNode;
use crate::platform::relation::Relation;
use core::fmt;

/// Convert a storage index to a `NodeId` slot after capacity has been validated.
///
/// Contract (enforced by construction AND by the release-active check below):
/// - only called after `node_capacity_is_representable(MAX_NODES)` succeeded;
/// - `index` is always strictly less than `MAX_NODES`;
/// - therefore `MAX_NODES <= 65_536` and `index <= u16::MAX`.
///
/// This is the single audited `usize → u16` conversion for node slots.
/// F-17: the bound is checked in release too — a truncation would silently
/// alias two `NodeId`s and therefore two devices' IOMMU-coverage answers.
#[inline]
fn representable_slot(index: usize) -> u16 {
    assert!(
        index <= u16::MAX as usize,
        "node slot index out of u16-representable range"
    );
    index as u16
}

/// Internal storage for a node + its generation.
#[derive(Clone, Copy, Default)]
pub(crate) struct NodeSlot {
    node: Option<PlatformNode>,
    generation: u16,
}

/// The core fixed-capacity graph.
///
/// `MAX_NODES` and `MAX_RELATIONS` are part of the type so that different
/// capacity choices produce different types (prevents accidental mixing).
#[derive(Clone)]
pub struct PlatformGraph<const MAX_NODES: usize, const MAX_RELATIONS: usize> {
    graph_id: crate::platform::GraphId,
    nodes: [NodeSlot; MAX_NODES],
    relations: [Option<Relation>; MAX_RELATIONS],
    node_count: usize,
    relation_count: usize,
    next_generation: u16,
    finalized: bool,
}

impl<const MAX_NODES: usize, const MAX_RELATIONS: usize> PlatformGraph<MAX_NODES, MAX_RELATIONS> {
    /// Creates an empty building graph bound to the given `GraphId`.
    ///
    /// Fails with [`PlatformError::UnsupportedNodeCapacity`] when `MAX_NODES`
    /// is not fully representable by the `u16` slot field of [`NodeId`].
    /// The caller is responsible for assigning unique GraphIds to live graphs.
    pub fn try_new(graph_id: crate::platform::GraphId) -> Result<Self> {
        if !node_capacity_is_representable(MAX_NODES) {
            return Err(PlatformError::UnsupportedNodeCapacity);
        }

        Ok(PlatformGraph {
            graph_id,
            nodes: [NodeSlot::default(); MAX_NODES],
            relations: [None; MAX_RELATIONS],
            node_count: 0,
            relation_count: 0,
            next_generation: 1,
            finalized: false,
        })
    }

    /// Returns the GraphId this graph was created with.
    pub const fn graph_id(&self) -> crate::platform::GraphId {
        self.graph_id
    }

    /// Current number of live nodes.
    #[inline]
    pub const fn node_count(&self) -> usize {
        self.node_count
    }

    /// Current number of relations.
    #[inline]
    pub const fn relation_count(&self) -> usize {
        self.relation_count
    }

    /// Whether the graph has been finalized.
    #[inline]
    pub const fn is_finalized(&self) -> bool {
        self.finalized
    }

    /// Internal: find a free node slot.
    fn find_free_node_slot(&self) -> Option<usize> {
        for (i, slot) in self.nodes.iter().enumerate() {
            if slot.node.is_none() {
                return Some(i);
            }
        }
        None
    }

    /// Internal: allocate a fresh generation for a slot.
    fn allocate_generation(&mut self) -> u16 {
        let generation = self.next_generation;
        self.next_generation = self.next_generation.wrapping_add(1);
        if self.next_generation == 0 {
            self.next_generation = 1; // never reuse 0
        }
        generation
    }

    /// Insert a node. Returns its `NodeId`.
    ///
    /// This is low-level; prefer `PlatformGraphBuilder`.
    pub(crate) fn insert_node(&mut self, node: PlatformNode) -> Result<NodeId> {
        if self.finalized {
            return Err(PlatformError::MutationAfterFinalize);
        }
        if self.node_count >= MAX_NODES {
            return Err(PlatformError::NodeCapacityExceeded);
        }

        let slot_idx = self
            .find_free_node_slot()
            .ok_or(PlatformError::NodeCapacityExceeded)?;

        let generation = self.allocate_generation();
        self.nodes[slot_idx] = NodeSlot {
            node: Some(node),
            generation: generation,
        };
        self.node_count += 1;

        Ok(NodeId::new(
            self.graph_id,
            representable_slot(slot_idx),
            generation,
        ))
    }

    /// Get a node by id (if live and generation matches).
    pub fn get_node(&self, id: NodeId) -> Result<&PlatformNode> {
        if id.is_invalid() {
            return Err(PlatformError::InvalidNodeId);
        }
        if id.graph_id() != self.graph_id {
            return Err(PlatformError::ForeignNodeId);
        }
        let slot_idx = id.slot() as usize;
        if slot_idx >= MAX_NODES {
            return Err(PlatformError::InvalidNodeId);
        }
        let slot = &self.nodes[slot_idx];
        if slot.node.is_none() {
            return Err(PlatformError::NodeNotFound);
        }
        if slot.generation != id.generation() {
            return Err(PlatformError::StaleNodeHandle);
        }
        match &slot.node {
            Some(n) => Ok(n),
            None => Err(PlatformError::NodeNotFound),
        }
    }

    /// Insert a relation (low-level, pub(crate) for controlled tests and builder).
    ///
    /// Endpoint validation uses get_node so precise errors are returned
    /// (InvalidNodeId, ForeignNodeId, StaleNodeHandle, NodeNotFound).
    /// PendingRelation is not used here as a catch-all.
    pub(crate) fn insert_relation(&mut self, rel: Relation) -> Result<()> {
        if self.finalized {
            return Err(PlatformError::MutationAfterFinalize);
        }
        if self.relation_count >= MAX_RELATIONS {
            return Err(PlatformError::RelationCapacityExceeded);
        }

        // Validate endpoints exist and generations are current.
        // get_node will return InvalidNodeId for .is_invalid(), plus ownership/liveness errors.
        let _ = self.get_node(rel.source)?;
        let _ = self.get_node(rel.target)?;

        // Check for exact duplicate (kind + endpoints). Semantic/cardinality dups
        // are enforced earlier in builder (and in validate_structural for injected cases).
        for existing in self.relations.iter().flatten() {
            if existing.kind == rel.kind
                && existing.source == rel.source
                && existing.target == rel.target
            {
                return Err(PlatformError::DuplicateRelation);
            }
        }

        // Find free slot
        for slot in self.relations.iter_mut() {
            if slot.is_none() {
                *slot = Some(rel);
                self.relation_count += 1;
                return Ok(());
            }
        }
        Err(PlatformError::RelationCapacityExceeded)
    }

    /// Iterate over all live nodes in **storage/insertion order** (not canonical order).
    ///
    /// This is a low-level observation API: it reflects current storage, does not
    /// require finalization, and does not apply semantic filters.
    pub fn iter_nodes(&self) -> NodeIter<'_, MAX_NODES, MAX_RELATIONS> {
        NodeIter {
            graph: self,
            next_slot: 0,
        }
    }

    /// Iterate over all live relations in **storage/insertion order** (not canonical order).
    ///
    /// This is a low-level observation API: it reflects current storage, does not
    /// require finalization, and does not apply semantic filters.
    pub fn iter_relations(&self) -> RelationIter<'_, MAX_NODES, MAX_RELATIONS> {
        RelationIter {
            graph: self,
            next_slot: 0,
        }
    }

    /// Create a validated query view over a finalized graph.
    ///
    /// Order of checks:
    /// 1. `is_finalized()`
    /// 2. structural revalidation
    /// 3. storage count consistency (`iter_*().count()` vs recorded counts)
    ///
    /// High-level semantic queries are available only through this view.
    /// For discovery-order-independent comparison, use `CanonicalSnapshot`.
    pub fn query_view(
        &self,
    ) -> Result<crate::platform::query::FinalizedGraphView<'_, MAX_NODES, MAX_RELATIONS>> {
        if !self.is_finalized() {
            return Err(PlatformError::NotFinalized);
        }
        crate::platform::validation::validate_structural(self)?;
        if self.iter_nodes().count() != self.node_count() {
            return Err(PlatformError::InconsistentModel);
        }
        if self.iter_relations().count() != self.relation_count() {
            return Err(PlatformError::InconsistentModel);
        }
        Ok(crate::platform::query::FinalizedGraphView::from_validated(
            self,
        ))
    }

    /// Mark the graph as finalized (after validation passes).
    ///
    /// Once finalized, no further mutations are allowed.
    pub(crate) fn finalize_internal(&mut self) -> Result<()> {
        if self.finalized {
            return Err(PlatformError::InvalidOperation);
        }
        self.finalized = true;
        Ok(())
    }

    /// Mutable raw node storage for controlled internal corruption tests.
    ///
    /// Not used by production finalization or snapshot construction.
    #[allow(dead_code)]
    pub(crate) fn raw_nodes_mut(&mut self) -> &mut [NodeSlot; MAX_NODES] {
        &mut self.nodes
    }

    /// Mutable raw relation storage for controlled internal corruption tests.
    ///
    /// Not used by production finalization or snapshot construction.
    #[allow(dead_code)]
    pub(crate) fn raw_relations_mut(&mut self) -> &mut [Option<Relation>; MAX_RELATIONS] {
        &mut self.relations
    }
}

impl<const N: usize, const R: usize> fmt::Debug for PlatformGraph<N, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlatformGraph")
            .field("nodes", &self.node_count)
            .field("relations", &self.relation_count)
            .field("finalized", &self.finalized)
            .finish()
    }
}

// -----------------------------------------------------------------------------
// Named storage-order iterators (public, cloneable, fused)
// -----------------------------------------------------------------------------

/// Iterator over live nodes in storage/insertion order (not canonical order).
///
/// Fields are private. Yields `(NodeId, &PlatformNode)` for occupied slots
/// in increasing slot index order.
#[derive(Clone)]
pub struct NodeIter<'a, const MAX_NODES: usize, const MAX_RELATIONS: usize> {
    graph: &'a PlatformGraph<MAX_NODES, MAX_RELATIONS>,
    next_slot: usize,
}

impl<'a, const MAX_NODES: usize, const MAX_RELATIONS: usize> Iterator
    for NodeIter<'a, MAX_NODES, MAX_RELATIONS>
{
    type Item = (NodeId, &'a PlatformNode);

    fn next(&mut self) -> Option<Self::Item> {
        while self.next_slot < MAX_NODES {
            let i = self.next_slot;
            self.next_slot += 1;
            let slot = &self.graph.nodes[i];
            if let Some(ref n) = slot.node {
                let id = NodeId::new(self.graph.graph_id, representable_slot(i), slot.generation);
                return Some((id, n));
            }
        }
        None
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        // Lower bound is 0: empty slots may remain. Upper bound is remaining slots.
        (0, Some(MAX_NODES.saturating_sub(self.next_slot)))
    }
}

impl<'a, const MAX_NODES: usize, const MAX_RELATIONS: usize> core::iter::FusedIterator
    for NodeIter<'a, MAX_NODES, MAX_RELATIONS>
{
}

/// Iterator over live relations in storage/insertion order (not canonical order).
///
/// Fields are private. Yields `&Relation` for occupied relation slots in
/// increasing slot index order.
#[derive(Clone)]
pub struct RelationIter<'a, const MAX_NODES: usize, const MAX_RELATIONS: usize> {
    graph: &'a PlatformGraph<MAX_NODES, MAX_RELATIONS>,
    next_slot: usize,
}

impl<'a, const MAX_NODES: usize, const MAX_RELATIONS: usize> Iterator
    for RelationIter<'a, MAX_NODES, MAX_RELATIONS>
{
    type Item = &'a Relation;

    fn next(&mut self) -> Option<Self::Item> {
        while self.next_slot < MAX_RELATIONS {
            let i = self.next_slot;
            self.next_slot += 1;
            if let Some(ref r) = self.graph.relations[i] {
                return Some(r);
            }
        }
        None
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, Some(MAX_RELATIONS.saturating_sub(self.next_slot)))
    }
}

impl<'a, const MAX_NODES: usize, const MAX_RELATIONS: usize> core::iter::FusedIterator
    for RelationIter<'a, MAX_NODES, MAX_RELATIONS>
{
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::attributes::EnabledState;
    use crate::platform::node::CpuNode;
    use crate::platform::provenance::Provenance;

    const SMALL: usize = 8;
    const RELS: usize = 16;

    #[test]
    fn basic_insert_and_lookup() {
        let mut g: PlatformGraph<SMALL, RELS> =
            PlatformGraph::try_new(crate::platform::GraphId::new(99)).unwrap();
        let p = Provenance::synthetic(0, 0);
        let cpu = PlatformNode::Cpu(CpuNode::new(
            0,
            0x10,
            EnabledState::Enabled,
            true,
            crate::platform::attributes::ArchitectureClass::Synthetic,
            p,
        ));
        let id = g.insert_node(cpu).unwrap();
        let fetched = g.get_node(id).unwrap();
        assert_eq!(fetched.provenance(), p);
        assert_eq!(g.node_count(), 1);
    }

    #[test]
    fn stale_handle_is_detected() {
        let mut g: PlatformGraph<SMALL, RELS> =
            PlatformGraph::try_new(crate::platform::GraphId::new(99)).unwrap();
        let p = Provenance::synthetic(0, 0);
        let cpu = PlatformNode::Cpu(CpuNode::new(
            0,
            1,
            EnabledState::Enabled,
            false,
            crate::platform::attributes::ArchitectureClass::Synthetic,
            p,
        ));
        let id = g.insert_node(cpu).unwrap();

        // Simulate reuse by clearing slot manually (test only)
        g.raw_nodes_mut()[id.slot() as usize] = NodeSlot::default();
        let new_id = g
            .insert_node(PlatformNode::Cpu(CpuNode::new(
                0,
                2,
                EnabledState::Enabled,
                false,
                crate::platform::attributes::ArchitectureClass::Synthetic,
                p,
            )))
            .unwrap();

        // old id must now be stale
        assert!(matches!(
            g.get_node(id),
            Err(PlatformError::StaleNodeHandle)
        ));
        assert!(g.get_node(new_id).is_ok());
    }

    #[test]
    fn cannot_mutate_after_finalize() {
        let mut g: PlatformGraph<SMALL, RELS> =
            PlatformGraph::try_new(crate::platform::GraphId::new(99)).unwrap();
        g.finalize_internal().unwrap();
        let p = Provenance::synthetic(0, 0);
        let cpu = PlatformNode::Cpu(CpuNode::new(
            0,
            1,
            EnabledState::Enabled,
            true,
            crate::platform::attributes::ArchitectureClass::Synthetic,
            p,
        ));
        assert_eq!(
            g.insert_node(cpu),
            Err(PlatformError::MutationAfterFinalize)
        );
    }
}
