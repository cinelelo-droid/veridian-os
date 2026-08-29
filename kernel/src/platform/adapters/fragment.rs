//! Fixed-capacity adapter fragments and normalized relation intent.
//!
//! A fragment is emitted by a firmware/discovery adapter and holds:
//! - local `PlatformNode` values with matching provenance;
//! - normalized relations using local or external endpoints.
//!
//! P2-R0 ends at an immutable [`AdapterFragment`]. Merge into
//! `PlatformGraphBuilder` is deliberately out of scope (P2-R1).

use crate::platform::adapters::error::{AdapterError, Result};
use core::iter::FusedIterator;
use crate::platform::{
    FirmwareSource, NodeKind, PlatformNode, RelationKind, SemanticKey, validation,
};

/// Maximum number of local fragment node slots representable by [`FragmentNodeId`].
///
/// Indices `0..=u16::MAX` are all potentially valid when emitted by the builder.
pub const MAX_FRAGMENT_NODE_SLOTS: usize = (u16::MAX as usize) + 1;

/// Returns `true` when `capacity` is fully representable by [`FragmentNodeId`].
///
/// Capacity zero is valid. Capacities above [`MAX_FRAGMENT_NODE_SLOTS`] are not.
#[inline]
pub const fn fragment_capacity_is_representable(capacity: usize) -> bool {
    capacity <= MAX_FRAGMENT_NODE_SLOTS
}

/// Central slot conversion for fragment node handles.
///
/// # Precondition
///
/// `index < MAX_NODES <= MAX_FRAGMENT_NODE_SLOTS` (enforced by the builder).
#[inline]
fn representable_fragment_slot(index: usize) -> u16 {
    index as u16
}

/// Opaque owner identity for one adapter fragment instance.
///
/// Distinct fragments never share a valid id. `u32::MAX` is reserved as invalid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FragmentId(u32);

impl FragmentId {
    /// Creates a fragment identity from a raw value.
    ///
    /// Callers should treat `u32::MAX` as invalid via [`FragmentId::invalid`].
    pub const fn new(value: u32) -> Self {
        FragmentId(value)
    }

    /// Reserved invalid fragment identity (`u32::MAX`).
    pub const fn invalid() -> Self {
        FragmentId(u32::MAX)
    }

    /// True when this is the reserved invalid identity.
    pub const fn is_invalid(self) -> bool {
        self.0 == u32::MAX
    }
}

/// Local handle for a node emitted inside one adapter fragment.
///
/// Binds both the owning [`FragmentId`] and the emission slot.
/// Opaque: no public raw constructor and no public slot accessor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FragmentNodeId {
    fragment_id: FragmentId,
    slot: u16,
}

impl FragmentNodeId {
    /// Owning fragment identity of this handle.
    pub const fn fragment_id(self) -> FragmentId {
        self.fragment_id
    }

    #[inline]
    const fn new(fragment_id: FragmentId, slot: u16) -> Self {
        FragmentNodeId { fragment_id, slot }
    }

    #[inline]
    fn slot_usize(self) -> usize {
        self.slot as usize
    }
}

/// Endpoint of a normalized fragment relation.
///
/// `Local` refers to a node emitted by the current fragment.
/// `External` must be resolved later by `SemanticKey` against the destination model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FragmentEndpoint {
    /// Node emitted by the current fragment.
    Local(FragmentNodeId),
    /// Node that must exist in the destination model (resolved at merge).
    External(SemanticKey),
}

/// Normalized adapter relation kinds (intent, not model storage syntax).
///
/// Compatibility is inherited from [`RelationKind::accepts`] via
/// [`AdapterRelationKind::model_relation_kind`].
///
/// Model-only storage syntax (`Contains` and the dual parent forms as raw
/// model names) is intentionally not exposed here as independent fragment kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AdapterRelationKind {
    /// Subject belongs to a NUMA authority.
    NumaParent,
    /// Subject is attached under a bus authority.
    BusParent,
    /// Subject firmware object is under a firmware authority.
    FirmwareParent,
    /// Subject DMA is managed by an IOMMU authority.
    IommuManager,
    /// Subject is served by an interrupt domain.
    ServedByInterruptDomain,
    /// Subject is backed by a memory region.
    BackedByMemory,
    /// Subject was described by a firmware object.
    DescribedByFirmware,
    /// Subject is an alias of another node of the same kind.
    AliasOf,
}

