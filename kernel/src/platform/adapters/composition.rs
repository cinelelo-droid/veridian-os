//! Atomic multi-fragment composition with explicit deterministic source order.
//!
//! ## Contract
//!
//! - The base graph is never modified.
//! - Every fragment is never modified.
//! - A single private scratch [`crate::platform::PlatformGraphBuilder`]
//!   is created only after
//!   pre-validation, then finalized into the output or discarded on error.
//! - No partial graph, map, or report is returned on failure.
//! - Fragment processing order is determined solely by [`SourceOrderKey`],
//!   never by the input slice order, firmware enum ordinals, or fragment ids.
//! - The base is always more authoritative than every fragment.
//! - Cross-fragment conflicts follow [`CompositionConflictPolicy`].
//!
//! ## Uniform capacities
//!
//! All fragments in one [`compose_fragments`] call share the same const-generic
//! capacity class (`FRAGMENT_NODES` / `FRAGMENT_RELATIONS`). Occupied counts may
//! vary. Fragments are never copied into a heap-backed representation.
//!
//! ## Non-goals
//!
//! - Field-by-field merge of two [`crate::platform::PlatformNode`] values
//! - Hardcoded ACPI/DT/UEFI source precedence
//! - Heterogeneous fragment capacity classes in one call
//! - Real firmware parsers

use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::fragment::{
    AdapterFragment, AdapterRelationKind, FragmentEndpoint, FragmentId, FragmentNodeId,
    FragmentRelation,
};
use crate::platform::adapters::merge::{FragmentNodeBinding, FragmentNodeMap};
use core::iter::FusedIterator;
use crate::platform::{
    FirmwareSource, GraphId, NodeId, PlatformError, PlatformGraph, PlatformGraphBuilder, Relation,
    SemanticKey, SemanticNode,
};

// ---------------------------------------------------------------------------
// Source order
// ---------------------------------------------------------------------------

/// Explicit deterministic ordering key for one composition input.
///
/// Smaller `precedence` is processed first and has higher authority.
/// Smaller `sequence` breaks ties within the same precedence class.
///
/// The pair must be unique within a single composition call. It is never
/// inferred from firmware source enums, fragment ids, or slice order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceOrderKey {
    precedence: u16,
    sequence: u16,
}

impl SourceOrderKey {
    /// Creates an explicit source order key.
    pub const fn new(precedence: u16, sequence: u16) -> Self {
        SourceOrderKey {
            precedence,
            sequence,
        }
    }

    /// Precedence class (lower = earlier = higher authority).
    pub const fn precedence(self) -> u16 {
        self.precedence
    }

    /// Sequence within the precedence class (lower = earlier).
    pub const fn sequence(self) -> u16 {
        self.sequence
    }
}

// ---------------------------------------------------------------------------
// Input
// ---------------------------------------------------------------------------

/// One fragment input to [`compose_fragments`], with an explicit order key.
///
/// There is no trusted flag: every fragment is revalidated defensively.
#[derive(Clone, Copy)]
pub struct FragmentCompositionInput<'a, const MAX_NODES: usize, const MAX_RELATIONS: usize> {
    order: SourceOrderKey,
    fragment: &'a AdapterFragment<MAX_NODES, MAX_RELATIONS>,
}

impl<'a, const N: usize, const R: usize> FragmentCompositionInput<'a, N, R> {
    /// Binds a finalized fragment to an explicit source order key.
    pub const fn new(order: SourceOrderKey, fragment: &'a AdapterFragment<N, R>) -> Self {
        FragmentCompositionInput { order, fragment }
    }

    /// Explicit order key for this input.
    pub const fn order(&self) -> SourceOrderKey {
        self.order
    }

    /// Borrowed finalized fragment.
    pub const fn fragment(&self) -> &'a AdapterFragment<N, R> {
        self.fragment
    }
}

// ---------------------------------------------------------------------------
// Conflict policy
// ---------------------------------------------------------------------------

/// Policy for semantic conflicts **between fragments**.
///
/// Conflicts against the base are always rejected, regardless of this policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompositionConflictPolicy {
    /// Any cross-fragment semantic conflict fails the composition.
    Reject,
    /// The fragment with the earlier [`SourceOrderKey`] wins wholly.
    ///
    /// Nodes: the winner `PlatformNode` is preserved; the loser handle is
    /// rebound to the winner `NodeId`. Relations of the loser use that id.
    /// Singular relations: winner kept, loser suppressed.
    PreferEarlier,
}

// ---------------------------------------------------------------------------
// Stats / report
// ---------------------------------------------------------------------------

/// Per-fragment composition counters (checked arithmetic).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FragmentCompositionStats {
    /// Nodes inserted into the output by this fragment.
    pub nodes_inserted: u32,
    /// Nodes that reused an existing semantic node (base or earlier fragment).
    pub nodes_reused: u32,
    /// Nodes suppressed under [`CompositionConflictPolicy::PreferEarlier`].
    pub nodes_suppressed: u32,

    /// Relations inserted into the output by this fragment.
    pub relations_inserted: u32,
    /// Relations that matched an already-present semantic relation.
    pub relations_reused: u32,
    /// Relations suppressed under [`CompositionConflictPolicy::PreferEarlier`].
    pub relations_suppressed: u32,

    /// External endpoints resolved to a base-origin node (per occurrence).
    pub external_from_base: u32,
    /// External endpoints resolved to a fragment-origin node (per occurrence).
    pub external_from_fragments: u32,
}

impl FragmentCompositionStats {
    fn record_nodes_inserted(&mut self) -> Result<()> {
        self.nodes_inserted = self
            .nodes_inserted
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        Ok(())
    }

