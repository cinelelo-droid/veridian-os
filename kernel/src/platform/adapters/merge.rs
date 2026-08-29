//! Transactional merge of an immutable [`AdapterFragment`] into a new
//! finalized [`crate::platform::PlatformGraph`].
//!
//! ## Contract
//!
//! - The base graph is never modified.
//! - The fragment is never modified.
//! - A private scratch [`crate::platform::PlatformGraphBuilder`] is
//!   created, used, and either finalized into the output or discarded on error.
//! - No partial builder or partial graph is returned to the caller.
//! - External endpoints resolve against the composed model by
//!   [`crate::platform::SemanticKey`].
//! - Local endpoints resolve only via the emitted [`FragmentNodeMap`].
//!
//! ## Implementation
//!
//! [`merge_fragment`] is a thin wrapper around
//! [`crate::platform::adapters::compose_fragments`] with a single input and
//! [`crate::platform::adapters::CompositionConflictPolicy::Reject`]. The multi-fragment engine is
//! the sole production merge path.
//!
//! ## Non-goals
//!
//! - In-place merge into a caller-owned builder
//! - Multi-fragment batching (see [`crate::platform::adapters::compose_fragments`])
//! - Hardcoded source precedence
//! - Real firmware parsers

use crate::platform::adapters::composition::{
    CompositionConflictPolicy, FragmentCompositionInput, SourceOrderKey, compose_fragments,
};
use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::fragment::{AdapterFragment, FragmentId, FragmentNodeId};
use core::iter::FusedIterator;
use crate::platform::{GraphId, NodeId, PlatformError, PlatformGraph};

/// Counters produced by a successful transactional merge.
///
/// All increments use checked arithmetic. Overflow yields
/// [`AdapterError::CounterOverflow`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MergeReport {
    /// Nodes copied from the base graph into the scratch builder.
    pub base_nodes_copied: u32,
    /// Relations copied from the base graph into the scratch builder.
    pub base_relations_copied: u32,

    /// Fragment nodes that created a new entry in the output graph.
    pub fragment_nodes_inserted: u32,
    /// Fragment nodes that reused an existing base semantic node.
    pub fragment_nodes_reused: u32,

    /// Fragment relations that created a new entry in the output graph.
    pub fragment_relations_inserted: u32,
    /// Fragment relations that matched an already-present semantic relation.
    pub fragment_relations_reused: u32,

    /// External `SemanticKey` endpoints successfully resolved.
    ///
    /// Equals `external_from_base + external_from_fragments` from the underlying
    /// composition report. For a single-fragment merge, fragment-origin
    /// externals must be zero.
    pub external_references_resolved: u32,
}

/// Association between a fragment-local handle and an output-graph
/// [`crate::platform::NodeId`].
///
/// The graph node may be newly inserted or reused from a base semantic match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FragmentNodeBinding {
    /// Local handle from the source fragment.
    pub fragment_node: FragmentNodeId,
    /// Node identity in the newly finalized output graph.
    pub graph_node: NodeId,
}

/// Immutable map from fragment-local handles to output-graph node ids.
///
/// Built only by a successful [`merge_fragment`] or composition. Fields are private.
pub struct FragmentNodeMap<const MAX_FRAGMENT_NODES: usize> {
    fragment_id: FragmentId,
    bindings: [Option<FragmentNodeBinding>; MAX_FRAGMENT_NODES],
    binding_count: usize,
}

impl<const N: usize> FragmentNodeMap<N> {
    /// Creates an empty map bound to `fragment_id` (composition / merge engine).
    pub(crate) fn empty(fragment_id: FragmentId) -> Self {
        FragmentNodeMap {
            fragment_id,
            bindings: [None; N],
            binding_count: 0,
        }
    }

    /// Appends one binding in emission order (composition / merge engine).
    pub(crate) fn push(&mut self, binding: FragmentNodeBinding) -> Result<()> {
        if self.binding_count >= N {
            // Fragment node count is bounded by FRAGMENT_NODES = N; overflow
            // here indicates an inconsistent fragment or internal bug.
            return Err(AdapterError::Model(PlatformError::InconsistentModel));
        }
        self.bindings[self.binding_count] = Some(binding);
        self.binding_count += 1;
        Ok(())
    }

    /// Owning fragment identity of every handle in this map.
    pub const fn fragment_id(&self) -> FragmentId {
        self.fragment_id
    }

    /// Number of bindings (one per fragment node, including reused nodes).
    pub const fn len(&self) -> usize {
        self.binding_count
    }

    /// True when the fragment contributed no nodes.
    pub const fn is_empty(&self) -> bool {
        self.binding_count == 0
    }