impl AdapterRelationKind {
    /// Maps this normalized intent to the corresponding model relation kind.
    ///
    /// This is the single production authority for fragment→model relation mapping.
    pub const fn model_relation_kind(self) -> RelationKind {
        match self {
            Self::NumaParent => RelationKind::BelongsToNuma,
            Self::BusParent => RelationKind::AttachedToBus,
            Self::FirmwareParent => RelationKind::ChildOf,
            Self::IommuManager => RelationKind::ManagedByIommu,
            Self::ServedByInterruptDomain => RelationKind::ServedByInterruptDomain,
            Self::BackedByMemory => RelationKind::BackedByMemory,
            Self::DescribedByFirmware => RelationKind::DescribedByFirmware,
            Self::AliasOf => RelationKind::AliasOf,
        }
    }

    /// True when both endpoint kinds are compatible under the P1 matrix.
    pub const fn accepts(self, source: NodeKind, target: NodeKind) -> bool {
        self.model_relation_kind().accepts(source, target)
    }

    /// True for singular subject→authority families.
    pub const fn is_singular(self) -> bool {
        matches!(
            self,
            AdapterRelationKind::NumaParent
                | AdapterRelationKind::BusParent
                | AdapterRelationKind::FirmwareParent
                | AdapterRelationKind::IommuManager
        )
    }

    /// True when both endpoints may participate in local cycle detection.
    pub const fn participates_in_local_cycles(self) -> bool {
        matches!(
            self,
            AdapterRelationKind::BusParent | AdapterRelationKind::FirmwareParent
        )
    }
}

/// A directed normalized relation inside a fragment.
///
/// Flags are omitted by design: P1/P2-R0 only allow materialised relations with
/// `flags = 0`, so an invalid flags state is unrepresentable at this layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FragmentRelation {
    /// Normalized relation kind.
    pub kind: AdapterRelationKind,
    /// Source / subject endpoint.
    pub source: FragmentEndpoint,
    /// Target / authority endpoint.
    pub target: FragmentEndpoint,
}

/// Fixed-capacity builder for an adapter fragment.
///
/// No heap. All storage is compile-time sized. Mutations are transactional:
/// any error leaves counts and slots unchanged.
///
/// The builder is mutable until consumed by [`AdapterFragmentBuilder::finalize`].
/// Ownership of the Rust type system prevents mutation after finalize.
pub struct AdapterFragmentBuilder<const MAX_NODES: usize, const MAX_RELATIONS: usize> {
    fragment_id: FragmentId,
    source: FirmwareSource,
    source_instance: u32,
    nodes: [Option<PlatformNode>; MAX_NODES],
    node_count: usize,
    relations: [Option<FragmentRelation>; MAX_RELATIONS],
    relation_count: usize,
}

/// Immutable adapter fragment produced by [`AdapterFragmentBuilder::finalize`].
///
/// Order is emission order of the adapter — not a canonical representation.
/// No merge API is provided in P2-R0.
pub struct AdapterFragment<const MAX_NODES: usize, const MAX_RELATIONS: usize> {
    fragment_id: FragmentId,
    source: FirmwareSource,
    source_instance: u32,
    nodes: [Option<PlatformNode>; MAX_NODES],
    node_count: usize,
    relations: [Option<FragmentRelation>; MAX_RELATIONS],
    relation_count: usize,
}

