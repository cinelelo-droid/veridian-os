//! Validation at three levels: local, structural, final.

#![allow(
    clippy::unnecessary_cast,
    clippy::collapsible_if,
    clippy::needless_return
)]

use crate::platform::error::{PlatformError, Result};
use crate::platform::graph::PlatformGraph;
use crate::platform::node::{NodeKind, PlatformNode};
use crate::platform::relation::{Relation, hierarchical_edge};

/// Validate a single node in isolation.
/// This is the single authority for per-node local property rules that do not
/// depend on other nodes in the graph.
pub fn validate_local(node: &PlatformNode) -> Result<()> {
    match node {
        PlatformNode::MemoryRegion(m) => validate_memory_region(m),
        PlatformNode::Device(d) => validate_device(d),
        PlatformNode::Timer(t) => validate_timer(t),
        PlatformNode::Iommu(i) => validate_iommu(i),
        _ => Ok(()),
    }
}

/// Internal authority for DeviceLocator properties (MMIO interval, PCI BDF).
fn validate_device_locator(locator: crate::platform::attributes::DeviceLocator) -> Result<()> {
    match locator {
        crate::platform::attributes::DeviceLocator::Pci {
            segment,
            bus,
            device,
            function,
        } => {
            if !crate::platform::attributes::DeviceLocator::validate_pci(
                segment, bus, device, function,
            ) {
                return Err(PlatformError::InvalidPciBdf);
            }
        }
        crate::platform::attributes::DeviceLocator::Mmio { base, length } => {
            // Use the canonical physical interval authority (covers length==0 and overflow).
            let _ = crate::platform::memory::PhysicalInterval::try_new(base, length)?;
        }
        crate::platform::attributes::DeviceLocator::Platform { .. }
        | crate::platform::attributes::DeviceLocator::Virtual { .. }
        | crate::platform::attributes::DeviceLocator::Unknown => {
            // No additional restrictions in P1.
        }
    }
    Ok(())
}

fn validate_memory_region(m: &crate::platform::node::MemoryRegionNode) -> Result<()> {
    let _ = crate::platform::memory::PhysicalInterval::try_new(m.base, m.length)?;
    Ok(())
}

fn validate_device(d: &crate::platform::node::DeviceNode) -> Result<()> {
    validate_device_locator(d.locator)
}

fn validate_timer(timer: &crate::platform::node::TimerSourceNode) -> Result<()> {
    if let Some(0) = timer.frequency_hz {
        return Err(PlatformError::InvalidProperty);
    }
    // None or >0 are valid. No min>1, no max, no cross-flag rules in P1.
    Ok(())
}

fn validate_iommu(iommu: &crate::platform::node::IommuUnitNode) -> Result<()> {
    // Order matters for precedence in mixed-invalid cases: widths before mask.
    if !(1..=64).contains(&iommu.input_address_width) {
        return Err(PlatformError::InvalidProperty);
    }
    if !(1..=64).contains(&iommu.output_address_width) {
        return Err(PlatformError::InvalidProperty);
    }
    if iommu.page_size_mask == 0 {
        return Err(PlatformError::InvalidBitmask);
    }
    Ok(())
}

/// Single authority for local (per-relation) validation of Relation fields.
/// Used by builder::add_relation and by validate_structural (for autonomy).
pub(crate) fn validate_relation_local(relation: &Relation) -> Result<()> {
    if relation.flags != 0 {
        return Err(PlatformError::InvalidBitmask);
    }
    Ok(())
}

/// Structural validation of the whole graph (IDs exist, relations compatible, no pending).
///
/// This function must be autonomous: it cannot assume that every relation
/// arrived via the builder. It must independently detect:
/// - bad endpoints (with original error kinds preserved, not collapsed to PendingRelation)
/// - self-edges
/// - matrix incompatibilities
/// - exact duplicate relations
/// - semantic duplicates across equivalent RelationKinds for singular families
/// - multiple parents (same singular family + subject + different authority)
/// - hierarchical cycles
/// - memory interval validity, duplicates, conflicts and overlap policy
pub fn validate_structural<const N: usize, const R: usize>(
    graph: &PlatformGraph<N, R>,
) -> Result<()> {
    // Phase order per P1-R2C:
    // 1. Re-validate every node locally (catches EmptyInterval, AddressOverflow, etc. even on direct injection)
    validate_all_nodes_locally(graph)?;

    // 2. Memory region identity (dups/conflicts) + overlap policy
    crate::platform::memory::validate_all_memory_regions(graph)?;

    // All relations must point at live nodes. Propagate the original error
    // (ForeignNodeId, StaleNodeHandle, InvalidNodeId, NodeNotFound) instead of
    // mapping everything to PendingRelation. PendingRelation is reserved for
    // cases where the relation itself is conceptually pending, not for handle errors.
    //
    // Validation order for relations (P1-R2D):
    // 1. endpoints (via get_node)
    // 2. self-edge
    // 3. matrix compatibility
    // 4. local flags (validate_relation_local)
    // 5. exact duplicates (later pass)
    // 6. cardinalities (later pass)
    // 7. cycles (later pass)
    for rel in graph.iter_relations() {
        let src_node = graph.get_node(rel.source)?;
        let tgt_node = graph.get_node(rel.target)?;

        // Self-relation forbidden (after endpoints/ownership, before matrix).
        if rel.source == rel.target {
            return Err(PlatformError::SelfRelationForbidden);
        }

        // Re-validate compatibility using the central typed matrix.
        if !crate::platform::relation::is_relation_compatible(
            rel.kind,
            src_node.kind(),
            tgt_node.kind(),
        ) {
            return Err(PlatformError::IncompatibleRelation);
        }

        // Local relation property validation (flags). Must come after endpoint + matrix
        // so that Foreign/Self/Incompatible take precedence over InvalidBitmask.
        validate_relation_local(rel)?;
    }

    // Exact duplicate relations (catches direct injection of duplicates that
    // bypass insert_relation's check). Applies to all relations.
    check_exact_duplicates(graph)?;

    // Cardinality / singular parent rules + semantic duplicates for singular families.
    // This is the authority for MultipleParentsForbidden and DuplicateRelation
    // on equivalent syntaxes.
    validate_all_relation_cardinalities(graph)?;

    // Check for cycles in hierarchical relations.
    check_hierarchical_cycles(graph)?;

    Ok(())
}