    /// Resolves a local fragment handle to its output-graph
    /// [`crate::platform::NodeId`].
    ///
    /// Precedence:
    /// 1. [`AdapterError::InvalidFragmentId`]
    /// 2. [`AdapterError::ForeignFragmentNodeId`]
    /// 3. [`AdapterError::InvalidFragmentNodeId`]
    pub fn resolve(&self, id: FragmentNodeId) -> Result<NodeId> {
        if id.fragment_id().is_invalid() {
            return Err(AdapterError::InvalidFragmentId);
        }
        if id.fragment_id() != self.fragment_id {
            return Err(AdapterError::ForeignFragmentNodeId);
        }
        for i in 0..self.binding_count {
            if let Some(binding) = self.bindings[i]
                && binding.fragment_node == id
            {
                return Ok(binding.graph_node);
            }
        }
        Err(AdapterError::InvalidFragmentNodeId)
    }

    /// Iterates bindings in fragment emission order.
    pub fn iter(&self) -> impl Clone + FusedIterator<Item = &FragmentNodeBinding> {
        FragmentNodeMapIter {
            bindings: &self.bindings,
            binding_count: self.binding_count,
            index: 0,
        }
    }
}

#[derive(Clone)]
struct FragmentNodeMapIter<'a, const N: usize> {
    bindings: &'a [Option<FragmentNodeBinding>; N],
    binding_count: usize,
    index: usize,
}

impl<'a, const N: usize> Iterator for FragmentNodeMapIter<'a, N> {
    type Item = &'a FragmentNodeBinding;

    fn next(&mut self) -> Option<Self::Item> {
        while self.index < self.binding_count {
            let i = self.index;
            self.index += 1;
            if let Some(ref binding) = self.bindings[i] {
                return Some(binding);
            }
        }
        None
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.binding_count.saturating_sub(self.index);
        (remaining, Some(remaining))
    }
}

impl<const N: usize> FusedIterator for FragmentNodeMapIter<'_, N> {}

/// Immutable result of a successful transactional fragment merge.
///
/// Contains a finalized output graph, a merge report, and the fragment→graph
/// node mapping. No scratch builder is exposed.
pub struct FragmentMergeOutput<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_FRAGMENT_NODES: usize,
> {
    graph: PlatformGraph<MAX_NODES, MAX_RELATIONS>,
    report: MergeReport,
    node_map: FragmentNodeMap<MAX_FRAGMENT_NODES>,
}

impl<const N: usize, const R: usize, const F: usize> FragmentMergeOutput<N, R, F> {
    /// Borrowed finalized output graph.
    pub const fn graph(&self) -> &PlatformGraph<N, R> {
        &self.graph
    }

    /// Borrowed merge counters.
    pub const fn report(&self) -> &MergeReport {
        &self.report
    }

    /// Borrowed fragment-local → output-graph node map.
    pub const fn node_map(&self) -> &FragmentNodeMap<F> {
        &self.node_map
    }

    /// Consumes the output into its parts.
    pub fn into_parts(self) -> (PlatformGraph<N, R>, MergeReport, FragmentNodeMap<F>) {
        (self.graph, self.report, self.node_map)
    }
}

/// Transactionally merges an immutable fragment into a copy of a finalized base graph.
///
/// Implemented as a single-fragment call to [`crate::platform::adapters::compose_fragments`] with
/// [`CompositionConflictPolicy::Reject`]. On any error the scratch builder is
/// dropped, the base and fragment remain intact, and no partial state is returned.
///
/// Type parameters:
/// - `BASE_*` — capacities of the input base graph type
/// - `FRAGMENT_*` — capacities of the input fragment type
/// - `OUTPUT_*` — capacities of the scratch builder / output graph
pub fn merge_fragment<
    const BASE_NODES: usize,
    const BASE_RELATIONS: usize,
    const FRAGMENT_NODES: usize,
    const FRAGMENT_RELATIONS: usize,
    const OUTPUT_NODES: usize,
    const OUTPUT_RELATIONS: usize,