impl<const MAX_NODES: usize, const MAX_RELATIONS: usize>
    AdapterFragmentBuilder<MAX_NODES, MAX_RELATIONS>
{
    /// Creates an empty fragment builder bound to a fragment and source identity.
    ///
    /// Validation order:
    /// 1. `fragment_id` must not be invalid
    /// 2. `MAX_NODES` must be representable
    pub fn try_new(
        fragment_id: FragmentId,
        source: FirmwareSource,
        source_instance: u32,
    ) -> Result<Self> {
        if fragment_id.is_invalid() {
            return Err(AdapterError::InvalidFragmentId);
        }
        if !fragment_capacity_is_representable(MAX_NODES) {
            return Err(AdapterError::UnsupportedFragmentCapacity);
        }
        Ok(AdapterFragmentBuilder {
            fragment_id,
            source,
            source_instance,
            nodes: [None; MAX_NODES],
            node_count: 0,
            relations: [None; MAX_RELATIONS],
            relation_count: 0,
        })
    }

    /// Owning fragment identity of this builder.
    pub const fn fragment_id(&self) -> FragmentId {
        self.fragment_id
    }

    /// Firmware source this fragment is bound to.
    pub const fn source(&self) -> FirmwareSource {
        self.source
    }

    /// Source instance this fragment is bound to.
    pub const fn source_instance(&self) -> u32 {
        self.source_instance
    }

    /// Number of nodes currently stored.
    pub const fn node_count(&self) -> usize {
        self.node_count
    }

    /// Number of relations currently stored.
    pub const fn relation_count(&self) -> usize {
        self.relation_count
    }

    /// Inserts a node, reusing the local id when the semantic payload matches.
    ///
    /// Validation order:
    /// 1. `validate_local`
    /// 2. provenance source + instance match
    /// 3. same `SemanticKey` reuse / conflict
    /// 4. capacity
    /// 5. transactional insert
    pub fn add_node(&mut self, node: PlatformNode) -> Result<FragmentNodeId> {
        validation::validate_local(&node).map_err(AdapterError::from)?;

        let prov = node.provenance();
        if prov.source != self.source || prov.source_instance != self.source_instance {
            return Err(AdapterError::ProvenanceMismatch);
        }

        let key = node.semantic_key();
        for slot in 0..self.node_count {
            if let Some(existing) = self.nodes[slot]
                && existing.semantic_key() == key
            {
                if node.semantic_eq_ignoring_provenance(&existing) {
                    return Ok(FragmentNodeId::new(
                        self.fragment_id,
                        representable_fragment_slot(slot),
                    ));
                } else {
                    return Err(AdapterError::Model(
                        crate::platform::PlatformError::ConflictingNode,
                    ));
                }
            }
        }

        if self.node_count >= MAX_NODES {
            return Err(AdapterError::FragmentNodeCapacityExceeded);
        }

        let slot = self.node_count;
        let id = FragmentNodeId::new(self.fragment_id, representable_fragment_slot(slot));
        self.nodes[slot] = Some(node);
        self.node_count = slot + 1;
        Ok(id)
    }

    /// Inserts a normalized relation transactionally.
    pub fn add_relation(&mut self, relation: FragmentRelation) -> Result<()> {
        let source_kind = self.resolve_endpoint_kind(relation.source)?;
        let target_kind = self.resolve_endpoint_kind(relation.target)?;

        // Self-edge: identical endpoints, or local/external that name the same local node.
        if relation.source == relation.target {
            return Err(AdapterError::IncompatibleFragmentRelation);
        }
        if self.endpoints_are_semantic_self_edge(relation.source, relation.target)? {
            return Err(AdapterError::IncompatibleFragmentRelation);
        }

        if !relation.kind.accepts(source_kind, target_kind) {
            return Err(AdapterError::IncompatibleFragmentRelation);
        }

        self.validate_relation_cardinality(&relation)?;

        if self.relation_count >= MAX_RELATIONS {
            return Err(AdapterError::FragmentRelationCapacityExceeded);
        }

        let idx = self.relation_count;
        self.relations[idx] = Some(relation);
        self.relation_count = idx + 1;
        Ok(())
    }

    /// Finalizes the fragment after full local revalidation.
    ///
    /// Consumes the builder. Order is emission order. Elements are not sorted.
    pub fn finalize(self) -> Result<AdapterFragment<MAX_NODES, MAX_RELATIONS>> {
        self.revalidate_all()?;
        self.detect_local_cycles()?;

        Ok(AdapterFragment {
            fragment_id: self.fragment_id,
            source: self.source,
            source_instance: self.source_instance,
            nodes: self.nodes,
            node_count: self.node_count,
            relations: self.relations,
            relation_count: self.relation_count,
        })
    }

    fn get_node_internal(&self, id: FragmentNodeId) -> Result<&PlatformNode> {
        // Precedence: InvalidFragmentId → ForeignFragmentNodeId → InvalidFragmentNodeId
        if id.fragment_id().is_invalid() {
            return Err(AdapterError::InvalidFragmentId);
        }
        if id.fragment_id() != self.fragment_id {
            return Err(AdapterError::ForeignFragmentNodeId);
        }
        let slot = id.slot_usize();
        if slot >= self.node_count {
            return Err(AdapterError::InvalidFragmentNodeId);
        }
        self.nodes[slot]
            .as_ref()
            .ok_or(AdapterError::InvalidFragmentNodeId)
    }

    fn find_local_by_key(&self, key: SemanticKey) -> Option<FragmentNodeId> {
        for slot in 0..self.node_count {
            if let Some(node) = self.nodes[slot]
                && node.semantic_key() == key
            {
                return Some(FragmentNodeId::new(
                    self.fragment_id,
                    representable_fragment_slot(slot),
                ));
            }
        }
        None
    }

    fn resolve_endpoint_kind(&self, endpoint: FragmentEndpoint) -> Result<NodeKind> {
        match endpoint {
            FragmentEndpoint::Local(id) => Ok(self.get_node_internal(id)?.kind()),
            FragmentEndpoint::External(key) => {
                if self.find_local_by_key(key).is_some() {
                    return Err(AdapterError::ExternalReferenceShadowsLocalNode);
                }
                Ok(node_kind_from_semantic_key(key))
            }
        }
    }

    fn endpoints_are_semantic_self_edge(
        &self,
        source: FragmentEndpoint,
        target: FragmentEndpoint,
    ) -> Result<bool> {
        match (source, target) {
            (FragmentEndpoint::Local(a), FragmentEndpoint::Local(b)) => Ok(a == b),
            (FragmentEndpoint::Local(id), FragmentEndpoint::External(key))
            | (FragmentEndpoint::External(key), FragmentEndpoint::Local(id)) => {
                let node = self.get_node_internal(id)?;
                Ok(node.semantic_key() == key)
            }
            (FragmentEndpoint::External(a), FragmentEndpoint::External(b)) => Ok(a == b),
        }
    }

    fn validate_relation_cardinality(&self, candidate: &FragmentRelation) -> Result<()> {
        // Exact duplicates first (deterministic precedence over MultipleFragmentParents).
        for i in 0..self.relation_count {
            let Some(existing) = self.relations[i] else {
                continue;
            };
            if existing.kind == candidate.kind
                && existing.source == candidate.source
                && existing.target == candidate.target
            {
                return Err(AdapterError::DuplicateFragmentRelation);
            }
        }

        // Singular families: one authority per subject per family.
        if candidate.kind.is_singular() {
            for i in 0..self.relation_count {
                let Some(existing) = self.relations[i] else {
                    continue;
                };
                if existing.kind == candidate.kind && existing.source == candidate.source {
                    // Same target already handled as exact duplicate above.
                    if existing.target != candidate.target {
                        return Err(AdapterError::MultipleFragmentParents);
                    }
                }
            }
        }
        Ok(())
    }

    /// Full structural revalidation with deterministic pass order.
    ///
    /// 1. node validity (local + provenance)
    /// 2. node duplicates
    /// 3. node conflicts
    /// 4. relation endpoints and compatibility
    /// 5. exact relation duplicates
    /// 6. multiple singular parents
    ///
    /// Cycles are detected separately in [`Self::detect_local_cycles`].
    fn revalidate_all(&self) -> Result<()> {
        if self.node_count > MAX_NODES || self.relation_count > MAX_RELATIONS {
            return Err(AdapterError::Model(
                crate::platform::PlatformError::InconsistentModel,
            ));
        }

        // 1. Node validity
        for slot in 0..self.node_count {
            let node = self.nodes[slot]
                .as_ref()
                .ok_or(AdapterError::InvalidFragmentNodeId)?;
            validation::validate_local(node).map_err(AdapterError::from)?;
            let prov = node.provenance();
            if prov.source != self.source || prov.source_instance != self.source_instance {
                return Err(AdapterError::ProvenanceMismatch);
            }
        }

        // 2. Node duplicates (same key + semantic equality)
        for i in 0..self.node_count {
            let a = self.nodes[i]
                .as_ref()
                .ok_or(AdapterError::InvalidFragmentNodeId)?;
            for j in (i + 1)..self.node_count {
                let b = self.nodes[j]
                    .as_ref()
                    .ok_or(AdapterError::InvalidFragmentNodeId)?;
                if a.semantic_key() == b.semantic_key() && a.semantic_eq_ignoring_provenance(b) {
                    return Err(AdapterError::Model(
                        crate::platform::PlatformError::DuplicateNode,
                    ));
                }
            }
        }

        // 3. Node conflicts (same key + different payload)
        for i in 0..self.node_count {
            let a = self.nodes[i]
                .as_ref()
                .ok_or(AdapterError::InvalidFragmentNodeId)?;
            for j in (i + 1)..self.node_count {
                let b = self.nodes[j]
                    .as_ref()
                    .ok_or(AdapterError::InvalidFragmentNodeId)?;
                if a.semantic_key() == b.semantic_key() && !a.semantic_eq_ignoring_provenance(b) {
                    return Err(AdapterError::Model(
                        crate::platform::PlatformError::ConflictingNode,
                    ));
                }
            }
        }

        // 4. Relation endpoints and compatibility
        for i in 0..self.relation_count {
            let rel = self.relations[i].ok_or(AdapterError::Model(
                crate::platform::PlatformError::InconsistentModel,
            ))?;
            let source_kind = self.resolve_endpoint_kind(rel.source)?;
            let target_kind = self.resolve_endpoint_kind(rel.target)?;
            if rel.source == rel.target
                || self.endpoints_are_semantic_self_edge(rel.source, rel.target)?
            {
                return Err(AdapterError::IncompatibleFragmentRelation);
            }
            if !rel.kind.accepts(source_kind, target_kind) {
                return Err(AdapterError::IncompatibleFragmentRelation);
            }
        }

        // 5. Exact relation duplicates (before MultipleFragmentParents)
        for i in 0..self.relation_count {
            let a = self.relations[i].ok_or(AdapterError::Model(
                crate::platform::PlatformError::InconsistentModel,
            ))?;
            for j in (i + 1)..self.relation_count {
                let b = self.relations[j].ok_or(AdapterError::Model(
                    crate::platform::PlatformError::InconsistentModel,
                ))?;
                if a.kind == b.kind && a.source == b.source && a.target == b.target {
                    return Err(AdapterError::DuplicateFragmentRelation);
                }
            }
        }

        // 6. Multiple singular parents
        for i in 0..self.relation_count {
            let a = self.relations[i].ok_or(AdapterError::Model(
                crate::platform::PlatformError::InconsistentModel,
            ))?;
            if !a.kind.is_singular() {
                continue;
            }
            for j in (i + 1)..self.relation_count {
                let b = self.relations[j].ok_or(AdapterError::Model(
                    crate::platform::PlatformError::InconsistentModel,
                ))?;
                if a.kind == b.kind && a.source == b.source && a.target != b.target {
                    return Err(AdapterError::MultipleFragmentParents);
                }
            }
        }

        Ok(())
    }

    /// Detect cycles that can be proven using only local Bus/Firmware hierarchy edges.
    ///
    /// Orientation: authority → subject.
    /// Full-capacity Kahn (no heap, no recursion, no hidden limits).
    fn detect_local_cycles(&self) -> Result<()> {
        if MAX_NODES == 0 || self.node_count == 0 {
            return Ok(());
        }

        let mut indeg: [u16; MAX_NODES] = [0; MAX_NODES];
        let mut participant: [bool; MAX_NODES] = [false; MAX_NODES];
        let mut has_hier = false;

        for i in 0..self.relation_count {
            let Some(rel) = self.relations[i] else {
                continue;
            };
            if let Some((authority, subject)) = local_hierarchy_edge(rel, self)? {
                has_hier = true;
                let a = authority.slot_usize();
                let s = subject.slot_usize();
                if s < MAX_NODES {
                    indeg[s] = indeg[s].saturating_add(1);
                    participant[s] = true;
                }
                if a < MAX_NODES {
                    participant[a] = true;
                }
            }
        }

        if !has_hier {
            return Ok(());
        }

        let mut queue: [usize; MAX_NODES] = [0; MAX_NODES];
        let mut q_head: usize = 0;
        let mut q_tail: usize = 0;
        let mut processed: usize = 0;

        for s in 0..MAX_NODES {
            if participant[s] && indeg[s] == 0 {
                queue[q_tail] = s;
                q_tail += 1;
            }
        }

        while q_head < q_tail {
            let u = queue[q_head];
            q_head += 1;
            processed += 1;

            for i in 0..self.relation_count {
                let Some(rel) = self.relations[i] else {
                    continue;
                };
                if let Some((authority, subject)) = local_hierarchy_edge(rel, self)?
                    && authority.slot_usize() == u
                {
                    let s = subject.slot_usize();
                    if s < MAX_NODES {
                        indeg[s] = indeg[s].saturating_sub(1);
                        if indeg[s] == 0 {
                            queue[q_tail] = s;
                            q_tail += 1;
                        }
                    }
                }
            }
        }

        let expected = participant.iter().filter(|&&p| p).count();
        if processed < expected {
            return Err(AdapterError::FragmentHierarchyCycle);
        }
        Ok(())
    }
}

