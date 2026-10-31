//! Internal memory interval model and overlap policy (P1-R2C).
//!
//! All logic for physical intervals, geometric classification, and
//! MemoryKind-specific containment/overlap policy is centralized here.
//! Not re-exported publicly in this phase.

use crate::platform::attributes::{MemoryKind, OverlapPolicy};
use crate::platform::error::{PlatformError, Result};
use crate::platform::graph::PlatformGraph;
use crate::platform::node::{MemoryRegionNode, PlatformNode};

/// A half-open physical address interval [start, end_exclusive).
///
/// Invariants (enforced by constructor):
/// - length > 0
/// - end_exclusive = base + length without overflow
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PhysicalInterval {
    start: u64,
    end_exclusive: u64,
}

impl PhysicalInterval {
    /// Construct a valid interval. Rejects length==0 and arithmetic overflow.
    pub(crate) fn try_new(base: u64, length: u64) -> Result<Self> {
        if length == 0 {
            return Err(PlatformError::EmptyInterval);
        }
        let end_exclusive = base
            .checked_add(length)
            .ok_or(PlatformError::AddressOverflow)?;
        Ok(Self {
            start: base,
            end_exclusive,
        })
    }

    pub(crate) fn start(&self) -> u64 {
        self.start
    }

    pub(crate) fn end_exclusive(&self) -> u64 {
        self.end_exclusive
    }

    #[cfg(test)]
    pub(crate) fn length(&self) -> u64 {
        self.end_exclusive - self.start
    }
}

/// Geometric relationship between two intervals using [start, end_exclusive) semantics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IntervalRelation {
    /// No intersection and not touching (gap between them).
    Disjoint,
    /// Touching at an endpoint but no interior overlap: a.end == b.start or vice-versa.
    Adjacent,
    /// Identical spans.
    Equal,
    /// a strictly contains b (a != b).
    Contains,
    /// b strictly contains a (a != b).
    ContainedBy,
    /// Intersect but neither contains the other.
    PartialOverlap,
}

/// Classify the relationship between two intervals.
///
/// Deterministic and with coherent geometric inversion:
/// - Contains(a,b) inverts to ContainedBy(b,a) and vice-versa.
/// - Disjoint, Adjacent, Equal, PartialOverlap are symmetric under swap.
///
/// The result for a given unordered pair is independent of call order
/// in the symmetric cases; inversion is explicit and stable for asymmetric.
pub(crate) fn classify(a: &PhysicalInterval, b: &PhysicalInterval) -> IntervalRelation {
    if a.start() == b.start() && a.end_exclusive() == b.end_exclusive() {
        return IntervalRelation::Equal;
    }
    if a.end_exclusive() == b.start() || b.end_exclusive() == a.start() {
        return IntervalRelation::Adjacent;
    }
    if a.end_exclusive() <= b.start() || b.end_exclusive() <= a.start() {
        return IntervalRelation::Disjoint;
    }
    // At this point the intervals have a non-empty interior intersection.
    if a.start() <= b.start() && a.end_exclusive() >= b.end_exclusive() {
        return IntervalRelation::Contains;
    }
    if b.start() <= a.start() && b.end_exclusive() >= a.end_exclusive() {
        return IntervalRelation::ContainedBy;
    }
    IntervalRelation::PartialOverlap
}

/// Central function: decide overlap policy between two memory regions.
///
/// Returns:
/// - Ok(None) for Disjoint or Adjacent (acceptable, no overlap)
/// - Ok(Some(Allowed)) for explicitly permitted containment
/// - Ok(Some(Forbidden)) or Ok(Some(RequiresPriority)) for cases that must be rejected in P1
pub(crate) fn memory_overlap_policy(
    a: &MemoryRegionNode,
    b: &MemoryRegionNode,
) -> Result<Option<OverlapPolicy>> {
    let ia = PhysicalInterval::try_new(a.base, a.length)?;
    let ib = PhysicalInterval::try_new(b.base, b.length)?;
    let rel = classify(&ia, &ib);

    match rel {
        IntervalRelation::Disjoint | IntervalRelation::Adjacent => Ok(None),
        IntervalRelation::PartialOverlap => Ok(Some(OverlapPolicy::Forbidden)),
        IntervalRelation::Equal => {
            // Same span. If kinds differ this will be caught as RequiresPriority.
            // Same key (base+len+kind) is handled by semantic duplicate logic before
            // we reach here in normal builder flow. For autonomy we still classify.
            Ok(Some(OverlapPolicy::RequiresPriority))
        }
        IntervalRelation::Contains | IntervalRelation::ContainedBy => {
            let (outer, inner) = if rel == IntervalRelation::Contains {
                (a, b)
            } else {
                (b, a)
            };
            let policy = containment_policy(outer.kind, inner.kind);
            Ok(Some(policy))
        }
    }
}