/// Detects storage of the exact same (kind, source, target) relation more than once.
/// Used for autonomy when relations are injected via low-level APIs in tests or corrupted state.
fn check_exact_duplicates<const N: usize, const R: usize>(
    graph: &PlatformGraph<N, R>,
) -> Result<()> {
    for ra in graph.iter_relations() {
        let mut matches = 0usize;
        for rb in graph.iter_relations() {
            if ra.kind == rb.kind && ra.source == rb.source && ra.target == rb.target {
                matches += 1;
                if matches > 1 {
                    return Err(PlatformError::DuplicateRelation);
                }
            }
        }
    }
    Ok(())
}

/// Check that hierarchical relations do not contain cycles.
/// Full coverage using Kahn's algorithm (topological sort) with arrays
/// dimensioned by N. Detects cycles of any depth/width. No heap, no recursion.
fn check_hierarchical_cycles<const N: usize, const R: usize>(
    graph: &PlatformGraph<N, R>,
) -> Result<()> {
    if N == 0 {
        // No nodes possible; trivially acyclic.
        return Ok(());
    }

    // indegree for nodes participating in hierarchical relations (by slot)
    let mut indeg: [u16; N] = [0; N];
    // Track which slots participate in any hierarchical relation
    let mut hier_participant: [bool; N] = [false; N];
    let mut has_hier = false;

    for rel in graph.iter_relations() {
        if let Some((parent, child)) = hierarchical_edge(rel) {
            has_hier = true;
            let ps = parent.slot() as usize;
            let cs = child.slot() as usize;
            if cs < N {
                indeg[cs] = indeg[cs].saturating_add(1);
                hier_participant[cs] = true;
            }
            if ps < N {
                hier_participant[ps] = true;
            }
        }
    }

    if !has_hier {
        return Ok(());
    }

    // Kahn queue (slots)
    let mut queue: [usize; N] = [0; N];
    let mut q_head: usize = 0;
    let mut q_tail: usize = 0;

    let mut processed: usize = 0;

    // Seed with hier nodes of indegree 0
    for s in 0..N {
        if hier_participant[s] && indeg[s] == 0 {
            queue[q_tail] = s;
            q_tail += 1;
        }
    }

    while q_head < q_tail {
        let u = queue[q_head];
        q_head += 1;
        processed += 1;

        // Find direct children by scanning relations (full, no truncation)
        for rel in graph.iter_relations() {
            if let Some((p, c)) = hierarchical_edge(rel) {
                if p.slot() as usize == u {
                    let cs = c.slot() as usize;
                    if cs < N {
                        indeg[cs] = indeg[cs].saturating_sub(1);
                        if indeg[cs] == 0 {
                            queue[q_tail] = cs;
                            q_tail += 1;
                        }
                    }
                }
            }
        }
    }

    // Count expected participants
    let expected = hier_participant.iter().filter(|&&p| p).count();

    if processed < expected {
        return Err(PlatformError::HierarchicalCycle);
    }

    Ok(())
}

/// Re-validate every node using the existing local rules.
/// This gives `validate_structural` full autonomy for injected (bypass-builder) state.
pub(crate) fn validate_all_nodes_locally<const N: usize, const R: usize>(
    graph: &PlatformGraph<N, R>,
) -> Result<()> {
    for (_, node) in graph.iter_nodes() {
        validate_local(node)?;
    }
    Ok(())
}

// -----------------------------------------------------------------------------
// Cardinality validation for singular families (P1-R2B)
// -----------------------------------------------------------------------------

/// Validates that adding `candidate` would not violate singular cardinality or
/// introduce a semantic duplicate within a singular family.
///
/// Must be called after matrix compatibility has been confirmed.
/// Reused by builder (before transactional insert) and can be used in tests.
pub(crate) fn validate_candidate_cardinality<const N: usize, const R: usize>(
    graph: &PlatformGraph<N, R>,
    candidate: &Relation,
    source_kind: NodeKind,
    target_kind: NodeKind,
) -> Result<()> {
    if let Some(bind) =
        crate::platform::relation::singular_binding(candidate, source_kind, target_kind)
    {
        for ex in graph.iter_relations() {
            let es = graph.get_node(ex.source)?;
            let et = graph.get_node(ex.target)?;
            if let Some(eb) = crate::platform::relation::singular_binding(ex, es.kind(), et.kind())
            {
                if eb.family == bind.family && eb.subject == bind.subject {
                    if eb.authority == bind.authority {
                        return Err(PlatformError::DuplicateRelation);
                    } else {
                        return Err(PlatformError::MultipleParentsForbidden);
                    }
                }
            }
        }
    }
    Ok(())
}