/// Local hierarchy edge as (authority, subject) for cycle detection.
///
/// Only BusParent (both Bus local) and FirmwareParent (both Firmware local).
fn local_hierarchy_edge<const N: usize, const R: usize>(
    rel: FragmentRelation,
    builder: &AdapterFragmentBuilder<N, R>,
) -> Result<Option<(FragmentNodeId, FragmentNodeId)>> {
    if !rel.kind.participates_in_local_cycles() {
        return Ok(None);
    }

    let (FragmentEndpoint::Local(subject), FragmentEndpoint::Local(authority)) =
        (rel.source, rel.target)
    else {
        // External endpoints cannot prove a local cycle.
        return Ok(None);
    };

    let subject_kind = builder.get_node_internal(subject)?.kind();
    let authority_kind = builder.get_node_internal(authority)?.kind();

    match rel.kind {
        AdapterRelationKind::BusParent => {
            if subject_kind == NodeKind::Bus && authority_kind == NodeKind::Bus {
                Ok(Some((authority, subject)))
            } else {
                Ok(None)
            }
        }
        AdapterRelationKind::FirmwareParent => {
            if subject_kind == NodeKind::Firmware && authority_kind == NodeKind::Firmware {
                Ok(Some((authority, subject)))
            } else {
                Ok(None)
            }
        }
        _ => Ok(None),
    }
}

