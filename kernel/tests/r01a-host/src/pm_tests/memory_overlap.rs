//! Integration tests for P1-R2C memory interval model and overlap policy.
//!
//! Covers disjoint/adjacent, allowed containments (order independent),
//! forbidden overlaps, overflow, atomicity, and structural autonomy
//! (direct injection bypassing builder).

use crate::platform::attributes::{MemoryAttributes, MemoryKind};
use crate::platform::builder::PlatformGraphBuilder;
use crate::platform::error::PlatformError;
use crate::platform::node::{MemoryRegionNode, PlatformNode};
use crate::platform::provenance::Provenance;

const SMALL_N: usize = 32;
const SMALL_R: usize = 8;

fn p() -> Provenance {
    Provenance::synthetic(0, 0)
}

fn make_mem(base: u64, length: u64, kind: MemoryKind) -> PlatformNode {
    PlatformNode::MemoryRegion(MemoryRegionNode::new(
        base,
        length,
        kind,
        MemoryAttributes::empty(),
        p(),
    ))
}

// -----------------------------------------------------------------------------
// 16. Casos sem overlap
// -----------------------------------------------------------------------------

#[test]
fn disjoint_regions_accepted_both_orders() {
    // A then B
    let mut b: PlatformGraphBuilder<SMALL_N, SMALL_R> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(0xD1)).unwrap();
    let a = make_mem(0x1000, 0x1000, MemoryKind::Usable);
    let bnode = make_mem(0x3000, 0x1000, MemoryKind::Reserved);
    let _ = b.add_node(a).unwrap();
    let _ = b.add_node(bnode).unwrap();
    let g = b.finalize().unwrap();
    assert_eq!(g.node_count(), 2);

    // B then A
    let mut b2: PlatformGraphBuilder<SMALL_N, SMALL_R> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(0xD2)).unwrap();
    let _ = b2.add_node(bnode).unwrap();
    let _ = b2.add_node(a).unwrap();
    let g2 = b2.finalize().unwrap();
    assert_eq!(g2.node_count(), 2);
}

#[test]
fn adjacent_regions_accepted_both_orders() {
    // [0x1000, 0x2000) + [0x2000, 0x3000)
    let mut b: PlatformGraphBuilder<SMALL_N, SMALL_R> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(0xA1)).unwrap();
    let a = make_mem(0x1000, 0x1000, MemoryKind::Usable);
    let bnode = make_mem(0x2000, 0x1000, MemoryKind::Firmware);
    let _ = b.add_node(a).unwrap();
    let _ = b.add_node(bnode).unwrap();
    b.finalize().unwrap();

    let mut b2: PlatformGraphBuilder<SMALL_N, SMALL_R> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(0xA2)).unwrap();
    let _ = b2.add_node(bnode).unwrap();
    let _ = b2.add_node(a).unwrap();
    b2.finalize().unwrap();
}

#[test]
fn high_addresses_above_4gib_accepted() {
    let mut b: PlatformGraphBuilder<SMALL_N, SMALL_R> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(0x00D1)).unwrap();
    // > 4 GiB
    let r1 = make_mem(0x2_0000_0000, 0x1000, MemoryKind::Usable);
    let r2 = make_mem(0x2_0000_1000, 0x1000, MemoryKind::Reserved); // adjacent
    let _ = b.add_node(r1).unwrap();
    let _ = b.add_node(r2).unwrap();
    b.finalize().unwrap();
}

// -----------------------------------------------------------------------------
// 17. Casos permitidos (9 pares, ordem independente, containment estrito)
// -----------------------------------------------------------------------------