    fn record_nodes_reused(&mut self) -> Result<()> {
        self.nodes_reused = self
            .nodes_reused
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        Ok(())
    }

    fn record_nodes_suppressed(&mut self) -> Result<()> {
        self.nodes_suppressed = self
            .nodes_suppressed
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        Ok(())
    }

    fn record_relations_inserted(&mut self) -> Result<()> {
        self.relations_inserted = self
            .relations_inserted
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        Ok(())
    }

    fn record_relations_reused(&mut self) -> Result<()> {
        self.relations_reused = self
            .relations_reused
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        Ok(())
    }

    fn record_relations_suppressed(&mut self) -> Result<()> {
        self.relations_suppressed = self
            .relations_suppressed
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        Ok(())
    }

    fn record_external_from_base(&mut self) -> Result<()> {
        self.external_from_base = self
            .external_from_base
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        Ok(())
    }

    fn record_external_from_fragments(&mut self) -> Result<()> {
        self.external_from_fragments = self
            .external_from_fragments
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        Ok(())
    }
}

/// Global composition counters (checked arithmetic).
///
/// Aggregated fragment fields must equal the sum of per-fragment
/// [`FragmentCompositionStats`] before output construction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CompositionReport {
    /// Nodes copied from the base graph.
    pub base_nodes_copied: u32,
    /// Relations copied from the base graph.
    pub base_relations_copied: u32,

    /// Number of fragments processed.
    pub fragments_processed: u32,

    /// Sum of per-fragment nodes inserted.
    pub fragment_nodes_inserted: u32,
    /// Sum of per-fragment nodes reused.
    pub fragment_nodes_reused: u32,
    /// Sum of per-fragment nodes suppressed.
    pub fragment_nodes_suppressed: u32,

    /// Sum of per-fragment relations inserted.
    pub fragment_relations_inserted: u32,
    /// Sum of per-fragment relations reused.
    pub fragment_relations_reused: u32,
    /// Sum of per-fragment relations suppressed.
    pub fragment_relations_suppressed: u32,

    /// Sum of per-fragment external resolutions against base-origin nodes.
    pub external_from_base: u32,
    /// Sum of per-fragment external resolutions against fragment-origin nodes.
    pub external_from_fragments: u32,
}

impl CompositionReport {
    fn record_base_node_copied(&mut self) -> Result<()> {
        self.base_nodes_copied = self
            .base_nodes_copied
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        Ok(())
    }

    fn record_base_relation_copied(&mut self) -> Result<()> {
        self.base_relations_copied = self
            .base_relations_copied
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        Ok(())
    }

    fn record_fragment_processed(&mut self) -> Result<()> {
        self.fragments_processed = self
            .fragments_processed
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        Ok(())
    }

