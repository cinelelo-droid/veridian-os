//! Builder API for constructing a `PlatformGraph`.
//!
//! Guarantees:
//! - Every operation is transactional (failure leaves graph unchanged).
//! - Capacity checked before mutation.
//! - No partial state visible on error.
//! - Handles from one builder are not accepted by another.

use crate::platform::error::{PlatformError, Result};
use crate::platform::graph::PlatformGraph;
use crate::platform::id::NodeId;
use crate::platform::node::PlatformNode;
use crate::platform::relation::{Relation, is_relation_compatible};
use crate::platform::validation;

const DEFAULT_N: usize = crate::platform::DEFAULT_MAX_NODES;
const DEFAULT_R: usize = crate::platform::DEFAULT_MAX_RELATIONS;

/// A builder for a platform graph with fixed capacities.
///
/// After `finalize()`, you get an immutable `PlatformGraph`.
pub struct PlatformGraphBuilder<
    const MAX_NODES: usize = DEFAULT_N,
    const MAX_RELATIONS: usize = DEFAULT_R,
> {
    graph: PlatformGraph<MAX_NODES, MAX_RELATIONS>,
    /// Tracks whether we are still building.
    building: bool,
}

impl<const N: usize, const R: usize> PlatformGraphBuilder<N, R> {
    /// Create a fresh builder bound to the given `GraphId`.
    ///
    /// Fails with [`PlatformError::UnsupportedNodeCapacity`] when `MAX_NODES`
    /// is not fully representable by the `u16` slot field of [`NodeId`].
    pub fn try_new(graph_id: crate::platform::GraphId) -> Result<Self> {
        Ok(PlatformGraphBuilder {
            graph: PlatformGraph::try_new(graph_id)?,
            building: true,
        })
    }

    /// Returns the GraphId this builder (and resulting graph) is bound to.
    pub fn graph_id(&self) -> crate::platform::GraphId {
        self.graph.graph_id()
    }

    /// Number of nodes currently in the builder.
    pub fn node_count(&self) -> usize {
        self.graph.node_count()
    }

    /// Number of relations.
    pub fn relation_count(&self) -> usize {
        self.graph.relation_count()
    }

    /// Add a node. Returns the stable `NodeId` for later relations.
    ///
    /// The insert is atomic: on any error the graph state is unchanged.
    pub fn add_node(&mut self, node: PlatformNode) -> Result<NodeId> {
        if !self.building {
            return Err(PlatformError::MutationAfterFinalize);
        }

        // Local validation first (cheap and prevents bad data)
        validation::validate_local(&node)?;

        // Semantic duplicate / conflict check (per Fase.md strict policy)
        if let Some(existing_id) = self.find_by_semantic_key_internal(&node) {
            let existing = self.graph.get_node(existing_id)?;
            if node.semantic_eq_ignoring_provenance(existing) {
                // Same key + same semantic payload (provenance ignored) → reuse
                return Ok(existing_id);
            } else {
                // Same key, different payload → conflict
                return Err(PlatformError::ConflictingNode);
            }
        }

        // Memory-specific overlap policy check (after semantic identity, before insert).
        // This enforces P1-R2C rules: only None or Allowed are accepted.
        // Transactional: error here means insert never happens.
        if let crate::platform::node::PlatformNode::MemoryRegion(m) = &node {
            crate::platform::memory::validate_candidate_memory_region(&self.graph, m)?;
        }

        let id = self.graph.insert_node(node)?;
        Ok(id)
    }

    fn find_by_semantic_key_internal(&self, node: &PlatformNode) -> Option<NodeId> {
        for (id, existing) in self.graph.iter_nodes() {
            if node.semantic_key() == existing.semantic_key() {
                return Some(id);
            }
        }
        None
    }