/// Derives `NodeKind` from a `SemanticKey` by exhaustive match.
///
/// Deliberately kept inside the adapter crate so the platform model does not
/// gain a new public helper solely for this block.
pub(crate) fn node_kind_from_semantic_key(key: SemanticKey) -> NodeKind {
    match key {
        SemanticKey::Cpu { .. } => NodeKind::Cpu,
        SemanticKey::MemoryRegion { .. } => NodeKind::MemoryRegion,
        SemanticKey::Numa { .. } => NodeKind::Numa,
        SemanticKey::InterruptDomain { .. } => NodeKind::InterruptDomain,
        SemanticKey::Timer { .. } => NodeKind::Timer,
        SemanticKey::Bus { .. } => NodeKind::Bus,
        SemanticKey::Device { .. } => NodeKind::Device,
        SemanticKey::Iommu { .. } => NodeKind::Iommu,
        SemanticKey::Firmware { .. } => NodeKind::Firmware,
    }
}

impl<const MAX_NODES: usize, const MAX_RELATIONS: usize> AdapterFragment<MAX_NODES, MAX_RELATIONS> {
    /// Owning fragment identity of this fragment.
    pub const fn fragment_id(&self) -> FragmentId {
        self.fragment_id
    }

    /// Firmware source this fragment was bound to.
    pub const fn source(&self) -> FirmwareSource {
        self.source
    }