/// Validates cardinality and singular-family semantics across the entire graph.
///
/// Uses deterministic pairwise comparison (O(R²) acceptable: R bounded,
/// validation only at construction/finalize, no heap, favors clarity over
/// premature index structures).
///
/// Precedence (deterministic, independent of relation slot order):
/// 1. DuplicateRelation (exact or semantic cross-syntax for same binding)
/// 2. MultipleParentsForbidden
///
/// Two explicit passes:
/// - Pass 1: any two distinct relations that normalize to same (family + subject + authority)
/// - Pass 2 (only if no semantic dups found): same (family + subject) with different authorities
pub(crate) fn validate_all_relation_cardinalities<const N: usize, const R: usize>(
    graph: &PlatformGraph<N, R>,
) -> Result<()> {
    // Pass 1: semantic duplicates (same family+subject+authority via different syntax or duplicate storage)
    for ra in graph.iter_relations() {
        let sa = graph.get_node(ra.source)?;
        let ta = graph.get_node(ra.target)?;
        if let Some(ba) = crate::platform::relation::singular_binding(ra, sa.kind(), ta.kind()) {
            for rb in graph.iter_relations() {
                let sb = graph.get_node(rb.source)?;
                let tb = graph.get_node(rb.target)?;
                if let Some(bb) =
                    crate::platform::relation::singular_binding(rb, sb.kind(), tb.kind())
                {
                    if ba.family == bb.family
                        && ba.subject == bb.subject
                        && ba.authority == bb.authority
                    {
                        let identical =
                            ra.kind == rb.kind && ra.source == rb.source && ra.target == rb.target;
                        if !identical {
                            return Err(PlatformError::DuplicateRelation);
                        }
                    }
                }
            }
        }
    }

    // Pass 2: multiple parents (only reached if no semantic dups)
    for ra in graph.iter_relations() {
        let sa = graph.get_node(ra.source)?;
        let ta = graph.get_node(ra.target)?;
        if let Some(ba) = crate::platform::relation::singular_binding(ra, sa.kind(), ta.kind()) {
            for rb in graph.iter_relations() {
                let sb = graph.get_node(rb.source)?;
                let tb = graph.get_node(rb.target)?;
                if let Some(bb) =
                    crate::platform::relation::singular_binding(rb, sb.kind(), tb.kind())
                {
                    if ba.family == bb.family
                        && ba.subject == bb.subject
                        && ba.authority != bb.authority
                    {
                        return Err(PlatformError::MultipleParentsForbidden);
                    }
                }
            }
        }
    }

    Ok(())
}