/// P1 containment policy for strict containment (outer contains inner).
///
/// Only the 9 documented pairs are Allowed. Everything else is RequiresPriority
/// (will be rejected until explicit priority model exists).
pub(crate) const fn containment_policy(outer: MemoryKind, inner: MemoryKind) -> OverlapPolicy {
    match (outer, inner) {
        (MemoryKind::Usable, MemoryKind::KernelImage) => OverlapPolicy::Allowed,
        (MemoryKind::Firmware, MemoryKind::AcpiReclaimable) => OverlapPolicy::Allowed,
        (MemoryKind::Reserved, MemoryKind::AcpiReclaimable) => OverlapPolicy::Allowed,
        (MemoryKind::Firmware, MemoryKind::AcpiNvs) => OverlapPolicy::Allowed,
        (MemoryKind::Reserved, MemoryKind::AcpiNvs) => OverlapPolicy::Allowed,
        (MemoryKind::Firmware, MemoryKind::BootServices) => OverlapPolicy::Allowed,
        (MemoryKind::Usable, MemoryKind::BootServices) => OverlapPolicy::Allowed,
        (MemoryKind::Firmware, MemoryKind::RuntimeServices) => OverlapPolicy::Allowed,
        (MemoryKind::Usable, MemoryKind::RuntimeServices) => OverlapPolicy::Allowed,
        _ => OverlapPolicy::RequiresPriority,
    }
}

/// Validate that adding this candidate memory region would not violate
/// interval validity or overlap policy against already-present regions.
///
/// Called by builder after local validation and semantic key check.
/// Must not mutate the graph.
pub(crate) fn validate_candidate_memory_region<const N: usize, const R: usize>(
    graph: &PlatformGraph<N, R>,
    candidate: &MemoryRegionNode,
) -> Result<()> {
    // Validate the candidate itself (defensive; builder already called validate_local)
    let _ = PhysicalInterval::try_new(candidate.base, candidate.length)?;

    for (_, node) in graph.iter_nodes() {
        if let PlatformNode::MemoryRegion(existing) = node {
            let policy = memory_overlap_policy(candidate, existing)?;
            match policy {
                None | Some(OverlapPolicy::Allowed) => {}
                Some(OverlapPolicy::Forbidden) | Some(OverlapPolicy::RequiresPriority) => {
                    return Err(PlatformError::InvalidMemoryOverlap);
                }
            }
        }
    }
    Ok(())
}