>(
    base: &PlatformGraph<BASE_NODES, BASE_RELATIONS>,
    fragment: &AdapterFragment<FRAGMENT_NODES, FRAGMENT_RELATIONS>,
    destination_graph_id: GraphId,
) -> Result<FragmentMergeOutput<OUTPUT_NODES, OUTPUT_RELATIONS, FRAGMENT_NODES>> {
    let inputs = [FragmentCompositionInput::new(
        SourceOrderKey::new(0, 0),
        fragment,
    )];

    let composed = compose_fragments::<
        BASE_NODES,
        BASE_RELATIONS,
        FRAGMENT_NODES,
        FRAGMENT_RELATIONS,
        OUTPUT_NODES,
        OUTPUT_RELATIONS,
        1,
    >(
        base,
        &inputs,
        destination_graph_id,
        CompositionConflictPolicy::Reject,
    )?;

    let (graph, composition_report, index) = composed.into_parts();

    // Exactly one fragment entry.
    let mut entry_iter = index.iter();
    let entry = entry_iter
        .next()
        .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
    if entry_iter.next().is_some() {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }
    if composition_report.fragments_processed != 1 {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }

    // Single-fragment merge: externals can only resolve against the base.
    if composition_report.external_from_fragments != 0 || entry.stats().external_from_fragments != 0
    {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }

    let external_references_resolved = composition_report
        .external_from_base
        .checked_add(composition_report.external_from_fragments)
        .ok_or(AdapterError::CounterOverflow)?;

    let report = MergeReport {
        base_nodes_copied: composition_report.base_nodes_copied,
        base_relations_copied: composition_report.base_relations_copied,
        fragment_nodes_inserted: entry.stats().nodes_inserted,
        fragment_nodes_reused: entry.stats().nodes_reused,
        fragment_relations_inserted: entry.stats().relations_inserted,
        fragment_relations_reused: entry.stats().relations_reused,
        external_references_resolved,
    };

    // Defensive: suppressed counters must be zero under Reject + one fragment.
    if entry.stats().nodes_suppressed != 0 || entry.stats().relations_suppressed != 0 {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }

    // Move the sole entry's node map out of the index.
    // FragmentCompositionIndex does not expose take; rebuild from entry.
    let node_map = rebuild_node_map(entry.node_map())?;

    Ok(FragmentMergeOutput {
        graph,
        report,
        node_map,
    })
}