/// Final validation before publishing the graph.
///
/// Does not mutate or reorder the graph. Canonical order is derived later
/// via `CanonicalSnapshot::from_graph` and never rewrites storage.
pub fn validate_final<const N: usize, const R: usize>(graph: &PlatformGraph<N, R>) -> Result<()> {
    if graph.is_finalized() {
        return Err(PlatformError::InvalidOperation);
    }

    validate_structural(graph)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::attributes::{ArchitectureClass, EnabledState};
    use crate::platform::builder::PlatformGraphBuilder;
    use crate::platform::node::CpuNode;
    use crate::platform::provenance::Provenance;
    use crate::platform::relation::Relation;

    #[test]
    fn local_validation_catches_empty_memory() {
        let p = Provenance::synthetic(0, 0);
        let bad = PlatformNode::MemoryRegion(crate::platform::node::MemoryRegionNode::new(
            0x1000,
            0,
            crate::platform::attributes::MemoryKind::Usable,
            crate::platform::attributes::MemoryAttributes::empty(),
            p,
        ));
        assert_eq!(validate_local(&bad), Err(PlatformError::EmptyInterval));
    }

    #[test]
    fn structural_detects_incompatible_relation() {
        let mut b: PlatformGraphBuilder<16, 32> =
            PlatformGraphBuilder::try_new(crate::platform::GraphId::new(42)).unwrap();
        let p = Provenance::synthetic(0, 0);
        let cpu = b
            .add_node(PlatformNode::Cpu(CpuNode::new(
                0,
                1,
                EnabledState::Enabled,
                true,
                ArchitectureClass::Synthetic,
                p,
            )))
            .unwrap();
        let mem = b
            .add_node(PlatformNode::MemoryRegion(
                crate::platform::node::MemoryRegionNode::new(
                    0,
                    0x1000,
                    crate::platform::attributes::MemoryKind::Usable,
                    crate::platform::attributes::MemoryAttributes::empty(),
                    p,
                ),
            ))
            .unwrap();

        // Invalid: Memory attached to CPU or wrong way
        let bad = Relation::new(
            crate::platform::relation::RelationKind::AttachedToBus,
            mem,
            cpu,
        );
        // We add via builder so it also checks
        assert!(b.add_relation(bad).is_err());
    }

    /// Internal unit test: deliberately bypass the builder using pub(crate) APIs
    /// to inject a self-relation that is *compatible by kind matrix* (AliasOf Cpu->Cpu).
    /// Prove that validate_structural independently enforces SelfRelationForbidden.
    #[test]
    fn structural_validation_rejects_self_relation_independently() {
        let mut g: crate::platform::graph::PlatformGraph<4, 4> =
            crate::platform::graph::PlatformGraph::try_new(crate::platform::GraphId::new(777))
                .unwrap();
        let p = Provenance::synthetic(0, 0);

        // One CPU node (AliasOf is allowed by matrix for Cpu -> Cpu)
        let cpu = PlatformNode::Cpu(CpuNode::new(
            0,
            0xBEEF,
            EnabledState::Enabled,
            false,
            ArchitectureClass::Synthetic,
            p,
        ));
        let id = g.insert_node(cpu).expect("insert node via pub(crate)");

        // Inject self-edge directly (bypasses builder's early self check and insert checks).
        // This relation is kind-compatible per matrix, so only the structural self check should catch it.
        let self_rel = Relation::new(crate::platform::relation::RelationKind::AliasOf, id, id);
        // Low-level insert must succeed (no self check inside insert_relation).
        g.insert_relation(self_rel)
            .expect("low-level self insert must succeed");

        // Structural validator must reject it autonomously.
        assert_eq!(
            validate_structural(&g),
            Err(PlatformError::SelfRelationForbidden)
        );
    }

    // -------------------------------------------------------------------------
    // Section 13 internal (pub(crate)) cardinality / duplicate injection tests
    // -------------------------------------------------------------------------

    use crate::platform::graph::PlatformGraph;
    use crate::platform::node::NumaNode;
    use crate::platform::relation::RelationKind;

    fn make_test_cpu(id: u64) -> PlatformNode {
        let p = Provenance::synthetic(0, 0);
        PlatformNode::Cpu(CpuNode::new(
            0,
            id,
            EnabledState::Enabled,
            false,
            ArchitectureClass::Synthetic,
            p,
        ))
    }

    fn make_test_numa(domain: u32) -> PlatformNode {
        let p = Provenance::synthetic(0, 0);
        PlatformNode::Numa(NumaNode {
            domain_id: domain,
            enabled: EnabledState::Enabled,
            provenance: p,
        })
    }

    #[test]
    fn injected_multiple_parents_detected_by_structural() {
        let mut g: PlatformGraph<4, 8> =
            PlatformGraph::try_new(crate::platform::GraphId::new(9001)).unwrap();
        let cpu = make_test_cpu(1);
        let numa1 = make_test_numa(1);
        let numa2 = make_test_numa(2);

        let cpu_id = g.insert_node(cpu).unwrap();
        let n1 = g.insert_node(numa1).unwrap();
        let n2 = g.insert_node(numa2).unwrap();

        // Two relations that are individually valid (matrix ok) but violate singular
        let r1 = Relation::new(RelationKind::BelongsToNuma, cpu_id, n1);
        let r2 = Relation::new(RelationKind::Contains, n2, cpu_id);

        g.insert_relation(r1).expect("first singular ok");
        g.insert_relation(r2)
            .expect("second singular ok via different syntax");

        // validate must detect same family+subject different authority
        assert_eq!(
            validate_structural(&g),
            Err(PlatformError::MultipleParentsForbidden)
        );
    }

    #[test]
    fn injected_semantic_duplicate_detected_by_structural() {
        let mut g: PlatformGraph<4, 8> =
            PlatformGraph::try_new(crate::platform::GraphId::new(9002)).unwrap();
        let cpu = make_test_cpu(2);
        let numa = make_test_numa(3);

        let c = g.insert_node(cpu).unwrap();
        let n = g.insert_node(numa).unwrap();

        // Two different syntaxes for the *same* binding
        let r1 = Relation::new(RelationKind::Contains, n, c);
        let r2 = Relation::new(RelationKind::BelongsToNuma, c, n);

        g.insert_relation(r1).unwrap();
        g.insert_relation(r2).unwrap();

        assert_eq!(
            validate_structural(&g),
            Err(PlatformError::DuplicateRelation)
        );
    }

    #[test]
    fn injected_exact_duplicate_non_singular_detected() {
        let mut g: PlatformGraph<4, 8> =
            PlatformGraph::try_new(crate::platform::GraphId::new(9003)).unwrap();
        let _dev1 = make_test_cpu(10); // unused; kept for documentation of intent in comment
        // For non-sing use two devices for AliasOf
        // Simpler: use ServedBy but needs InterruptDomain. Use AliasOf on two distinct Cpu? Alias is allowed multi? No wait, Alias is between two.
        // For exact dupe test use two same AliasOf between same pair.
        let c1 = g.insert_node(make_test_cpu(100)).unwrap();
        let c2 = g.insert_node(make_test_cpu(101)).unwrap();

        let r = Relation::new(RelationKind::AliasOf, c1, c2);

        // First via normal
        g.insert_relation(r).unwrap();

        // Inject exact duplicate by overwriting a slot directly (bypassing insert check)
        // Find an empty slot and place duplicate.
        {
            let slots = g.raw_relations_mut();
            for slot in slots.iter_mut() {
                if slot.is_none() {
                    *slot = Some(r);
                    break;
                }
            }
        }

        assert_eq!(
            validate_structural(&g),
            Err(PlatformError::DuplicateRelation)
        );
    }

    #[test]
    fn semantic_duplicate_precedes_multiple_parent_independent_of_slot_order() {
        // Create state with both semantic dupe and a second parent.
        // validate_structural must always prefer DuplicateRelation (precedence).
        // Test by inserting in different sequences (storage order varies).
        // Direct explicit construction for two orders:

        // Order 1: orig, dupe, second-parent
        let mut g1: PlatformGraph<4, 8> =
            PlatformGraph::try_new(crate::platform::GraphId::new(9110)).unwrap();
        let cpu1 = g1.insert_node(make_test_cpu(11)).unwrap();
        let n11 = g1.insert_node(make_test_numa(11)).unwrap();
        let n12 = g1.insert_node(make_test_numa(12)).unwrap();
        g1.insert_relation(Relation::new(RelationKind::BelongsToNuma, cpu1, n11))
            .unwrap();
        g1.insert_relation(Relation::new(RelationKind::Contains, n11, cpu1))
            .unwrap();
        g1.insert_relation(Relation::new(RelationKind::BelongsToNuma, cpu1, n12))
            .unwrap();
        assert_eq!(
            validate_structural(&g1),
            Err(PlatformError::DuplicateRelation)
        );

        // Order 2: orig, second-parent, dupe
        let mut g2: PlatformGraph<4, 8> =
            PlatformGraph::try_new(crate::platform::GraphId::new(9111)).unwrap();
        let cpu2 = g2.insert_node(make_test_cpu(21)).unwrap();
        let n21 = g2.insert_node(make_test_numa(21)).unwrap();
        let n22 = g2.insert_node(make_test_numa(22)).unwrap();
        g2.insert_relation(Relation::new(RelationKind::BelongsToNuma, cpu2, n21))
            .unwrap();
        g2.insert_relation(Relation::new(RelationKind::BelongsToNuma, cpu2, n22))
            .unwrap();
        g2.insert_relation(Relation::new(RelationKind::Contains, n21, cpu2))
            .unwrap();
        assert_eq!(
            validate_structural(&g2),
            Err(PlatformError::DuplicateRelation)
        );

        // Pure multi-parent (no dupe) still gives Multiple
        let mut g3: PlatformGraph<4, 8> =
            PlatformGraph::try_new(crate::platform::GraphId::new(9112)).unwrap();
        let cpu3 = g3.insert_node(make_test_cpu(31)).unwrap();
        let n31 = g3.insert_node(make_test_numa(31)).unwrap();
        let n32 = g3.insert_node(make_test_numa(32)).unwrap();
        g3.insert_relation(Relation::new(RelationKind::BelongsToNuma, cpu3, n31))
            .unwrap();
        g3.insert_relation(Relation::new(RelationKind::Contains, n32, cpu3))
            .unwrap();
        assert_eq!(
            validate_structural(&g3),
            Err(PlatformError::MultipleParentsForbidden)
        );
    }

    #[test]
    fn foreign_node_id_preserved_structurally_via_raw_injection() {
        // Autonomy test: validate_structural must detect ForeignNodeId on injected bad endpoint
        // without going through insert_relation (which would reject early).
        let mut g_a: PlatformGraph<2, 2> =
            PlatformGraph::try_new(crate::platform::GraphId::new(101)).unwrap();
        let g_b: PlatformGraph<2, 2> =
            PlatformGraph::try_new(crate::platform::GraphId::new(201)).unwrap();

        let cpu = make_test_cpu(42);
        let id_from_a = g_a.insert_node(cpu).unwrap();

        // Create relation using id from g_a
        let bad_rel = Relation::new(RelationKind::BelongsToNuma, id_from_a, id_from_a);

        // Inject directly into g_b slots using raw (bypassing all checks)
        let mut g_b_mut = g_b;
        {
            let slots = g_b_mut.raw_relations_mut();
            for slot in slots.iter_mut() {
                if slot.is_none() {
                    *slot = Some(bad_rel);
                    break;
                }
            }
        }

        // Structural validation must autonomously report the precise ForeignNodeId
        // (not PendingRelation or anything else).
        assert_eq!(
            validate_structural(&g_b_mut),
            Err(PlatformError::ForeignNodeId)
        );
    }

    // -------------------------------------------------------------------------
    // P1-R2C memory autonomy tests (bypass builder via insert_node + raw)
    // -------------------------------------------------------------------------

    use crate::platform::attributes::MemoryAttributes;
    use crate::platform::node::MemoryRegionNode;

    fn make_test_mem(
        base: u64,
        length: u64,
        kind: crate::platform::attributes::MemoryKind,
    ) -> PlatformNode {
        let p = crate::platform::provenance::Provenance::synthetic(0, 0);
        PlatformNode::MemoryRegion(MemoryRegionNode::new(
            base,
            length,
            kind,
            MemoryAttributes::empty(),
            p,
        ))
    }

    #[test]
    fn structural_detects_memory_empty_and_overflow_autonomously() {
        let mut g: PlatformGraph<8, 8> =
            PlatformGraph::try_new(crate::platform::GraphId::new(7001)).unwrap();
        // Empty
        let _ = g.insert_node(make_test_mem(
            0x1000,
            0,
            crate::platform::attributes::MemoryKind::Usable,
        ));
        assert_eq!(validate_structural(&g), Err(PlatformError::EmptyInterval));

        // Fresh graph for overflow
        let mut g2: PlatformGraph<8, 8> =
            PlatformGraph::try_new(crate::platform::GraphId::new(7002)).unwrap();
        let _ = g2.insert_node(make_test_mem(
            u64::MAX,
            1,
            crate::platform::attributes::MemoryKind::Usable,
        ));
        assert_eq!(
            validate_structural(&g2),
            Err(PlatformError::AddressOverflow)
        );
    }

    #[test]
    fn structural_detects_memory_duplicate_and_conflict_and_overlap() {
        // Duplicate (same payload ignoring prov)
        let mut g: PlatformGraph<8, 8> =
            PlatformGraph::try_new(crate::platform::GraphId::new(7003)).unwrap();
        let m1 = make_test_mem(
            0x1000,
            0x1000,
            crate::platform::attributes::MemoryKind::Usable,
        );
        let m2 = make_test_mem(
            0x1000,
            0x1000,
            crate::platform::attributes::MemoryKind::Usable,
        );
        let _ = g.insert_node(m1);
        let _ = g.insert_node(m2);
        assert_eq!(validate_structural(&g), Err(PlatformError::DuplicateNode));

        // Conflict (same span+kind, different attrs)
        let mut g2: PlatformGraph<8, 8> =
            PlatformGraph::try_new(crate::platform::GraphId::new(7004)).unwrap();
        let c1 = make_test_mem(
            0x2000,
            0x1000,
            crate::platform::attributes::MemoryKind::Reserved,
        );
        let mut attrs2 = MemoryAttributes::empty();
        attrs2.insert(MemoryAttributes::READABLE);
        let c2 = PlatformNode::MemoryRegion(MemoryRegionNode::new(
            0x2000,
            0x1000,
            crate::platform::attributes::MemoryKind::Reserved,
            attrs2,
            crate::platform::provenance::Provenance::synthetic(9, 9),
        ));
        let _ = g2.insert_node(c1);
        let _ = g2.insert_node(c2);
        assert_eq!(
            validate_structural(&g2),
            Err(PlatformError::ConflictingNode)
        );

        // Partial overlap
        let mut g3: PlatformGraph<8, 8> =
            PlatformGraph::try_new(crate::platform::GraphId::new(7005)).unwrap();
        let o1 = make_test_mem(
            0x1000,
            0x2000,
            crate::platform::attributes::MemoryKind::Usable,
        );
        let o2 = make_test_mem(
            0x1800,
            0x1000,
            crate::platform::attributes::MemoryKind::Mmio,
        );
        let _ = g3.insert_node(o1);
        let _ = g3.insert_node(o2);
        assert_eq!(
            validate_structural(&g3),
            Err(PlatformError::InvalidMemoryOverlap)
        );
    }

    #[test]
    fn structural_accepts_allowed_memory_containment_and_rejects_bad() {
        let mut g: PlatformGraph<8, 8> =
            PlatformGraph::try_new(crate::platform::GraphId::new(7006)).unwrap();
        let outer = make_test_mem(
            0x0000,
            0x8000,
            crate::platform::attributes::MemoryKind::Usable,
        );
        let inner = make_test_mem(
            0x1000,
            0x1000,
            crate::platform::attributes::MemoryKind::KernelImage,
        );
        let _ = g.insert_node(outer);
        let _ = g.insert_node(inner);
        assert_eq!(validate_structural(&g), Ok(()));
    }

    // -------------------------------------------------------------------------
    // P1-R2C: duplicate precedes conflict independent of slot/insert order
    // -------------------------------------------------------------------------

    fn make_mem_with_attrs(
        base: u64,
        length: u64,
        kind: crate::platform::attributes::MemoryKind,
        attrs: crate::platform::attributes::MemoryAttributes,
    ) -> PlatformNode {
        let p = crate::platform::provenance::Provenance::synthetic(0, 0);
        PlatformNode::MemoryRegion(crate::platform::node::MemoryRegionNode::new(
            base, length, kind, attrs, p,
        ))
    }

    #[test]
    fn memory_duplicate_precedes_conflict_independent_of_slot_order() {
        use crate::platform::attributes::MemoryAttributes;
        let kind = crate::platform::attributes::MemoryKind::Usable;
        let base = 0x1000u64;
        let len = 0x1000u64;

        // A: empty attrs
        let attrs_a = MemoryAttributes::empty();
        let a = make_mem_with_attrs(base, len, kind, attrs_a);

        // B: has READABLE
        let mut attrs_b = MemoryAttributes::empty();
        attrs_b.insert(MemoryAttributes::READABLE);
        let b = make_mem_with_attrs(base, len, kind, attrs_b);

        // C: empty attrs (duplicate of A)
        let attrs_c = MemoryAttributes::empty();
        let c = make_mem_with_attrs(base, len, kind, attrs_c);

        // Orders with three items: always expect Duplicate (A dup C), even if B is "in between"
        let orders_three: &[&[PlatformNode]] = &[
            &[a, b, c], // A, B, C
            &[a, c, b], // A, C, B
            &[b, a, c], // B, A, C
        ];

        for (i, nodes) in orders_three.iter().enumerate() {
            let mut g: PlatformGraph<8, 8> =
                PlatformGraph::try_new(crate::platform::GraphId::new(7100 + i as u32)).unwrap();
            for n in nodes.iter() {
                let _ = g.insert_node(*n);
            }
            assert_eq!(
                validate_structural(&g),
                Err(PlatformError::DuplicateNode),
                "order {i} failed to report DuplicateNode"
            );
        }

        // Pairs A,B and B,A : pure conflict (no semantic duplicate present)
        let orders_conflict: &[&[PlatformNode]] = &[&[a, b], &[b, a]];

        for (i, nodes) in orders_conflict.iter().enumerate() {
            let mut g: PlatformGraph<8, 8> =
                PlatformGraph::try_new(crate::platform::GraphId::new(7120 + i as u32)).unwrap();
            for n in nodes.iter() {
                let _ = g.insert_node(*n);
            }
            assert_eq!(
                validate_structural(&g),
                Err(PlatformError::ConflictingNode),
                "conflict order {i} failed"
            );
        }
    }

    // -------------------------------------------------------------------------
    // P1-R2C: dup/conflict take precedence over overlap, independent of order
    // -------------------------------------------------------------------------

    #[test]
    fn memory_duplicate_precedes_overlap_independent_of_slot_order() {
        use crate::platform::attributes::MemoryAttributes;
        let kind = crate::platform::attributes::MemoryKind::Usable;
        let base = 0x2000u64;
        let len = 0x1000u64;

        // Two semantic dups
        let dup1 = make_mem_with_attrs(base, len, kind, MemoryAttributes::empty());
        let dup2 = make_mem_with_attrs(base, len, kind, MemoryAttributes::empty());

        // Third: partial overlap (bad)
        let bad = make_mem_with_attrs(0x2800, 0x1000, kind, MemoryAttributes::empty());

        // At least two different insert orders
        let orders: &[&[PlatformNode]] = &[&[dup1, dup2, bad], &[bad, dup1, dup2]];

        for (i, nodes) in orders.iter().enumerate() {
            let mut g: PlatformGraph<8, 8> =
                PlatformGraph::try_new(crate::platform::GraphId::new(7200 + i as u32)).unwrap();
            for n in nodes.iter() {
                let _ = g.insert_node(*n);
            }
            assert_eq!(
                validate_structural(&g),
                Err(PlatformError::DuplicateNode),
                "dup+overlap order {i}"
            );
        }
    }

    #[test]
    fn memory_conflict_precedes_overlap_independent_of_slot_order() {
        use crate::platform::attributes::MemoryAttributes;
        let kind = crate::platform::attributes::MemoryKind::Reserved;
        let base = 0x4000u64;
        let len = 0x2000u64;

        // Same key, different payload -> conflict pair
        let attrs1 = MemoryAttributes::empty();
        let mut attrs2 = MemoryAttributes::empty();
        attrs2.insert(MemoryAttributes::READABLE);
        let c1 = make_mem_with_attrs(base, len, kind, attrs1);
        let c2 = make_mem_with_attrs(base, len, kind, attrs2);

        // bad overlap
        let bad = make_mem_with_attrs(0x4800, 0x1000, kind, MemoryAttributes::empty());

        let orders: &[&[PlatformNode]] = &[&[c1, c2, bad], &[bad, c1, c2]];

        for (i, nodes) in orders.iter().enumerate() {
            let mut g: PlatformGraph<8, 8> =
                PlatformGraph::try_new(crate::platform::GraphId::new(7220 + i as u32)).unwrap();
            for n in nodes.iter() {
                let _ = g.insert_node(*n);
            }
            assert_eq!(
                validate_structural(&g),
                Err(PlatformError::ConflictingNode),
                "conflict+overlap order {i}"
            );
        }
    }

    // -------------------------------------------------------------------------
    // P1-R2D: node local property autonomy (bypass builder via insert_node)
    // -------------------------------------------------------------------------

    use crate::platform::attributes::{
        BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, MemoryKind,
    };
    use crate::platform::node::{BusNode, DeviceNode, IommuUnitNode, TimerSourceNode};

    fn make_bad_mmio_empty() -> PlatformNode {
        let p = crate::platform::provenance::Provenance::synthetic(0, 0);
        PlatformNode::Device(DeviceNode::new(
            crate::platform::attributes::DeviceClass::Platform,
            DeviceLocator::Mmio {
                base: 0x1000,
                length: 0,
            },
            DeviceCapabilities::from_bits(0),
            p,
        ))
    }

    fn make_bad_mmio_overflow() -> PlatformNode {
        let p = crate::platform::provenance::Provenance::synthetic(0, 0);
        PlatformNode::Device(DeviceNode::new(
            crate::platform::attributes::DeviceClass::Platform,
            DeviceLocator::Mmio {
                base: u64::MAX,
                length: 1,
            },
            DeviceCapabilities::from_bits(0),
            p,
        ))
    }

    fn make_bad_timer_zero() -> PlatformNode {
        let p = crate::platform::provenance::Provenance::synthetic(0, 0);
        PlatformNode::Timer(TimerSourceNode {
            timer_id: 1,
            scope: 0,
            frequency_hz: Some(0),
            monotonic: true,
            periodic: false,
            per_cpu: false,
            provenance: p,
        })
    }

    fn make_bad_iommu_width() -> PlatformNode {
        let p = crate::platform::provenance::Provenance::synthetic(0, 0);
        PlatformNode::Iommu(IommuUnitNode {
            unit_id: 1,
            input_address_width: 0,
            output_address_width: 48,
            coherency: false,
            interrupt_remapping: false,
            page_size_mask: 1u32 << 12,
            provenance: p,
        })
    }

    fn make_bad_iommu_mask() -> PlatformNode {
        let p = crate::platform::provenance::Provenance::synthetic(0, 0);
        PlatformNode::Iommu(IommuUnitNode {
            unit_id: 2,
            input_address_width: 48,
            output_address_width: 48,
            coherency: false,
            interrupt_remapping: false,
            page_size_mask: 0,
            provenance: p,
        })
    }

    #[test]
    fn structural_detects_mmio_empty_autonomously() {
        let mut g: PlatformGraph<4, 4> =
            PlatformGraph::try_new(crate::platform::GraphId::new(8001)).unwrap();
        let _ = g.insert_node(make_bad_mmio_empty());
        assert_eq!(validate_structural(&g), Err(PlatformError::EmptyInterval));
    }

    #[test]
    fn structural_detects_mmio_overflow_autonomously() {
        let mut g: PlatformGraph<4, 4> =
            PlatformGraph::try_new(crate::platform::GraphId::new(8002)).unwrap();
        let _ = g.insert_node(make_bad_mmio_overflow());
        assert_eq!(validate_structural(&g), Err(PlatformError::AddressOverflow));
    }

    #[test]
    fn structural_detects_timer_zero_autonomously() {
        let mut g: PlatformGraph<4, 4> =
            PlatformGraph::try_new(crate::platform::GraphId::new(8003)).unwrap();
        let _ = g.insert_node(make_bad_timer_zero());
        assert_eq!(validate_structural(&g), Err(PlatformError::InvalidProperty));
    }

    #[test]
    fn structural_detects_iommu_width_zero_autonomously() {
        let mut g: PlatformGraph<4, 4> =
            PlatformGraph::try_new(crate::platform::GraphId::new(8004)).unwrap();
        let _ = g.insert_node(make_bad_iommu_width());
        assert_eq!(validate_structural(&g), Err(PlatformError::InvalidProperty));
    }

    #[test]
    fn structural_detects_iommu_mask_zero_autonomously() {
        let mut g: PlatformGraph<4, 4> =
            PlatformGraph::try_new(crate::platform::GraphId::new(8005)).unwrap();
        let _ = g.insert_node(make_bad_iommu_mask());
        assert_eq!(validate_structural(&g), Err(PlatformError::InvalidBitmask));
    }

    // Additional structural autonomy for IOMMU per P1-R2D (direct insert_node)
    fn make_bad_iommu_input_65() -> PlatformNode {
        let p = crate::platform::provenance::Provenance::synthetic(0, 0);
        PlatformNode::Iommu(IommuUnitNode {
            unit_id: 10,
            input_address_width: 65,
            output_address_width: 48,
            coherency: false,
            interrupt_remapping: false,
            page_size_mask: 1u32 << 12,
            provenance: p,
        })
    }

    fn make_bad_iommu_output_zero() -> PlatformNode {
        let p = crate::platform::provenance::Provenance::synthetic(0, 0);
        PlatformNode::Iommu(IommuUnitNode {
            unit_id: 11,
            input_address_width: 48,
            output_address_width: 0,
            coherency: false,
            interrupt_remapping: false,
            page_size_mask: 1u32 << 12,
            provenance: p,
        })
    }

    fn make_bad_iommu_output_65() -> PlatformNode {
        let p = crate::platform::provenance::Provenance::synthetic(0, 0);
        PlatformNode::Iommu(IommuUnitNode {
            unit_id: 12,
            input_address_width: 48,
            output_address_width: 65,
            coherency: false,
            interrupt_remapping: false,
            page_size_mask: 1u32 << 12,
            provenance: p,
        })
    }

    #[test]
    fn structural_detects_iommu_input_width_65_autonomously() {
        let mut g: PlatformGraph<4, 4> =
            PlatformGraph::try_new(crate::platform::GraphId::new(8006)).unwrap();
        let _ = g.insert_node(make_bad_iommu_input_65());
        assert_eq!(validate_structural(&g), Err(PlatformError::InvalidProperty));
    }

    #[test]
    fn structural_detects_iommu_output_width_zero_autonomously() {
        let mut g: PlatformGraph<4, 4> =
            PlatformGraph::try_new(crate::platform::GraphId::new(8007)).unwrap();
        let _ = g.insert_node(make_bad_iommu_output_zero());
        assert_eq!(validate_structural(&g), Err(PlatformError::InvalidProperty));
    }

    #[test]
    fn structural_detects_iommu_output_width_65_autonomously() {
        let mut g: PlatformGraph<4, 4> =
            PlatformGraph::try_new(crate::platform::GraphId::new(8008)).unwrap();
        let _ = g.insert_node(make_bad_iommu_output_65());
        assert_eq!(validate_structural(&g), Err(PlatformError::InvalidProperty));
    }

    #[test]
    fn structural_iommu_precedence_width_before_mask() {
        // widths invalid (0) + mask=0 must be InvalidProperty (widths first)
        let mut g: PlatformGraph<4, 4> =
            PlatformGraph::try_new(crate::platform::GraphId::new(8009)).unwrap();
        let p = crate::platform::provenance::Provenance::synthetic(0, 0);
        let bad = PlatformNode::Iommu(IommuUnitNode {
            unit_id: 20,
            input_address_width: 0,
            output_address_width: 0,
            coherency: false,
            interrupt_remapping: false,
            page_size_mask: 0,
            provenance: p,
        });
        let _ = g.insert_node(bad);
        assert_eq!(validate_structural(&g), Err(PlatformError::InvalidProperty));

        // valid widths + mask=0 -> InvalidBitmask
        let mut g2: PlatformGraph<4, 4> =
            PlatformGraph::try_new(crate::platform::GraphId::new(8010)).unwrap();
        let bad2 = PlatformNode::Iommu(IommuUnitNode {
            unit_id: 21,
            input_address_width: 48,
            output_address_width: 48,
            coherency: false,
            interrupt_remapping: false,
            page_size_mask: 0,
            provenance: p,
        });
        let _ = g2.insert_node(bad2);
        assert_eq!(validate_structural(&g2), Err(PlatformError::InvalidBitmask));
    }

    // -------------------------------------------------------------------------
    // P1-R2D: relation flags autonomy (bypass builder via insert_relation)
    // -------------------------------------------------------------------------

    fn make_two_nodes_for_relation() -> (
        PlatformGraph<4, 4>,
        crate::platform::id::NodeId,
        crate::platform::id::NodeId,
    ) {
        let mut g: PlatformGraph<4, 4> =
            PlatformGraph::try_new(crate::platform::GraphId::new(8100)).unwrap();
        let p = crate::platform::provenance::Provenance::synthetic(0, 0);
        let dev = PlatformNode::Device(DeviceNode::new(
            DeviceClass::Platform,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: 1,
            },
            DeviceCapabilities::from_bits(0),
            p,
        ));
        let bus = PlatformNode::Bus(BusNode {
            bus_id: 1,
            class: BusClass::Pci,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: false,
            provenance: p,
        });
        let d = g.insert_node(dev).unwrap();
        let bs = g.insert_node(bus).unwrap();
        (g, d, bs)
    }

    #[test]
    fn structural_detects_bad_relation_flags_autonomously() {
        let (mut g, d, bs) = make_two_nodes_for_relation();
        let bad = Relation {
            kind: RelationKind::AttachedToBus,
            source: d,
            target: bs,
            flags: 1,
        };
        // Low-level insert succeeds (bypasses local flag validation)
        g.insert_relation(bad)
            .expect("raw insert of bad flags must succeed for autonomy test");
        assert_eq!(validate_structural(&g), Err(PlatformError::InvalidBitmask));
    }

    #[test]
    fn structural_relation_flags_precedence_foreign() {
        let mut g: PlatformGraph<2, 2> =
            PlatformGraph::try_new(crate::platform::GraphId::new(8101)).unwrap();
        let p = crate::platform::provenance::Provenance::synthetic(0, 0);
        let dev = PlatformNode::Device(DeviceNode::new(
            DeviceClass::Platform,
            DeviceLocator::Virtual {
                transport: 0,
                identifier: 1,
            },
            DeviceCapabilities::from_bits(0),
            p,
        ));
        let d = g.insert_node(dev).unwrap();
        let foreign = crate::platform::id::NodeId::new(crate::platform::GraphId::new(999), 0, 1);

        let bad = Relation {
            kind: RelationKind::AttachedToBus,
            source: d,
            target: foreign,
            flags: 1,
        };
        // Must bypass insert_relation (which validates endpoints) and write raw slot to test
        // that validate_structural still sees ForeignNodeId (not masked by InvalidBitmask).
        {
            let slots = g.raw_relations_mut();
            for slot in slots.iter_mut() {
                if slot.is_none() {
                    *slot = Some(bad);
                    break;
                }
            }
        }
        assert_eq!(validate_structural(&g), Err(PlatformError::ForeignNodeId));
    }

    #[test]
    fn structural_relation_flags_precedence_self() {
        let (mut g, d, _bs) = make_two_nodes_for_relation();
        let bad = Relation {
            kind: RelationKind::AliasOf,
            source: d,
            target: d,
            flags: 1,
        };
        g.insert_relation(bad).expect("raw self insert");
        assert_eq!(
            validate_structural(&g),
            Err(PlatformError::SelfRelationForbidden)
        );
    }

    #[test]
    fn structural_relation_flags_precedence_incompatible() {
        let (mut g, _d, bs) = make_two_nodes_for_relation();
        // Use incompatible: Memory as source for AttachedToBus to bus
        let mem_node = PlatformNode::MemoryRegion(MemoryRegionNode::new(
            0x1000,
            0x1000,
            MemoryKind::Usable,
            MemoryAttributes::empty(),
            crate::platform::provenance::Provenance::synthetic(0, 0),
        ));
        let m = g.insert_node(mem_node).unwrap();
        let bad = Relation {
            kind: RelationKind::AttachedToBus,
            source: m,
            target: bs,
            flags: 1,
        };
        g.insert_relation(bad).expect("raw incompatible insert");
        assert_eq!(
            validate_structural(&g),
            Err(PlatformError::IncompatibleRelation)
        );
    }

    /// Explicit structural autonomy test: valid endpoints + compatible kinds + nonzero flags
    /// must yield InvalidBitmask (not masked by earlier checks). Uses low-level insert_relation.
    #[test]
    fn structural_relation_flags_valid_endpoints_compatible_kinds_yield_bitmask() {
        let (mut g, d, bs) = make_two_nodes_for_relation();
        let bad = Relation {
            kind: RelationKind::AttachedToBus,
            source: d,
            target: bs,
            flags: 1,
        };
        g.insert_relation(bad)
            .expect("low-level insert of bad-flags must succeed for autonomy");
        assert_eq!(validate_structural(&g), Err(PlatformError::InvalidBitmask));
    }
}