    /// Source instance this fragment was bound to.
    pub const fn source_instance(&self) -> u32 {
        self.source_instance
    }

    /// Number of nodes in emission order.
    pub const fn node_count(&self) -> usize {
        self.node_count
    }

    /// Number of relations in emission order.
    pub const fn relation_count(&self) -> usize {
        self.relation_count
    }

    /// Looks up a local node by fragment id.
    ///
    /// Precedence: `InvalidFragmentId` → `ForeignFragmentNodeId` → `InvalidFragmentNodeId`.
    pub fn get_node(&self, id: FragmentNodeId) -> Result<&PlatformNode> {
        if id.fragment_id().is_invalid() {
            return Err(AdapterError::InvalidFragmentId);
        }
        if id.fragment_id() != self.fragment_id {
            return Err(AdapterError::ForeignFragmentNodeId);
        }
        let slot = id.slot_usize();
        if slot >= self.node_count {
            return Err(AdapterError::InvalidFragmentNodeId);
        }
        self.nodes[slot]
            .as_ref()
            .ok_or(AdapterError::InvalidFragmentNodeId)
    }

    /// Iterates local nodes in emission order.
    pub fn iter_nodes(&self) -> impl Clone + FusedIterator<Item = (FragmentNodeId, &PlatformNode)> {
        FragmentNodeIter {
            fragment_id: self.fragment_id,
            nodes: &self.nodes,
            node_count: self.node_count,
            index: 0,
        }
    }