    fn absorb_fragment_stats(&mut self, stats: &FragmentCompositionStats) -> Result<()> {
        self.fragment_nodes_inserted = self
            .fragment_nodes_inserted
            .checked_add(stats.nodes_inserted)
            .ok_or(AdapterError::CounterOverflow)?;
        self.fragment_nodes_reused = self
            .fragment_nodes_reused
            .checked_add(stats.nodes_reused)
            .ok_or(AdapterError::CounterOverflow)?;
        self.fragment_nodes_suppressed = self
            .fragment_nodes_suppressed
            .checked_add(stats.nodes_suppressed)
            .ok_or(AdapterError::CounterOverflow)?;
        self.fragment_relations_inserted = self
            .fragment_relations_inserted
            .checked_add(stats.relations_inserted)
            .ok_or(AdapterError::CounterOverflow)?;
        self.fragment_relations_reused = self
            .fragment_relations_reused
            .checked_add(stats.relations_reused)
            .ok_or(AdapterError::CounterOverflow)?;
        self.fragment_relations_suppressed = self
            .fragment_relations_suppressed
            .checked_add(stats.relations_suppressed)
            .ok_or(AdapterError::CounterOverflow)?;
        self.external_from_base = self
            .external_from_base
            .checked_add(stats.external_from_base)
            .ok_or(AdapterError::CounterOverflow)?;
        self.external_from_fragments = self
            .external_from_fragments
            .checked_add(stats.external_from_fragments)
            .ok_or(AdapterError::CounterOverflow)?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Output entries / index
// ---------------------------------------------------------------------------

/// Per-fragment result entry produced by a successful composition.
///
/// Provenance / firmware source metadata is diagnostic only and never defines
/// precedence (that is solely [`SourceOrderKey`]).
pub struct FragmentCompositionEntry<const MAX_FRAGMENT_NODES: usize> {
    order: SourceOrderKey,
    fragment_id: FragmentId,
    source: FirmwareSource,
    source_instance: u32,
    stats: FragmentCompositionStats,
    node_map: FragmentNodeMap<MAX_FRAGMENT_NODES>,
}

impl<const MAX_FRAGMENT_NODES: usize> FragmentCompositionEntry<MAX_FRAGMENT_NODES> {
    /// Explicit source order key used for this fragment.
    pub const fn order(&self) -> SourceOrderKey {
        self.order
    }

    /// Fragment identity.
    pub const fn fragment_id(&self) -> FragmentId {
        self.fragment_id
    }

    /// Firmware source metadata from the fragment.
    pub const fn source(&self) -> FirmwareSource {
        self.source
    }

    /// Source instance metadata from the fragment.
    pub const fn source_instance(&self) -> u32 {
        self.source_instance
    }

    /// Per-fragment counters.
    pub const fn stats(&self) -> &FragmentCompositionStats {
        &self.stats
    }

    /// Fragment-local handle → output-graph node map.
    pub const fn node_map(&self) -> &FragmentNodeMap<MAX_FRAGMENT_NODES> {
        &self.node_map
    }
}

/// Immutable index of composition entries, ordered by [`SourceOrderKey`].
pub struct FragmentCompositionIndex<const MAX_FRAGMENTS: usize, const MAX_FRAGMENT_NODES: usize> {
    entries: [Option<FragmentCompositionEntry<MAX_FRAGMENT_NODES>>; MAX_FRAGMENTS],
    entry_count: usize,
}

impl<const MAX_FRAGMENTS: usize, const MAX_FRAGMENT_NODES: usize>
    FragmentCompositionIndex<MAX_FRAGMENTS, MAX_FRAGMENT_NODES>
{
    /// Number of fragment entries.
    pub const fn len(&self) -> usize {
        self.entry_count
    }

    /// True when no fragments were composed.
    pub const fn is_empty(&self) -> bool {
        self.entry_count == 0
    }

    /// Finds the entry for `fragment_id`.
    ///
    /// Precedence: [`AdapterError::InvalidFragmentId`] for the invalid sentinel
    /// or an unknown id.
    pub fn find(
        &self,
        fragment_id: FragmentId,
    ) -> Result<&FragmentCompositionEntry<MAX_FRAGMENT_NODES>> {
        if fragment_id.is_invalid() {
            return Err(AdapterError::InvalidFragmentId);
        }
        for i in 0..self.entry_count {
            if let Some(ref entry) = self.entries[i]
                && entry.fragment_id == fragment_id
            {
                return Ok(entry);
            }
        }
        Err(AdapterError::InvalidFragmentId)
    }

    /// Resolves a fragment-local handle through the matching entry map.
    ///
    /// Precedence:
    /// 1. [`AdapterError::InvalidFragmentId`]
    /// 2. [`AdapterError::ForeignFragmentNodeId`]
    /// 3. [`AdapterError::InvalidFragmentNodeId`]
    pub fn resolve(&self, id: FragmentNodeId) -> Result<NodeId> {
        if id.fragment_id().is_invalid() {
            return Err(AdapterError::InvalidFragmentId);
        }
        for i in 0..self.entry_count {
            if let Some(ref entry) = self.entries[i]
                && entry.fragment_id == id.fragment_id()
            {
                return entry.node_map.resolve(id);
            }
        }
        Err(AdapterError::ForeignFragmentNodeId)
    }

    /// Iterates entries in [`SourceOrderKey`] order.
    pub fn iter(
        &self,
    ) -> impl Clone + FusedIterator<Item = &FragmentCompositionEntry<MAX_FRAGMENT_NODES>> {
        FragmentCompositionIndexIter {
            entries: &self.entries,
            entry_count: self.entry_count,
            index: 0,
        }
    }
}

#[derive(Clone)]
struct FragmentCompositionIndexIter<'a, const MAX_FRAGMENTS: usize, const MAX_FRAGMENT_NODES: usize>
{
    entries: &'a [Option<FragmentCompositionEntry<MAX_FRAGMENT_NODES>>; MAX_FRAGMENTS],
    entry_count: usize,
    index: usize,
}

impl<'a, const MAX_FRAGMENTS: usize, const MAX_FRAGMENT_NODES: usize> Iterator
    for FragmentCompositionIndexIter<'a, MAX_FRAGMENTS, MAX_FRAGMENT_NODES>
{
    type Item = &'a FragmentCompositionEntry<MAX_FRAGMENT_NODES>;

    fn next(&mut self) -> Option<Self::Item> {
        while self.index < self.entry_count {
            let i = self.index;
            self.index += 1;
            if let Some(ref entry) = self.entries[i] {
                return Some(entry);
            }
        }
        None
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.entry_count.saturating_sub(self.index);
        (remaining, Some(remaining))
    }
}

impl<const MAX_FRAGMENTS: usize, const MAX_FRAGMENT_NODES: usize> FusedIterator
    for FragmentCompositionIndexIter<'_, MAX_FRAGMENTS, MAX_FRAGMENT_NODES>
{
}

/// Immutable result of a successful multi-fragment composition.
pub struct FragmentCompositionOutput<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_FRAGMENTS: usize,
    const MAX_FRAGMENT_NODES: usize,
> {
    graph: PlatformGraph<MAX_NODES, MAX_RELATIONS>,
    report: CompositionReport,
    fragments: FragmentCompositionIndex<MAX_FRAGMENTS, MAX_FRAGMENT_NODES>,
}

impl<
    const MAX_NODES: usize,
    const MAX_RELATIONS: usize,
    const MAX_FRAGMENTS: usize,
    const MAX_FRAGMENT_NODES: usize,
> FragmentCompositionOutput<MAX_NODES, MAX_RELATIONS, MAX_FRAGMENTS, MAX_FRAGMENT_NODES>
{
    /// Borrowed finalized output graph.
    pub const fn graph(&self) -> &PlatformGraph<MAX_NODES, MAX_RELATIONS> {
        &self.graph
    }

    /// Borrowed global composition report.
    pub const fn report(&self) -> &CompositionReport {
        &self.report
    }

    /// Borrowed per-fragment index (ordered by [`SourceOrderKey`]).
    pub const fn fragments(&self) -> &FragmentCompositionIndex<MAX_FRAGMENTS, MAX_FRAGMENT_NODES> {
        &self.fragments
    }

    /// Consumes the output into its parts.
    pub fn into_parts(
        self,
    ) -> (
        PlatformGraph<MAX_NODES, MAX_RELATIONS>,
        CompositionReport,
        FragmentCompositionIndex<MAX_FRAGMENTS, MAX_FRAGMENT_NODES>,
    ) {
        (self.graph, self.report, self.fragments)
    }
}

// ---------------------------------------------------------------------------
// Internal engine state
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ComposedNodeOrigin {
    Base,
    Fragment {
        fragment_id: FragmentId,
        order: SourceOrderKey,
    },
}

#[derive(Clone, Copy, Debug)]
struct ComposedNodeRecord {
    key: SemanticKey,
    semantic: SemanticNode,
    graph_node: NodeId,
    origin: ComposedNodeOrigin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BaseNodeBinding {
    old_node: NodeId,
    new_node: NodeId,
}

/// Tracks only singular decisions inserted by fragments in the current
/// composition. Base-owned decisions are deliberately absent.
#[derive(Clone, Copy, Debug)]
struct FragmentSingularRecord {
    kind: AdapterRelationKind,
    subject: NodeId,
    authority: NodeId,
    origin: FragmentId,
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Atomically composes a finalized base graph with zero or more finalized
/// fragments under an explicit deterministic source order.
///
/// All fragments in `fragments` share the same const-generic capacity class.
/// Occupied counts may vary. Processing order depends only on each input's
/// [`SourceOrderKey`], not on slice order.
///
/// On any error the private scratch builder is discarded and no partial state
/// is returned. The base and all fragments remain immutable.
pub fn compose_fragments<
    const BASE_NODES: usize,
    const BASE_RELATIONS: usize,
    const FRAGMENT_NODES: usize,
    const FRAGMENT_RELATIONS: usize,
    const OUTPUT_NODES: usize,
    const OUTPUT_RELATIONS: usize,
    const MAX_FRAGMENTS: usize,
>(
    base: &PlatformGraph<BASE_NODES, BASE_RELATIONS>,
    fragments: &[FragmentCompositionInput<'_, FRAGMENT_NODES, FRAGMENT_RELATIONS>],
    destination_graph_id: GraphId,
    conflict_policy: CompositionConflictPolicy,
) -> Result<FragmentCompositionOutput<OUTPUT_NODES, OUTPUT_RELATIONS, MAX_FRAGMENTS, FRAGMENT_NODES>>
{
    // --- Phase 0: validation (no scratch yet) --------------------------------
    if destination_graph_id == GraphId::invalid() {
        return Err(AdapterError::InvalidDestinationGraphId);
    }
    if destination_graph_id == base.graph_id() {
        return Err(AdapterError::DestinationGraphIdCollision);
    }
    if fragments.len() > MAX_FRAGMENTS {
        return Err(AdapterError::FragmentBatchCapacityExceeded);
    }

    // Single base validation for the whole composition (and for merge_fragment).
    let _view = base.query_view().map_err(AdapterError::from)?;

    if base.node_count() > OUTPUT_NODES {
        return Err(AdapterError::Model(PlatformError::NodeCapacityExceeded));
    }
    if base.relation_count() > OUTPUT_RELATIONS {
        return Err(AdapterError::Model(PlatformError::RelationCapacityExceeded));
    }

    let fragment_count = fragments.len();

    // Defensive fragment count consistency + identity uniqueness.
    // Duplicate FragmentId is reported before duplicate SourceOrderKey.
    for (i, input) in fragments.iter().enumerate() {
        let frag = input.fragment();
        let node_iter = frag.iter_nodes().count();
        let rel_iter = frag.iter_relations().count();
        if node_iter != frag.node_count() || rel_iter != frag.relation_count() {
            return Err(AdapterError::Model(PlatformError::InconsistentModel));
        }
        if frag.fragment_id().is_invalid() {
            return Err(AdapterError::InvalidFragmentId);
        }
        for prior in fragments.iter().take(i) {
            if prior.fragment().fragment_id() == frag.fragment_id() {
                return Err(AdapterError::DuplicateCompositionFragmentId {
                    fragment_id: frag.fragment_id(),
                });
            }
        }
    }
    for (i, input) in fragments.iter().enumerate() {
        for prior in fragments.iter().take(i) {
            if prior.order() == input.order() {
                return Err(AdapterError::DuplicateSourceOrderKey {
                    order: input.order(),
                });
            }
        }
    }

    // Deterministic order: sort indices by SourceOrderKey only.
    let mut sorted_indices = [0usize; MAX_FRAGMENTS];
    for (i, slot) in sorted_indices.iter_mut().enumerate().take(fragment_count) {
        *slot = i;
    }
    sorted_indices[..fragment_count].sort_unstable_by_key(|index| fragments[*index].order());

    // --- Scratch builder (only after pre-validation) -------------------------
    let mut scratch: PlatformGraphBuilder<OUTPUT_NODES, OUTPUT_RELATIONS> =
        PlatformGraphBuilder::try_new(destination_graph_id).map_err(AdapterError::from)?;

    let mut report = CompositionReport::default();
    let mut base_bindings: [Option<BaseNodeBinding>; BASE_NODES] = [None; BASE_NODES];
    let mut base_binding_count: usize = 0;

    let mut node_index: [Option<ComposedNodeRecord>; OUTPUT_NODES] = [None; OUTPUT_NODES];
    let mut node_index_count: usize = 0;

    // Working entries in SourceOrderKey order (same as sorted_indices).
    let mut entries: [Option<FragmentCompositionEntry<FRAGMENT_NODES>>; MAX_FRAGMENTS] =
        core::array::from_fn(|_| None);

    // --- Phase 1: copy base nodes --------------------------------------------
    let expected_base_nodes = base.node_count();
    let mut iterated_base_nodes = 0usize;
    for (old_id, node) in base.iter_nodes() {
        iterated_base_nodes = iterated_base_nodes
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        let before = scratch.node_count();
        let new_id = scratch.add_node(*node).map_err(AdapterError::from)?;
        let after = scratch.node_count();
        if after != before.checked_add(1).ok_or(AdapterError::CounterOverflow)? {
            return Err(AdapterError::Model(PlatformError::InconsistentModel));
        }
        if base_binding_count >= BASE_NODES || node_index_count >= OUTPUT_NODES {
            return Err(AdapterError::Model(PlatformError::InconsistentModel));
        }
        base_bindings[base_binding_count] = Some(BaseNodeBinding {
            old_node: old_id,
            new_node: new_id,
        });
        base_binding_count += 1;

        node_index[node_index_count] = Some(ComposedNodeRecord {
            key: node.semantic_key(),
            semantic: node.semantic_form(),
            graph_node: new_id,
            origin: ComposedNodeOrigin::Base,
        });
        node_index_count += 1;
        report.record_base_node_copied()?;
    }
    if iterated_base_nodes != expected_base_nodes
        || report.base_nodes_copied as usize != expected_base_nodes
    {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }

    // --- Phase 2: copy base relations ----------------------------------------
    let expected_base_relations = base.relation_count();
    let mut iterated_base_relations = 0usize;
    for relation in base.iter_relations() {
        iterated_base_relations = iterated_base_relations
            .checked_add(1)
            .ok_or(AdapterError::CounterOverflow)?;
        let new_source = remap_base_node(&base_bindings, base_binding_count, relation.source)?;
        let new_target = remap_base_node(&base_bindings, base_binding_count, relation.target)?;
        let remapped = Relation {
            kind: relation.kind,
            source: new_source,
            target: new_target,
            flags: relation.flags,
        };
        scratch.add_relation(remapped).map_err(AdapterError::from)?;
        report.record_base_relation_copied()?;
    }
    if iterated_base_relations != expected_base_relations
        || report.base_relations_copied as usize != expected_base_relations
    {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }

    // --- Phase 3: prepare entries + apply all fragment nodes -----------------
    // All nodes from all fragments are processed before any relation so that
    // forward and backward external references behave identically.
    for (entry_slot, &input_index) in sorted_indices[..fragment_count].iter().enumerate() {
        let input = &fragments[input_index];
        let frag = input.fragment();
        entries[entry_slot] = Some(FragmentCompositionEntry {
            order: input.order(),
            fragment_id: frag.fragment_id(),
            source: frag.source(),
            source_instance: frag.source_instance(),
            stats: FragmentCompositionStats::default(),
            node_map: FragmentNodeMap::empty(frag.fragment_id()),
        });
        report.record_fragment_processed()?;

        apply_fragment_nodes(
            frag,
            input.order(),
            conflict_policy,
            &mut scratch,
            &mut node_index,
            &mut node_index_count,
            entries[entry_slot]
                .as_mut()
                .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?,
        )?;
    }

    // Map consistency: every handle must resolve before relation phase.
    for (entry_slot, &input_index) in sorted_indices[..fragment_count].iter().enumerate() {
        let frag = fragments[input_index].fragment();
        let entry = entries[entry_slot]
            .as_ref()
            .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
        if entry.node_map.len() != frag.node_count() {
            return Err(AdapterError::Model(PlatformError::InconsistentModel));
        }
        let accounted = (entry.stats.nodes_inserted as u64)
            .checked_add(entry.stats.nodes_reused as u64)
            .and_then(|v| v.checked_add(entry.stats.nodes_suppressed as u64))
            .ok_or(AdapterError::CounterOverflow)?;
        if accounted != frag.node_count() as u64 {
            return Err(AdapterError::Model(PlatformError::InconsistentModel));
        }
    }

    // --- Phase 4: fragment relations (order: SourceOrderKey, then emission) --
    let mut singular_index: [Option<FragmentSingularRecord>; OUTPUT_RELATIONS] =
        [None; OUTPUT_RELATIONS];
    let mut singular_count: usize = 0;

    for (entry_slot, &input_index) in sorted_indices[..fragment_count].iter().enumerate() {
        let frag = fragments[input_index].fragment();
        // Split borrow: entry mut for stats/map; node index shared read.
        // Process relations one at a time with careful re-borrows.
        for frag_rel in frag.iter_relations() {
            apply_fragment_relation(
                frag_rel,
                frag.fragment_id(),
                conflict_policy,
                &mut entries,
                entry_slot,
                &node_index,
                node_index_count,
                &mut singular_index,
                &mut singular_count,
                &mut scratch,
            )?;
        }
    }

    // Absorb per-fragment stats into the global report and revalidate sums.
    for entry in entries.iter().take(fragment_count) {
        let entry = entry
            .as_ref()
            .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
        report.absorb_fragment_stats(&entry.stats)?;
    }
    revalidate_report_against_entries(&report, &entries, fragment_count)?;

    // --- Phase 5: finalize ---------------------------------------------------
    let graph = scratch.finalize().map_err(AdapterError::from)?;

    let index = FragmentCompositionIndex {
        entries,
        entry_count: fragment_count,
    };

    Ok(FragmentCompositionOutput {
        graph,
        report,
        fragments: index,
    })
}

// ---------------------------------------------------------------------------
// Engine helpers
// ---------------------------------------------------------------------------

fn remap_base_node<const N: usize>(
    bindings: &[Option<BaseNodeBinding>; N],
    count: usize,
    old: NodeId,
) -> Result<NodeId> {
    for binding in bindings.iter().take(count).flatten() {
        if binding.old_node == old {
            return Ok(binding.new_node);
        }
    }
    Err(AdapterError::Model(PlatformError::InconsistentModel))
}

fn find_node_record(
    index: &[Option<ComposedNodeRecord>],
    count: usize,
    key: SemanticKey,
) -> Option<ComposedNodeRecord> {
    for record in index.iter().take(count).flatten() {
        if record.key == key {
            return Some(*record);
        }
    }
    None
}

fn apply_fragment_nodes<
    const FRAGMENT_NODES: usize,
    const FRAGMENT_RELATIONS: usize,
    const OUTPUT_NODES: usize,
    const OUTPUT_RELATIONS: usize,
>(
    frag: &AdapterFragment<FRAGMENT_NODES, FRAGMENT_RELATIONS>,
    order: SourceOrderKey,
    conflict_policy: CompositionConflictPolicy,
    scratch: &mut PlatformGraphBuilder<OUTPUT_NODES, OUTPUT_RELATIONS>,
    node_index: &mut [Option<ComposedNodeRecord>; OUTPUT_NODES],
    node_index_count: &mut usize,
    entry: &mut FragmentCompositionEntry<FRAGMENT_NODES>,
) -> Result<()> {
    for (fragment_node_id, node) in frag.iter_nodes() {
        if fragment_node_id.fragment_id().is_invalid() {
            return Err(AdapterError::InvalidFragmentId);
        }
        if fragment_node_id.fragment_id() != frag.fragment_id() {
            return Err(AdapterError::ForeignFragmentNodeId);
        }

        let key = node.semantic_key();
        let semantic = node.semantic_form();

        if let Some(existing) = find_node_record(node_index, *node_index_count, key) {
            if existing.semantic == semantic {
                // Same key + same form → reuse; preserve first provenance.
                entry.node_map.push(FragmentNodeBinding {
                    fragment_node: fragment_node_id,
                    graph_node: existing.graph_node,
                })?;
                entry.stats.record_nodes_reused()?;
                continue;
            }

            // Same key, different form.
            match existing.origin {
                ComposedNodeOrigin::Base => {
                    return Err(AdapterError::Model(PlatformError::ConflictingNode));
                }
                ComposedNodeOrigin::Fragment {
                    fragment_id: winner,
                    ..
                } => match conflict_policy {
                    CompositionConflictPolicy::Reject => {
                        return Err(AdapterError::CrossFragmentNodeConflict {
                            key,
                            winner,
                            challenger: frag.fragment_id(),
                        });
                    }
                    CompositionConflictPolicy::PreferEarlier => {
                        // Keep winner wholly; rebind challenger handle.
                        entry.node_map.push(FragmentNodeBinding {
                            fragment_node: fragment_node_id,
                            graph_node: existing.graph_node,
                        })?;
                        entry.stats.record_nodes_suppressed()?;
                        continue;
                    }
                },
            }
        }

        // No existing key → insert.
        let before = scratch.node_count();
        let graph_node = scratch.add_node(*node).map_err(AdapterError::from)?;
        let after = scratch.node_count();
        match after.checked_sub(before) {
            Some(1) => {}
            Some(0) | Some(_) | None => {
                // Only before or before+1 are legal; any other delta is inconsistent.
                // A zero delta here means the global index missed an existing key.
                if after == before {
                    return Err(AdapterError::Model(PlatformError::InconsistentModel));
                }
                return Err(AdapterError::Model(PlatformError::InconsistentModel));
            }
        }
        // Strengthen: accept only after == before + 1 for new inserts.
        if after != before.checked_add(1).ok_or(AdapterError::CounterOverflow)? {
            return Err(AdapterError::Model(PlatformError::InconsistentModel));
        }

        if *node_index_count >= OUTPUT_NODES {
            return Err(AdapterError::Model(PlatformError::InconsistentModel));
        }
        node_index[*node_index_count] = Some(ComposedNodeRecord {
            key,
            semantic,
            graph_node,
            origin: ComposedNodeOrigin::Fragment {
                fragment_id: frag.fragment_id(),
                order,
            },
        });
        *node_index_count += 1;

        entry.node_map.push(FragmentNodeBinding {
            fragment_node: fragment_node_id,
            graph_node,
        })?;
        entry.stats.record_nodes_inserted()?;
    }
    Ok(())
}

fn resolve_composed_external(
    key: SemanticKey,
    node_index: &[Option<ComposedNodeRecord>],
    node_index_count: usize,
    stats: &mut FragmentCompositionStats,
) -> Result<(NodeId, ComposedNodeOrigin)> {
    match find_node_record(node_index, node_index_count, key) {
        Some(record) => {
            match record.origin {
                ComposedNodeOrigin::Base => stats.record_external_from_base()?,
                ComposedNodeOrigin::Fragment { .. } => stats.record_external_from_fragments()?,
            }
            Ok((record.graph_node, record.origin))
        }
        None => Err(AdapterError::UnresolvedExternalReference { key }),
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_fragment_relation<
    const FRAGMENT_NODES: usize,
    const OUTPUT_NODES: usize,
    const OUTPUT_RELATIONS: usize,
    const MAX_FRAGMENTS: usize,
>(
    frag_rel: &FragmentRelation,
    fragment_id: FragmentId,
    conflict_policy: CompositionConflictPolicy,
    entries: &mut [Option<FragmentCompositionEntry<FRAGMENT_NODES>>; MAX_FRAGMENTS],
    entry_slot: usize,
    node_index: &[Option<ComposedNodeRecord>; OUTPUT_NODES],
    node_index_count: usize,
    singular_index: &mut [Option<FragmentSingularRecord>; OUTPUT_RELATIONS],
    singular_count: &mut usize,
    scratch: &mut PlatformGraphBuilder<OUTPUT_NODES, OUTPUT_RELATIONS>,
) -> Result<()> {
    // Resolve endpoints while holding a temporary split on stats via careful scope.
    let (source, target) = {
        let entry = entries[entry_slot]
            .as_mut()
            .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
        let source = match frag_rel.source {
            FragmentEndpoint::Local(id) => entry.node_map.resolve(id)?,
            FragmentEndpoint::External(key) => {
                resolve_composed_external(key, node_index, node_index_count, &mut entry.stats)?.0
            }
        };
        let target = match frag_rel.target {
            FragmentEndpoint::Local(id) => entry.node_map.resolve(id)?,
            FragmentEndpoint::External(key) => {
                resolve_composed_external(key, node_index, node_index_count, &mut entry.stats)?.0
            }
        };
        (source, target)
    };

    let model_kind = frag_rel.kind.model_relation_kind();

    if source == target {
        return Err(AdapterError::CompositionRelationCollapsedToSelf {
            kind: model_kind,
            fragment_id,
        });
    }

    // Singular cross-fragment arbitration via the fragment singular index.
    if frag_rel.kind.is_singular()
        && let Some(existing) =
            find_singular(singular_index, *singular_count, frag_rel.kind, source)
    {
        if existing.authority == target {
            // Exact singular reuse across fragments.
            let entry = entries[entry_slot]
                .as_mut()
                .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
            entry.stats.record_relations_reused()?;
            return Ok(());
        }
        // Same subject + kind, different authority.
        match conflict_policy {
            CompositionConflictPolicy::Reject => {
                return Err(AdapterError::CrossFragmentRelationConflict {
                    kind: model_kind,
                    winner: existing.origin,
                    challenger: fragment_id,
                });
            }
            CompositionConflictPolicy::PreferEarlier => {
                let entry = entries[entry_slot]
                    .as_mut()
                    .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
                entry.stats.record_relations_suppressed()?;
                return Ok(());
            }
        }
    }

    let relation = Relation::new(model_kind, source, target);
    match scratch.add_relation(relation) {
        Ok(()) => {
            if frag_rel.kind.is_singular() {
                if *singular_count >= OUTPUT_RELATIONS {
                    return Err(AdapterError::Model(PlatformError::InconsistentModel));
                }
                singular_index[*singular_count] = Some(FragmentSingularRecord {
                    kind: frag_rel.kind,
                    subject: source,
                    authority: target,
                    origin: fragment_id,
                });
                *singular_count += 1;
            }
            let entry = entries[entry_slot]
                .as_mut()
                .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;
            entry.stats.record_relations_inserted()?;
            Ok(())
        }
        Err(PlatformError::DuplicateRelation) => {
            let entry = entries[entry_slot]
                .as_mut()
                .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?;

            entry.stats.record_relations_reused()?;

            // A fragment-origin singular decision would already have been
            // found before calling the builder. Reaching DuplicateRelation
            // without such a record therefore means that the relation is
            // owned by the validated base graph.
            //
            // Do not insert a FragmentSingularRecord: fragments may reuse
            // a base decision but never acquire authority over it.
            Ok(())
        }
        Err(PlatformError::MultipleParentsForbidden) => {
            // Conflict with a base singular decision (or uncovered inconsistency).
            // PreferEarlier never suppresses base decisions.
            Err(AdapterError::Model(PlatformError::MultipleParentsForbidden))
        }
        Err(e) => Err(AdapterError::Model(e)),
    }
}

fn find_singular(
    index: &[Option<FragmentSingularRecord>],
    count: usize,
    kind: AdapterRelationKind,
    subject: NodeId,
) -> Option<FragmentSingularRecord> {
    for record in index.iter().take(count).flatten() {
        if record.kind == kind && record.subject == subject {
            return Some(*record);
        }
    }
    None
}

fn revalidate_report_against_entries<const FRAGMENT_NODES: usize, const MAX_FRAGMENTS: usize>(
    report: &CompositionReport,
    entries: &[Option<FragmentCompositionEntry<FRAGMENT_NODES>>; MAX_FRAGMENTS],
    fragment_count: usize,
) -> Result<()> {
    let mut sum = FragmentCompositionStats::default();
    for entry in entries.iter().take(fragment_count) {
        let stats = &entry
            .as_ref()
            .ok_or(AdapterError::Model(PlatformError::InconsistentModel))?
            .stats;
        sum.nodes_inserted = sum
            .nodes_inserted
            .checked_add(stats.nodes_inserted)
            .ok_or(AdapterError::CounterOverflow)?;
        sum.nodes_reused = sum
            .nodes_reused
            .checked_add(stats.nodes_reused)
            .ok_or(AdapterError::CounterOverflow)?;
        sum.nodes_suppressed = sum
            .nodes_suppressed
            .checked_add(stats.nodes_suppressed)
            .ok_or(AdapterError::CounterOverflow)?;
        sum.relations_inserted = sum
            .relations_inserted
            .checked_add(stats.relations_inserted)
            .ok_or(AdapterError::CounterOverflow)?;
        sum.relations_reused = sum
            .relations_reused
            .checked_add(stats.relations_reused)
            .ok_or(AdapterError::CounterOverflow)?;
        sum.relations_suppressed = sum
            .relations_suppressed
            .checked_add(stats.relations_suppressed)
            .ok_or(AdapterError::CounterOverflow)?;
        sum.external_from_base = sum
            .external_from_base
            .checked_add(stats.external_from_base)
            .ok_or(AdapterError::CounterOverflow)?;
        sum.external_from_fragments = sum
            .external_from_fragments
            .checked_add(stats.external_from_fragments)
            .ok_or(AdapterError::CounterOverflow)?;
    }

    if report.fragment_nodes_inserted != sum.nodes_inserted
        || report.fragment_nodes_reused != sum.nodes_reused
        || report.fragment_nodes_suppressed != sum.nodes_suppressed
        || report.fragment_relations_inserted != sum.relations_inserted
        || report.fragment_relations_reused != sum.relations_reused
        || report.fragment_relations_suppressed != sum.relations_suppressed
        || report.external_from_base != sum.external_from_base
        || report.external_from_fragments != sum.external_from_fragments
        || report.fragments_processed as usize != fragment_count
    {
        return Err(AdapterError::Model(PlatformError::InconsistentModel));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Unit tests (inseparable from the engine)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::adapters::fragment::AdapterFragmentBuilder;
    use crate::platform::attributes::{ArchitectureClass, EnabledState};
    use crate::platform::node::CpuNode;
    use crate::platform::{FirmwareSource, PlatformNode, Provenance};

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

    fn empty_fragment<const N: usize, const R: usize>(id: u32) -> AdapterFragment<N, R> {
        AdapterFragmentBuilder::<N, R>::try_new(FragmentId::new(id), FirmwareSource::Synthetic, 0)
            .unwrap()
            .finalize()
            .unwrap()
    }

    #[test]
    fn empty_batch_copies_base_only() {
        let mut b: PlatformGraphBuilder<4, 4> =
            PlatformGraphBuilder::try_new(GraphId::new(1)).unwrap();
        b.add_node(cpu(1, 1)).unwrap();
        let base = b.finalize().unwrap();
        let inputs: [FragmentCompositionInput<'_, 0, 0>; 0] = [];
        let out: FragmentCompositionOutput<4, 4, 0, 0> = compose_fragments(
            &base,
            &inputs,
            GraphId::new(2),
            CompositionConflictPolicy::Reject,
        )
        .unwrap();
        assert_eq!(out.graph().node_count(), 1);
        assert_eq!(out.report().base_nodes_copied, 1);
        assert_eq!(out.report().fragments_processed, 0);
        assert!(out.fragments().is_empty());
        assert_eq!(base.node_count(), 1);
    }

    #[test]
    fn batch_capacity_exceeded_before_scratch() {
        let base = empty_base::<4, 4>(1);
        let f0 = empty_fragment::<0, 0>(10);
        let f1 = empty_fragment::<0, 0>(11);
        let inputs = [
            FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &f0),
            FragmentCompositionInput::new(SourceOrderKey::new(1, 0), &f1),
        ];
        match compose_fragments::<4, 4, 0, 0, 4, 4, 1>(
            &base,
            &inputs,
            GraphId::new(9),
            CompositionConflictPolicy::Reject,
        ) {
            Err(AdapterError::FragmentBatchCapacityExceeded) => {}
            Err(err) => panic!("expected capacity error, got {err:?}"),
            Ok(_) => panic!("expected capacity error, got success"),
        }
    }

    #[test]
    fn duplicate_fragment_id_before_duplicate_order() {
        let base = empty_base::<4, 4>(1);
        let f0 = empty_fragment::<0, 0>(7);
        let f1 = empty_fragment::<0, 0>(7);
        let inputs = [
            FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &f0),
            FragmentCompositionInput::new(SourceOrderKey::new(0, 0), &f1),
        ];
        match compose_fragments::<4, 4, 0, 0, 4, 4, 2>(
            &base,
            &inputs,
            GraphId::new(9),
            CompositionConflictPolicy::Reject,
        ) {
            Err(AdapterError::DuplicateCompositionFragmentId { fragment_id }) => {
                assert_eq!(fragment_id, FragmentId::new(7));
            }
            Err(err) => panic!("expected duplicate fragment id, got {err:?}"),
            Ok(_) => panic!("expected duplicate fragment id, got success"),
        }
    }

    #[test]
    fn order_key_not_slice_order() {
        let base = empty_base::<8, 8>(1);
        let mut fa = AdapterFragmentBuilder::<2, 0>::try_new(
            FragmentId::new(1),
            FirmwareSource::Synthetic,
            0,
        )
        .unwrap();
        fa.add_node(cpu(10, 1)).unwrap();
        let frag_a = fa.finalize().unwrap();
        let mut fb = AdapterFragmentBuilder::<2, 0>::try_new(
            FragmentId::new(2),
            FirmwareSource::Synthetic,
            0,
        )
        .unwrap();
        fb.add_node(cpu(20, 2)).unwrap();
        let frag_b = fb.finalize().unwrap();

        // Slice order B then A, but A has earlier SourceOrderKey.
        let inputs = [
            FragmentCompositionInput::new(SourceOrderKey::new(20, 0), &frag_b),
            FragmentCompositionInput::new(SourceOrderKey::new(10, 0), &frag_a),
        ];
        let out: FragmentCompositionOutput<8, 8, 2, 2> = compose_fragments(
            &base,
            &inputs,
            GraphId::new(50),
            CompositionConflictPolicy::Reject,
        )
        .unwrap();
        let entry_ids: [FragmentId; 2] = {
            let mut it = out.fragments().iter();
            [
                it.next().unwrap().fragment_id(),
                it.next().unwrap().fragment_id(),
            ]
        };
        assert_eq!(entry_ids, [FragmentId::new(1), FragmentId::new(2)]);
        // Storage order: A then B (order key, not slice).
        let mut forms = [None; 2];
        for (i, (_, n)) in out.graph().iter_nodes().enumerate() {
            forms[i] = Some(n.semantic_form());
        }
        assert_eq!(forms[0], Some(cpu(10, 1).semantic_form()));
        assert_eq!(forms[1], Some(cpu(20, 2).semantic_form()));
    }

    #[test]
    fn source_order_key_ord() {
        assert!(SourceOrderKey::new(0, 1) < SourceOrderKey::new(1, 0));
        assert!(SourceOrderKey::new(1, 0) < SourceOrderKey::new(1, 1));
    }
}