#[test]
fn all_allowed_containment_pairs_are_order_independent() {
    // The 9 documented pairs with strict containment spans.
    let pairs: &[(MemoryKind, MemoryKind)] = &[
        (MemoryKind::Usable, MemoryKind::KernelImage),
        (MemoryKind::Firmware, MemoryKind::AcpiReclaimable),
        (MemoryKind::Reserved, MemoryKind::AcpiReclaimable),
        (MemoryKind::Firmware, MemoryKind::AcpiNvs),
        (MemoryKind::Reserved, MemoryKind::AcpiNvs),
        (MemoryKind::Firmware, MemoryKind::BootServices),
        (MemoryKind::Usable, MemoryKind::BootServices),
        (MemoryKind::Firmware, MemoryKind::RuntimeServices),
        (MemoryKind::Usable, MemoryKind::RuntimeServices),
    ];

    for (i, &(outer_k, inner_k)) in pairs.iter().enumerate() {
        // outer first
        let mut b: PlatformGraphBuilder<SMALL_N, SMALL_R> =
            PlatformGraphBuilder::try_new(crate::platform::GraphId::new(0xC000 + i as u32))
                .unwrap();
        let outer = make_mem(0x1000, 0x8000, outer_k);
        let inner = make_mem(0x2000, 0x1000, inner_k); // strict containment
        let _ = b.add_node(outer).unwrap();
        let _ = b.add_node(inner).unwrap();
        assert!(
            b.finalize().is_ok(),
            "outer-first failed for {:?} > {:?}",
            outer_k,
            inner_k
        );

        // inner first
        let mut b2: PlatformGraphBuilder<SMALL_N, SMALL_R> =
            PlatformGraphBuilder::try_new(crate::platform::GraphId::new(0xC100 + i as u32))
                .unwrap();
        let _ = b2.add_node(inner).unwrap();
        let _ = b2.add_node(outer).unwrap();
        assert!(
            b2.finalize().is_ok(),
            "inner-first failed for {:?} > {:?}",
            outer_k,
            inner_k
        );
    }
}

// -----------------------------------------------------------------------------
// 18. Casos proibidos
// -----------------------------------------------------------------------------

#[test]
fn two_usable_partial_overlap_rejected() {
    let mut b: PlatformGraphBuilder<SMALL_N, SMALL_R> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(0xF1)).unwrap();
    let a = make_mem(0x1000, 0x2000, MemoryKind::Usable);
    let bnode = make_mem(0x1800, 0x2000, MemoryKind::Usable);
    let _ = b.add_node(a).unwrap();
    let err = b.add_node(bnode).unwrap_err();
    assert_eq!(err, PlatformError::InvalidMemoryOverlap);
}

#[test]
fn mmio_partial_on_usable_rejected() {
    let mut b: PlatformGraphBuilder<SMALL_N, SMALL_R> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(0xF2)).unwrap();
    let a = make_mem(0x1000, 0x3000, MemoryKind::Usable);
    let m = make_mem(0x2000, 0x3000, MemoryKind::Mmio);
    let _ = b.add_node(a).unwrap();
    assert_eq!(
        b.add_node(m).unwrap_err(),
        PlatformError::InvalidMemoryOverlap
    );
}

#[test]
fn mmio_fully_inside_usable_rejected() {
    let mut b: PlatformGraphBuilder<SMALL_N, SMALL_R> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(0xF3)).unwrap();
    let a = make_mem(0x0000, 0x8000, MemoryKind::Usable);
    let m = make_mem(0x1000, 0x1000, MemoryKind::Mmio);
    let _ = b.add_node(a).unwrap();
    assert_eq!(
        b.add_node(m).unwrap_err(),
        PlatformError::InvalidMemoryOverlap
    );
}

#[test]
fn equal_spans_different_kinds_rejected() {
    let mut b: PlatformGraphBuilder<SMALL_N, SMALL_R> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(0xF4)).unwrap();
    let a = make_mem(0x1000, 0x1000, MemoryKind::Usable);
    let bnode = make_mem(0x1000, 0x1000, MemoryKind::Reserved);
    let _ = b.add_node(a).unwrap();
    assert_eq!(
        b.add_node(bnode).unwrap_err(),
        PlatformError::InvalidMemoryOverlap
    );
}

#[test]
fn allowed_overlay_outside_parent_is_partial_and_rejected() {
    // Usable [0x1000,0x5000)  KernelImage [0x4000,0x6000) -> partial, not pure containment
    let mut b: PlatformGraphBuilder<SMALL_N, SMALL_R> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(0xF5)).unwrap();
    let u = make_mem(0x1000, 0x4000, MemoryKind::Usable);
    let k = make_mem(0x4000, 0x2000, MemoryKind::KernelImage);
    let _ = b.add_node(u).unwrap();
    assert_eq!(
        b.add_node(k).unwrap_err(),
        PlatformError::InvalidMemoryOverlap
    );
}

#[test]
fn two_specialized_overlapping_rejected() {
    // KernelImage and BootServices overlapping (even if both could live in Usable)
    let mut b: PlatformGraphBuilder<SMALL_N, SMALL_R> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(0xF6)).unwrap();
    let k = make_mem(0x1000, 0x2000, MemoryKind::KernelImage);
    let bs = make_mem(0x1800, 0x1000, MemoryKind::BootServices);
    let _ = b.add_node(k).unwrap();
    assert_eq!(
        b.add_node(bs).unwrap_err(),
        PlatformError::InvalidMemoryOverlap
    );
}