    /// Iterates relations in emission order.
    pub fn iter_relations(&self) -> impl Clone + FusedIterator<Item = &FragmentRelation> {
        FragmentRelationIter {
            relations: &self.relations,
            relation_count: self.relation_count,
            index: 0,
        }
    }
}

#[derive(Clone)]
struct FragmentNodeIter<'a, const MAX_NODES: usize> {
    fragment_id: FragmentId,
    nodes: &'a [Option<PlatformNode>; MAX_NODES],
    node_count: usize,
    index: usize,
}

impl<'a, const MAX_NODES: usize> Iterator for FragmentNodeIter<'a, MAX_NODES> {
    type Item = (FragmentNodeId, &'a PlatformNode);

    fn next(&mut self) -> Option<Self::Item> {
        while self.index < self.node_count {
            let slot = self.index;
            self.index += 1;
            if let Some(ref node) = self.nodes[slot] {
                return Some((
                    FragmentNodeId::new(self.fragment_id, representable_fragment_slot(slot)),
                    node,
                ));
            }
        }
        None
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.node_count.saturating_sub(self.index);
        (remaining, Some(remaining))
    }
}

impl<const MAX_NODES: usize> FusedIterator for FragmentNodeIter<'_, MAX_NODES> {}

#[derive(Clone)]
struct FragmentRelationIter<'a, const MAX_RELATIONS: usize> {
    relations: &'a [Option<FragmentRelation>; MAX_RELATIONS],
    relation_count: usize,
    index: usize,
}

impl<'a, const MAX_RELATIONS: usize> Iterator for FragmentRelationIter<'a, MAX_RELATIONS> {
    type Item = &'a FragmentRelation;

    fn next(&mut self) -> Option<Self::Item> {
        while self.index < self.relation_count {
            let i = self.index;
            self.index += 1;
            if let Some(ref rel) = self.relations[i] {
                return Some(rel);
            }
        }
        None
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.relation_count.saturating_sub(self.index);
        (remaining, Some(remaining))
    }
}

impl<const MAX_RELATIONS: usize> FusedIterator for FragmentRelationIter<'_, MAX_RELATIONS> {}