/// Copies bindings from a borrowed map into an owned map (merge API surface).
fn rebuild_node_map<const N: usize>(source: &FragmentNodeMap<N>) -> Result<FragmentNodeMap<N>> {
    let mut map = FragmentNodeMap::empty(source.fragment_id());
    for binding in source.iter() {
        map.push(*binding)?;
    }
    if map.len() != source.len() {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::adapters::fragment::{
        AdapterFragmentBuilder, AdapterRelationKind, FragmentEndpoint, FragmentRelation,
    };
    use crate::platform::attributes::{ArchitectureClass, EnabledState};
    use crate::platform::node::CpuNode;
    use crate::platform::{
        FirmwareSource, PlatformGraphBuilder, PlatformNode, Provenance, RelationKind,
    };

    fn prov(object: u64) -> Provenance {
        Provenance {
            source: FirmwareSource::Synthetic,
            source_instance: 0,
            source_object: object,
        }
    }

    fn cpu(hw: u64, object: u64) -> PlatformNode {
        PlatformNode::Cpu(CpuNode::new(
            0,
            hw,
            EnabledState::Enabled,
            false,
            ArchitectureClass::Synthetic,
            prov(object),
        ))
    }

    fn empty_base<const N: usize, const R: usize>(gid: u32) -> PlatformGraph<N, R> {
        PlatformGraphBuilder::<N, R>::try_new(GraphId::new(gid))
            .unwrap()
            .finalize()
            .unwrap()
    }

    #[test]
    fn merge_empty_base_two_cpus() {
        let base = empty_base::<8, 8>(1);
        let mut fb = AdapterFragmentBuilder::<4, 0>::try_new(
            FragmentId::new(10),
            FirmwareSource::Synthetic,
            0,
        )
        .unwrap();
        let a = fb.add_node(cpu(1, 1)).unwrap();
        let b = fb.add_node(cpu(2, 2)).unwrap();
        let fragment = fb.finalize().unwrap();

        let out: FragmentMergeOutput<8, 8, 4> =
            merge_fragment(&base, &fragment, GraphId::new(200)).unwrap();

        assert_eq!(out.graph().graph_id(), GraphId::new(200));
        assert!(out.graph().is_finalized());
        assert_eq!(out.graph().node_count(), 2);
        assert_eq!(out.report().fragment_nodes_inserted, 2);
        assert_eq!(out.report().fragment_nodes_reused, 0);
        assert_eq!(out.node_map().len(), 2);
        assert_eq!(
            out.node_map().resolve(a).unwrap().graph_id(),
            GraphId::new(200)
        );
        assert_eq!(
            out.node_map().resolve(b).unwrap().graph_id(),
            GraphId::new(200)
        );
        assert_eq!(base.node_count(), 0);
        assert_eq!(fragment.node_count(), 2);
    }

    #[test]
    fn invalid_and_colliding_graph_ids() {
        let base = empty_base::<4, 4>(7);
        let fragment = AdapterFragmentBuilder::<0, 0>::try_new(
            FragmentId::new(1),
            FirmwareSource::Synthetic,
            0,
        )
        .unwrap()
        .finalize()
        .unwrap();

        match merge_fragment::<4, 4, 0, 0, 4, 4>(&base, &fragment, GraphId::invalid()) {
            Err(err) => assert_eq!(err, AdapterError::InvalidDestinationGraphId),
            Ok(_) => panic!("invalid destination GraphId must be rejected"),
        }

        match merge_fragment::<4, 4, 0, 0, 4, 4>(&base, &fragment, GraphId::new(7)) {
            Err(err) => assert_eq!(err, AdapterError::DestinationGraphIdCollision),
            Ok(_) => panic!("colliding destination GraphId must be rejected"),
        }
    }

    #[test]
    fn not_finalized_base_rejected() {
        let base: PlatformGraph<4, 4> = PlatformGraph::try_new(GraphId::new(1)).unwrap();
        let fragment = AdapterFragmentBuilder::<0, 0>::try_new(
            FragmentId::new(1),
            FirmwareSource::Synthetic,
            0,
        )
        .unwrap()
        .finalize()
        .unwrap();
        match merge_fragment::<4, 4, 0, 0, 4, 4>(&base, &fragment, GraphId::new(2)) {
            Err(err) => assert_eq!(err, AdapterError::Model(PlatformError::NotFinalized)),
            Ok(_) => panic!("non-finalized base must be rejected"),
        }
    }

    #[test]
    fn node_map_resolve_foreign_and_valid() {
        let base = empty_base::<4, 4>(1);
        let mut fb = AdapterFragmentBuilder::<2, 0>::try_new(
            FragmentId::new(5),
            FirmwareSource::Synthetic,
            0,
        )
        .unwrap();
        let local = fb.add_node(cpu(1, 1)).unwrap();
        let fragment = fb.finalize().unwrap();
        let out: FragmentMergeOutput<4, 4, 2> =
            merge_fragment(&base, &fragment, GraphId::new(9)).unwrap();
        let map = out.node_map();

        assert!(map.resolve(local).is_ok());
        assert_eq!(map.fragment_id(), FragmentId::new(5));
        assert_eq!(map.len(), 1);
        assert!(!map.is_empty());

        let mut fb2 = AdapterFragmentBuilder::<1, 0>::try_new(
            FragmentId::new(99),
            FirmwareSource::Synthetic,
            0,
        )
        .unwrap();
        let foreign = fb2.add_node(cpu(9, 9)).unwrap();
        assert_eq!(
            map.resolve(foreign),
            Err(AdapterError::ForeignFragmentNodeId)
        );

        // Clone + fused iterator over emission order.
        let mut it = map.iter().clone();
        assert_eq!(it.next().map(|b| b.fragment_node), Some(local));
        assert!(it.next().is_none());
        assert!(it.next().is_none());
    }

    #[test]
    fn relation_mapping_uses_model_kind() {
        let base = empty_base::<8, 8>(1);
        let mut fb = AdapterFragmentBuilder::<4, 4>::try_new(
            FragmentId::new(3),
            FirmwareSource::Synthetic,
            0,
        )
        .unwrap();
        let device = fb
            .add_node(PlatformNode::Device(
                crate::platform::node::DeviceNode::new(
                    crate::platform::attributes::DeviceClass::Network,
                    crate::platform::attributes::DeviceLocator::Virtual {
                        transport: 0,
                        identifier: 1,
                    },
                    crate::platform::attributes::DeviceCapabilities::from_bits(0),
                    prov(1),
                ),
            ))
            .unwrap();
        let bus = fb
            .add_node(PlatformNode::Bus(crate::platform::node::BusNode {
                bus_id: 0,
                class: crate::platform::attributes::BusClass::Platform,
                addressing_domain: 0,
                hotplug_capable: false,
                dma_capable: true,
                provenance: prov(2),
            }))
            .unwrap();
        fb.add_relation(FragmentRelation {
            kind: AdapterRelationKind::BusParent,
            source: FragmentEndpoint::Local(device),
            target: FragmentEndpoint::Local(bus),
        })
        .unwrap();
        let fragment = fb.finalize().unwrap();

        let out: FragmentMergeOutput<8, 8, 4> =
            merge_fragment(&base, &fragment, GraphId::new(50)).unwrap();
        assert_eq!(out.report().fragment_relations_inserted, 1);
        let rel = out.graph().iter_relations().next().unwrap();
        assert_eq!(rel.kind, RelationKind::AttachedToBus);
        assert_eq!(rel.flags, 0);
    }
}