// -----------------------------------------------------------------------------
// 19. Todos os containment não autorizados (exhaustive via builder, ambas ordens)
// -----------------------------------------------------------------------------

#[test]
fn all_non_allowed_containments_are_rejected_in_both_orders() {
    let allowed: &[(MemoryKind, MemoryKind)] = &[
        (MemoryKind::Usable, MemoryKind::KernelImage),
        (MemoryKind::Firmware, MemoryKind::AcpiReclaimable),
        (MemoryKind::Reserved, MemoryKind::AcpiReclaimable),
        (MemoryKind::Firmware, MemoryKind::AcpiNvs),
        (MemoryKind::Reserved, MemoryKind::AcpiNvs),
        (MemoryKind::Firmware, MemoryKind::BootServices),
        (MemoryKind::Usable, MemoryKind::BootServices),
        (MemoryKind::Firmware, MemoryKind::RuntimeServices),
        (MemoryKind::Usable, MemoryKind::RuntimeServices),
    ];

    let kinds: &[MemoryKind] = &[
        MemoryKind::Usable,
        MemoryKind::Reserved,
        MemoryKind::Firmware,
        MemoryKind::Mmio,
        MemoryKind::Persistent,
        MemoryKind::NonVolatile,
        MemoryKind::AcpiReclaimable,
        MemoryKind::AcpiNvs,
        MemoryKind::KernelImage,
        MemoryKind::BootServices,
        MemoryKind::RuntimeServices,
        MemoryKind::DevicePrivate,
        MemoryKind::Unknown,
    ];

    let mut gid: u32 = 0x200;
    let mut rejected_count = 0usize;

    for &outer_k in kinds {
        for &inner_k in kinds {
            if allowed.iter().any(|&(o, i)| o == outer_k && i == inner_k) {
                continue;
            }

            // outer first, then inner
            let mut b1: PlatformGraphBuilder<SMALL_N, SMALL_R> =
                PlatformGraphBuilder::try_new(crate::platform::GraphId::new(gid)).unwrap();
            gid = gid.wrapping_add(1);
            let outer1 = make_mem(0x0000, 0x10000, outer_k);
            let inner1 = make_mem(0x1000, 0x1000, inner_k);
            let _ = b1.add_node(outer1).unwrap();
            let err1 = b1.add_node(inner1).unwrap_err();
            assert_eq!(
                err1,
                PlatformError::InvalidMemoryOverlap,
                "outer-first failed for {:?} > {:?}",
                outer_k,
                inner_k
            );
            rejected_count += 1;

            // inner first, then outer (containment direction inverted but policy symmetric)
            let mut b2: PlatformGraphBuilder<SMALL_N, SMALL_R> =
                PlatformGraphBuilder::try_new(crate::platform::GraphId::new(gid)).unwrap();
            gid = gid.wrapping_add(1);
            let inner2 = make_mem(0x1000, 0x1000, inner_k);
            let outer2 = make_mem(0x0000, 0x10000, outer_k);
            let _ = b2.add_node(inner2).unwrap();
            let err2 = b2.add_node(outer2).unwrap_err();
            assert_eq!(
                err2,
                PlatformError::InvalidMemoryOverlap,
                "inner-first failed for {:?} > {:?}",
                outer_k,
                inner_k
            );
            rejected_count += 1;
        }
    }

    // 13x13 = 169 total pairs, 9 allowed => 160 rejected, x2 orders = 320 rejections exercised
    assert_eq!(rejected_count, 320);
}

// -----------------------------------------------------------------------------
// 20. Overflow e limites
// -----------------------------------------------------------------------------

#[test]
fn overflow_base_max_length_one() {
    let mut b: PlatformGraphBuilder<SMALL_N, SMALL_R> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(0x00E1)).unwrap();
    let bad = make_mem(u64::MAX, 1, MemoryKind::Usable);
    // Local validation catches first
    assert_eq!(b.add_node(bad).unwrap_err(), PlatformError::AddressOverflow);
}

#[test]
fn valid_near_u64_max() {
    let mut b: PlatformGraphBuilder<SMALL_N, SMALL_R> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(0x00E2)).unwrap();
    let r = make_mem(u64::MAX - 1, 1, MemoryKind::Usable); // [u64::MAX-1, u64::MAX)
    let _ = b.add_node(r).unwrap();
    b.finalize().unwrap();
}