/// Full structural validation of all memory regions in the graph.
/// Used by validate_structural for autonomy (bypass-builder injection cases).
///
/// Passes (order defines precedence, independent of slot storage order):
/// Pass 0: local validity for every region (EmptyInterval / AddressOverflow)
/// Pass 1: semantic duplicates (same base+length+kind + payload eq ignoring provenance)
/// Pass 2: conflicts (same key, different payload) — only if no dups in pass 1
/// Pass 3: overlap policy violations (lower precedence)
///
/// Final required precedence:
///   EmptyInterval / AddressOverflow > DuplicateNode > ConflictingNode > InvalidMemoryOverlap
///
/// All pair scans use ia >= ib for deterministic unordered pairs.
pub(crate) fn validate_all_memory_regions<const N: usize, const R: usize>(
    graph: &PlatformGraph<N, R>,
) -> Result<()> {
    // Pass 0: local validation of every memory region (EmptyInterval / AddressOverflow)
    for (_, node) in graph.iter_nodes() {
        if let PlatformNode::MemoryRegion(m) = node {
            let _ = PhysicalInterval::try_new(m.base, m.length)?;
        }
    }

    // Pass 1 — semantic duplicates (same base+length+kind AND payload equal ignoring provenance).
    // This pass must complete its scan for any duplicate before conflicts are considered.
    // Precedence: DuplicateNode always wins over ConflictingNode if both present.
    for (ia, na) in graph.iter_nodes() {
        let ma = match na {
            PlatformNode::MemoryRegion(m) => *m,
            _ => continue,
        };
        for (ib, nb) in graph.iter_nodes() {
            // Compare each pair only once in a deterministic direction
            if ia >= ib {
                continue;
            }
            let mb = match nb {
                PlatformNode::MemoryRegion(m) => *m,
                _ => continue,
            };

            if ma.base == mb.base && ma.length == mb.length && ma.kind == mb.kind {
                let pa = PlatformNode::MemoryRegion(ma);
                let pb = PlatformNode::MemoryRegion(mb);
                if pa.semantic_eq_ignoring_provenance(&pb) {
                    return Err(PlatformError::DuplicateNode);
                }
                // Same key but different payload: defer to conflict pass.
                // Do not return here; keep scanning in case a true duplicate pair exists.
            }
        }
    }

    // Pass 2 — conflicts (same key, different payload). Reached only if no semantic duplicates existed.
    for (ia, na) in graph.iter_nodes() {
        let ma = match na {
            PlatformNode::MemoryRegion(m) => *m,
            _ => continue,
        };
        for (ib, nb) in graph.iter_nodes() {
            if ia >= ib {
                continue;
            }
            let mb = match nb {
                PlatformNode::MemoryRegion(m) => *m,
                _ => continue,
            };

            if ma.base == mb.base && ma.length == mb.length && ma.kind == mb.kind {
                // Pass 1 already proved it is not a semantic duplicate.
                return Err(PlatformError::ConflictingNode);
            }
        }
    }

    // Pass 3 — overlap policy for regions that are not same-key.
    // Only after dups and conflicts cleared.
    for (ia, na) in graph.iter_nodes() {
        let ma = match na {
            PlatformNode::MemoryRegion(m) => *m,
            _ => continue,
        };
        for (ib, nb) in graph.iter_nodes() {
            if ia >= ib {
                continue;
            }
            let mb = match nb {
                PlatformNode::MemoryRegion(m) => *m,
                _ => continue,
            };

            // Skip pairs already classified as same-key (handled in passes 1/2)
            if ma.base == mb.base && ma.length == mb.length && ma.kind == mb.kind {
                continue;
            }

            let policy = memory_overlap_policy(&ma, &mb)?;
            match policy {
                None | Some(OverlapPolicy::Allowed) => {}
                Some(OverlapPolicy::Forbidden) | Some(OverlapPolicy::RequiresPriority) => {
                    return Err(PlatformError::InvalidMemoryOverlap);
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::attributes::MemoryAttributes;
    use crate::platform::provenance::Provenance;

    fn p() -> Provenance {
        Provenance::synthetic(0, 0)
    }

    fn make_mem(base: u64, length: u64, kind: MemoryKind) -> MemoryRegionNode {
        MemoryRegionNode::new(base, length, kind, MemoryAttributes::empty(), p())
    }

    /// Exhaustive list of all MemoryKind variants for test coverage.
    const ALL_MEMORY_KINDS: [MemoryKind; 13] = [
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

    #[test]
    fn physical_interval_rejects_zero_and_overflow() {
        assert_eq!(
            PhysicalInterval::try_new(0x1000, 0),
            Err(PlatformError::EmptyInterval)
        );
        assert_eq!(
            PhysicalInterval::try_new(u64::MAX, 1),
            Err(PlatformError::AddressOverflow)
        );
        // valid near max
        let iv = PhysicalInterval::try_new(u64::MAX - 1, 1).unwrap();
        assert_eq!(iv.start(), u64::MAX - 1);
        assert_eq!(iv.end_exclusive(), u64::MAX);
        assert_eq!(iv.length(), 1);
    }

    #[test]
    fn classify_all_cases() {
        let a = PhysicalInterval::try_new(0x1000, 0x1000).unwrap(); // [0x1000, 0x2000)
        let b = PhysicalInterval::try_new(0x3000, 0x1000).unwrap(); // disjoint
        let c = PhysicalInterval::try_new(0x2000, 0x1000).unwrap(); // adjacent
        let d = PhysicalInterval::try_new(0x1000, 0x1000).unwrap(); // equal
        let e = PhysicalInterval::try_new(0x1800, 0x0400).unwrap(); // contained [0x1800,0x1c00)
        let f = PhysicalInterval::try_new(0x0800, 0x3000).unwrap(); // contains [0x0800,0x3800)
        let g = PhysicalInterval::try_new(0x1800, 0x1000).unwrap(); // partial [0x1800,0x2800)

        assert_eq!(classify(&a, &b), IntervalRelation::Disjoint);
        assert_eq!(classify(&a, &c), IntervalRelation::Adjacent);
        assert_eq!(classify(&a, &d), IntervalRelation::Equal);
        assert_eq!(classify(&a, &e), IntervalRelation::Contains);
        assert_eq!(classify(&a, &f), IntervalRelation::ContainedBy);
        assert_eq!(classify(&a, &g), IntervalRelation::PartialOverlap);

        // symmetry
        assert_eq!(classify(&b, &a), IntervalRelation::Disjoint);
        assert_eq!(classify(&e, &a), IntervalRelation::ContainedBy);
    }

    #[test]
    fn interval_classification_has_consistent_reverse_relation() {
        // For any pair the relation inverts coherently:
        // Disjoint <-> Disjoint, Adjacent <-> Adjacent, Equal <-> Equal
        // Contains <-> ContainedBy, PartialOverlap <-> PartialOverlap
        let pairs = [
            // (base_a, len_a, base_b, len_b, expected_ab, expected_ba)
            (
                0x1000u64,
                0x1000u64,
                0x3000u64,
                0x1000u64,
                IntervalRelation::Disjoint,
                IntervalRelation::Disjoint,
            ),
            (
                0x1000,
                0x1000,
                0x2000,
                0x1000,
                IntervalRelation::Adjacent,
                IntervalRelation::Adjacent,
            ),
            (
                0x1000,
                0x1000,
                0x1000,
                0x1000,
                IntervalRelation::Equal,
                IntervalRelation::Equal,
            ),
            (
                0x0800,
                0x3000,
                0x1000,
                0x1000,
                IntervalRelation::Contains,
                IntervalRelation::ContainedBy,
            ),
            (
                0x1000,
                0x1000,
                0x0800,
                0x3000,
                IntervalRelation::ContainedBy,
                IntervalRelation::Contains,
            ),
            (
                0x1000,
                0x1000,
                0x1800,
                0x1000,
                IntervalRelation::PartialOverlap,
                IntervalRelation::PartialOverlap,
            ),
        ];

        for (ba, la, bb, lb, exp_ab, exp_ba) in pairs {
            let ia = PhysicalInterval::try_new(ba, la).unwrap();
            let ib = PhysicalInterval::try_new(bb, lb).unwrap();
            let ea = ba + la;
            let eb = bb + lb;
            assert_eq!(
                classify(&ia, &ib),
                exp_ab,
                "ab for [{ba:#x}..{ea:#x}) vs [{bb:#x}..{eb:#x})"
            );
            assert_eq!(classify(&ib, &ia), exp_ba);
        }
    }

    #[test]
    fn adjacent_not_overlap() {
        let outer = make_mem(0x0000, 0x4000, MemoryKind::Usable);
        let inner = make_mem(0x4000, 0x1000, MemoryKind::KernelImage);
        let pol = memory_overlap_policy(&outer, &inner).unwrap();
        assert_eq!(pol, None);
    }

    #[test]
    fn containment_policy_exact_table() {
        // The 9 allowed pairs
        assert_eq!(
            containment_policy(MemoryKind::Usable, MemoryKind::KernelImage),
            OverlapPolicy::Allowed
        );
        assert_eq!(
            containment_policy(MemoryKind::Firmware, MemoryKind::AcpiReclaimable),
            OverlapPolicy::Allowed
        );
        assert_eq!(
            containment_policy(MemoryKind::Reserved, MemoryKind::AcpiReclaimable),
            OverlapPolicy::Allowed
        );
        assert_eq!(
            containment_policy(MemoryKind::Firmware, MemoryKind::AcpiNvs),
            OverlapPolicy::Allowed
        );
        assert_eq!(
            containment_policy(MemoryKind::Reserved, MemoryKind::AcpiNvs),
            OverlapPolicy::Allowed
        );
        assert_eq!(
            containment_policy(MemoryKind::Firmware, MemoryKind::BootServices),
            OverlapPolicy::Allowed
        );
        assert_eq!(
            containment_policy(MemoryKind::Usable, MemoryKind::BootServices),
            OverlapPolicy::Allowed
        );
        assert_eq!(
            containment_policy(MemoryKind::Firmware, MemoryKind::RuntimeServices),
            OverlapPolicy::Allowed
        );
        assert_eq!(
            containment_policy(MemoryKind::Usable, MemoryKind::RuntimeServices),
            OverlapPolicy::Allowed
        );

        // All others must be RequiresPriority (sampled)
        assert_eq!(
            containment_policy(MemoryKind::Usable, MemoryKind::Mmio),
            OverlapPolicy::RequiresPriority
        );
        assert_eq!(
            containment_policy(MemoryKind::Mmio, MemoryKind::Usable),
            OverlapPolicy::RequiresPriority
        );
        assert_eq!(
            containment_policy(MemoryKind::Reserved, MemoryKind::KernelImage),
            OverlapPolicy::RequiresPriority
        );
        assert_eq!(
            containment_policy(MemoryKind::Unknown, MemoryKind::Usable),
            OverlapPolicy::RequiresPriority
        );
    }

    #[test]
    fn exhaustive_containment_only_nine_allowed() {
        // Independent authority: the list of allowed pairs.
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

        for &outer in &ALL_MEMORY_KINDS {
            for &inner in &ALL_MEMORY_KINDS {
                let got = containment_policy(outer, inner);
                let is_allowed_pair = allowed.iter().any(|&(o, i)| o == outer && i == inner);
                if is_allowed_pair {
                    assert_eq!(
                        got,
                        OverlapPolicy::Allowed,
                        "expected Allowed for {:?} > {:?}",
                        outer,
                        inner
                    );
                } else {
                    assert_eq!(
                        got,
                        OverlapPolicy::RequiresPriority,
                        "expected RequiresPriority for {:?} > {:?}",
                        outer,
                        inner
                    );
                }
            }
        }
    }

    #[test]
    fn policy_disjoint_and_adjacent_none() {
        let r1 = make_mem(0x1000, 0x1000, MemoryKind::Usable);
        let r2 = make_mem(0x3000, 0x1000, MemoryKind::Reserved);
        assert_eq!(memory_overlap_policy(&r1, &r2).unwrap(), None);

        let adj = make_mem(0x2000, 0x1000, MemoryKind::Firmware);
        assert_eq!(memory_overlap_policy(&r1, &adj).unwrap(), None);
    }

    #[test]
    fn policy_partial_forbidden() {
        let r1 = make_mem(0x1000, 0x2000, MemoryKind::Usable);
        let r2 = make_mem(0x1800, 0x2000, MemoryKind::Mmio);
        let p = memory_overlap_policy(&r1, &r2).unwrap();
        assert_eq!(p, Some(OverlapPolicy::Forbidden));
    }

    #[test]
    fn policy_equal_requires_priority() {
        let r1 = make_mem(0x1000, 0x1000, MemoryKind::Usable);
        let r2 = make_mem(0x1000, 0x1000, MemoryKind::Reserved); // same span, different kind
        let p = memory_overlap_policy(&r1, &r2).unwrap();
        assert_eq!(p, Some(OverlapPolicy::RequiresPriority));
    }

    #[test]
    fn policy_allowed_containment_order_independent() {
        let outer = make_mem(0x0000, 0x8000, MemoryKind::Usable);
        let inner = make_mem(0x1000, 0x2000, MemoryKind::KernelImage);
        assert_eq!(
            memory_overlap_policy(&outer, &inner).unwrap(),
            Some(OverlapPolicy::Allowed)
        );
        assert_eq!(
            memory_overlap_policy(&inner, &outer).unwrap(),
            Some(OverlapPolicy::Allowed)
        );
    }

    #[test]
    fn policy_forbidden_containment_not_in_table() {
        // Mmio inside Usable: not allowed
        let outer = make_mem(0x0000, 0x8000, MemoryKind::Usable);
        let inner = make_mem(0x1000, 0x2000, MemoryKind::Mmio);
        let p = memory_overlap_policy(&outer, &inner).unwrap();
        assert_eq!(p, Some(OverlapPolicy::RequiresPriority));
    }
}