    /// Add a relation between two previously inserted nodes.
    ///
    /// Validation order (must be strictly observed for transactional semantics):
    /// 1. builder still in construction
    /// 2. source validated (get_node)
    /// 3. target validated (get_node)
    /// 4. reject self-edge
    /// 5. RelationKind × NodeKind × NodeKind matrix
    /// 6. local flags (validate_relation_local)
    /// 7. semantic duplicate or cardinality (singular families)
    /// 8. transactional insert (exact dupe for non-singular also here)
    ///
    /// Precedence for flags errors:
    ///   ForeignNodeId + bad flags  → ForeignNodeId
    ///   self-edge + bad flags      → SelfRelationForbidden
    ///   incompatible + bad flags   → IncompatibleRelation
    ///   valid endpoints + bad flags → InvalidBitmask
    ///
    /// Fully transactional: on any error, relation_count is unchanged and
    /// no partial state is visible.
    pub fn add_relation(&mut self, relation: Relation) -> Result<()> {
        if !self.building {
            return Err(PlatformError::MutationAfterFinalize);
        }

        // Endpoints validated via get_node (propagates precise errors; no blanket PendingRelation).
        let src_node = self.graph.get_node(relation.source)?;
        let tgt_node = self.graph.get_node(relation.target)?;

        // No self-edges for any relation kind (including AliasOf).
        if relation.source == relation.target {
            return Err(PlatformError::SelfRelationForbidden);
        }

        // RelationKind × NodeKind × NodeKind must be compatible per central matrix.
        if !is_relation_compatible(relation.kind, src_node.kind(), tgt_node.kind()) {
            return Err(PlatformError::IncompatibleRelation);
        }

        // Local flags validation (authority). After matrix so earlier errors win.
        crate::platform::validation::validate_relation_local(&relation)?;

        // Cardinality / singular parent policy + semantic duplicate detection
        // (centralized; catches cross-syntax equivalents and MultipleParentsForbidden).
        crate::platform::validation::validate_candidate_cardinality(
            &self.graph,
            &relation,
            src_node.kind(),
            tgt_node.kind(),
        )?;

        // Insert (exact-dupe check inside for any remaining cases).
        self.graph.insert_relation(relation)
    }

    /// Perform structural validation without finalizing.
    pub fn validate_structural(&self) -> Result<()> {
        validation::validate_structural(&self.graph)
    }

    /// Finalize the graph.
    ///
    /// This:
    /// - Runs full structural validation
    /// - Makes the graph immutable
    /// - Does **not** reorder nodes or relations (insertion order is preserved;
    ///   use `CanonicalSnapshot::from_graph` for the ordered representation)
    pub fn finalize(mut self) -> Result<PlatformGraph<N, R>> {
        if !self.building {
            return Err(PlatformError::InvalidOperation);
        }

        validation::validate_final(&self.graph)?;
        self.graph.finalize_internal()?;
        self.building = false;

        Ok(self.graph)
    }

    /// Access the underlying graph for advanced queries (before finalize).
    /// Only for internal / testing use.
    #[allow(dead_code)]
    pub(crate) fn graph(&self) -> &PlatformGraph<N, R> {
        &self.graph
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::attributes::{
        ArchitectureClass, DeviceCapabilities, DeviceClass, DeviceLocator, EnabledState,
    };
    use crate::platform::node::{CpuNode, DeviceNode};
    use crate::platform::provenance::Provenance;

    #[test]
    fn builder_basic_flow() {
        let mut b: PlatformGraphBuilder<16, 32> =
            PlatformGraphBuilder::try_new(crate::platform::GraphId::new(50)).unwrap();
        let p = Provenance::synthetic(0, 0);

        let cpu = PlatformNode::Cpu(CpuNode::new(
            0,
            0xabc,
            EnabledState::Enabled,
            true,
            ArchitectureClass::Synthetic,
            p,
        ));
        let _cpu_id = b.add_node(cpu).unwrap();

        let dev = PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Virtual {
                transport: 1,
                identifier: 99,
            },
            DeviceCapabilities::from_bits(0),
            p,
        ));
        let _dev_id = b.add_node(dev).unwrap();

        let g = b.finalize().unwrap();
        assert!(g.is_finalized());
        assert_eq!(g.node_count(), 2);
    }

    #[test]
    fn duplicate_semantic_key_policy() {
        let mut b: PlatformGraphBuilder<8, 8> =
            PlatformGraphBuilder::try_new(crate::platform::GraphId::new(51)).unwrap();
        let p = Provenance::synthetic(0, 0);
        let cpu1 = PlatformNode::Cpu(CpuNode::new(
            0,
            1,
            EnabledState::Enabled,
            true,
            ArchitectureClass::Synthetic,
            p,
        ));
        let cpu2 = PlatformNode::Cpu(CpuNode::new(
            0,
            1,
            EnabledState::Enabled,
            true,
            ArchitectureClass::Synthetic,
            Provenance::acpi_like(1, 7),
        ));

        let id1 = b.add_node(cpu1).unwrap();
        // Same logical CPU, different provenance — for P1 we treat as identical and return first id
        let id2 = b.add_node(cpu2).unwrap();
        assert_eq!(id1, id2);
    }
}