#[test]
fn large_base_valid_length_accepted() {
    let mut b: PlatformGraphBuilder<SMALL_N, SMALL_R> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(0x00E3)).unwrap();
    let r = make_mem(0x1_0000_0000_0000, 0x1000, MemoryKind::Reserved);
    let _ = b.add_node(r).unwrap();
    b.finalize().unwrap();
}

// -----------------------------------------------------------------------------
// 21. Atomicidade
// -----------------------------------------------------------------------------

#[test]
fn overlap_error_is_atomic_forbidden() {
    let mut b: PlatformGraphBuilder<SMALL_N, SMALL_R> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(0x00F1)).unwrap();
    let good = make_mem(0x1000, 0x1000, MemoryKind::Usable);
    let bad = make_mem(0x0800, 0x2000, MemoryKind::Mmio); // partial overlap

    // 1. insert original
    let _ = b.add_node(good).unwrap();
    // 2. reject partial
    let before = b.node_count();
    let err = b.add_node(bad).unwrap_err();
    assert_eq!(err, PlatformError::InvalidMemoryOverlap);
    // 3. count unchanged
    assert_eq!(b.node_count(), before);

    // 4. insert another disjoint valid
    let other = make_mem(0x9000, 0x1000, MemoryKind::Reserved);
    let _ = b.add_node(other).unwrap();

    // 5. finalize
    let g = b.finalize().unwrap();
    // 6. exactly two regions
    assert_eq!(g.node_count(), 2);

    // 7+8. verify spans using iter_nodes (no public queries)
    let mut spans: Vec<(u64, u64)> = g
        .iter_nodes()
        .filter_map(|(_, n)| {
            if let PlatformNode::MemoryRegion(m) = n {
                Some((m.base, m.length))
            } else {
                None
            }
        })
        .collect();
    spans.sort();
    assert_eq!(spans, vec![(0x1000, 0x1000), (0x9000, 0x1000)]);
    // rejected span must not be present
    assert!(!spans.iter().any(|&(ba, _)| ba == 0x0800));
}

#[test]
fn overlap_error_is_atomic_requires_priority() {
    let mut b: PlatformGraphBuilder<SMALL_N, SMALL_R> =
        PlatformGraphBuilder::try_new(crate::platform::GraphId::new(0x00F2)).unwrap();
    let outer = make_mem(0x0000, 0x8000, MemoryKind::Usable);
    let inner_bad = make_mem(0x1000, 0x1000, MemoryKind::Mmio); // containment but not allowed

    // 1. insert original
    let _ = b.add_node(outer).unwrap();
    // 2. reject bad containment (RequiresPriority)
    let before = b.node_count();
    assert_eq!(
        b.add_node(inner_bad).unwrap_err(),
        PlatformError::InvalidMemoryOverlap
    );
    // 3. count unchanged
    assert_eq!(b.node_count(), before);

    // 4. insert another disjoint valid
    let other = make_mem(0x9000, 0x1000, MemoryKind::Reserved);
    let _ = b.add_node(other).unwrap();

    // 5. finalize
    let g = b.finalize().unwrap();
    // 6. exactly two
    assert_eq!(g.node_count(), 2);

    // 7+8. verify accepted spans via iter_nodes(); rejected not present
    let mut spans: Vec<(u64, u64)> = g
        .iter_nodes()
        .filter_map(|(_, n)| {
            if let PlatformNode::MemoryRegion(m) = n {
                Some((m.base, m.length))
            } else {
                None
            }
        })
        .collect();
    spans.sort();
    assert_eq!(spans, vec![(0x0000, 0x8000), (0x9000, 0x1000)]);
    assert!(!spans
        .iter()
        .any(|&(ba, _)| ba == 0x1000 && spans.iter().any(|&(_, l)| l == 0x1000)));
}

// -----------------------------------------------------------------------------
// 22. Autonomia estrutural (bypass builder via PlatformGraph::insert_node)
//
// These are implemented as *internal* crate tests (pub(crate) visibility) in
// src/validation.rs (and src/memory.rs) following the style of existing
// cardinality/hierarchy autonomy tests. Integration tests here use the public
// builder + finalize paths. The internal tests verify that validate_structural
// catches bad injected memory state for empty/overflow/dup/conflict/overlap.
// -----------------------------------------------------------------------------
