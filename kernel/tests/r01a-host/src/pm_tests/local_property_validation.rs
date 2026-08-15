//! Integration tests for P1-R2D local property validation (additional).
//!
//! Covers:
//! - DeviceLocator::Mmio interval validation (via builder)
//! - TimerSourceNode frequency_hz
//! - IommuUnitNode widths and page_size_mask
//! - Relation flags (local validation + precedence + atomicity)
//!
//! These are builder-mediated (happy + error) paths. Autonomy tests
//! (bypassing via insert_*) live in src/validation.rs.

use crate::platform::attributes::{
    BusClass, DeviceCapabilities, DeviceClass, DeviceLocator, MemoryAttributes, MemoryKind,
};
use crate::platform::builder::PlatformGraphBuilder;
use crate::platform::error::PlatformError;
use crate::platform::node::{DeviceNode, IommuUnitNode, PlatformNode, TimerSourceNode};
use crate::platform::provenance::Provenance;
use crate::platform::relation::{Relation, RelationKind};
use crate::platform::GraphId;

/// Minimal provenance.
fn p() -> Provenance {
    Provenance::synthetic(0, 0)
}

fn builder() -> PlatformGraphBuilder<16, 32> {
    PlatformGraphBuilder::try_new(GraphId::new(0xD0C)).unwrap()
}

// -----------------------------------------------------------------------------
// 13. MMIO locator tests (via builder)
// -----------------------------------------------------------------------------

#[test]
fn mmio_locator_zero_length_rejected() {
    let mut b = builder();
    let dev = PlatformNode::Device(DeviceNode::new(
        DeviceClass::Platform,
        DeviceLocator::Mmio {
            base: 0x1000,
            length: 0,
        },
        DeviceCapabilities::from_bits(0),
        p(),
    ));
    let err = b.add_node(dev).unwrap_err();
    assert_eq!(err, PlatformError::EmptyInterval);
}

#[test]
fn mmio_locator_overflow_rejected() {
    let mut b = builder();
    let dev = PlatformNode::Device(DeviceNode::new(
        DeviceClass::Platform,
        DeviceLocator::Mmio {
            base: u64::MAX,
            length: 1,
        },
        DeviceCapabilities::from_bits(0),
        p(),
    ));
    let err = b.add_node(dev).unwrap_err();
    assert_eq!(err, PlatformError::AddressOverflow);
}

#[test]
fn mmio_locator_max_valid_accepted() {
    let mut b = builder();
    let dev = PlatformNode::Device(DeviceNode::new(
        DeviceClass::Platform,
        DeviceLocator::Mmio {
            base: u64::MAX - 1,
            length: 1,
        },
        DeviceCapabilities::from_bits(0),
        p(),
    ));
    let id = b.add_node(dev).unwrap();
    assert!(b.finalize().is_ok());
    // id is valid
    let _ = id;
}

#[test]
fn mmio_locator_high_address_above_4g_accepted() {
    let mut b = builder();
    let dev = PlatformNode::Device(DeviceNode::new(
        DeviceClass::Platform,
        DeviceLocator::Mmio {
            base: 0x1_0000_0000u64, // > 4 GiB
            length: 0x1000,
        },
        DeviceCapabilities::from_bits(0),
        p(),
    ));
    let _ = b.add_node(dev).unwrap();
    assert!(b.finalize().is_ok());
}

#[test]
fn mmio_locator_unaligned_accepted_no_4k_requirement() {
    let mut b = builder();
    let dev = PlatformNode::Device(DeviceNode::new(
        DeviceClass::Platform,
        DeviceLocator::Mmio { base: 3, length: 7 },
        DeviceCapabilities::from_bits(0),
        p(),
    ));
    let _ = b.add_node(dev).unwrap();
    assert!(b.finalize().is_ok());
}

// -----------------------------------------------------------------------------
// 14. Timer tests (via builder)
// -----------------------------------------------------------------------------

#[test]
fn timer_frequency_none_accepted() {
    let mut b = builder();
    let t = PlatformNode::Timer(TimerSourceNode {
        timer_id: 1,
        scope: 0,
        frequency_hz: None,
        monotonic: true,
        periodic: true,
        per_cpu: false,
        provenance: p(),
    });
    let _ = b.add_node(t).unwrap();
    assert!(b.finalize().is_ok());
}

#[test]
fn timer_frequency_some_positive_accepted() {
    let mut b = builder();
    let t = PlatformNode::Timer(TimerSourceNode {
        timer_id: 2,
        scope: 0,
        frequency_hz: Some(1),
        monotonic: false,
        periodic: false,
        per_cpu: false,
        provenance: p(),
    });
    let _ = b.add_node(t).unwrap();

    let t2 = PlatformNode::Timer(TimerSourceNode {
        timer_id: 3,
        scope: 5,
        frequency_hz: Some(1_000_000),
        monotonic: true,
        periodic: true,
        per_cpu: true,
        provenance: p(),
    });
    let _ = b.add_node(t2).unwrap();
    assert!(b.finalize().is_ok());
}

#[test]
fn timer_frequency_zero_rejected() {
    let mut b = builder();
    let t = PlatformNode::Timer(TimerSourceNode {
        timer_id: 4,
        scope: 0,
        frequency_hz: Some(0),
        monotonic: true,
        periodic: false,
        per_cpu: false,
        provenance: p(),
    });
    let err = b.add_node(t).unwrap_err();
    assert_eq!(err, PlatformError::InvalidProperty);
}

#[test]
fn timer_unusual_flag_combo_still_valid() {
    // monotonic=false, periodic=false, per_cpu=true, scope=0 must be accepted.
    // Proves no invented cross-property rules in P1.
    let mut b = builder();
    let t = PlatformNode::Timer(TimerSourceNode {
        timer_id: 99,
        scope: 0,
        frequency_hz: Some(1234),
        monotonic: false,
        periodic: false,
        per_cpu: true,
        provenance: p(),
    });
    let _ = b.add_node(t).unwrap();
    assert!(b.finalize().is_ok());
}

// -----------------------------------------------------------------------------
// 15. IOMMU tests (via builder)
// -----------------------------------------------------------------------------

#[test]
fn iommu_widths_min_and_max_accepted() {
    let mut b = builder();
    let i1 = PlatformNode::Iommu(IommuUnitNode {
        unit_id: 1,
        input_address_width: 1,
        output_address_width: 1,
        coherency: false,
        interrupt_remapping: false,
        page_size_mask: 1u32 << 12,
        provenance: p(),
    });
    let _ = b.add_node(i1).unwrap();

    let i2 = PlatformNode::Iommu(IommuUnitNode {
        unit_id: 2,
        input_address_width: 64,
        output_address_width: 64,
        coherency: true,
        interrupt_remapping: true,
        page_size_mask: 1u32 << 12,
        provenance: p(),
    });
    let _ = b.add_node(i2).unwrap();
    assert!(b.finalize().is_ok());
}

#[test]
fn iommu_input_width_zero_and_65_rejected() {
    let mut b = builder();
    let bad0 = PlatformNode::Iommu(IommuUnitNode {
        unit_id: 10,
        input_address_width: 0,
        output_address_width: 48,
        coherency: true,
        interrupt_remapping: false,
        page_size_mask: 1u32 << 12,
        provenance: p(),
    });
    assert_eq!(
        b.add_node(bad0).unwrap_err(),
        PlatformError::InvalidProperty
    );

    let mut b2 = builder();
    let bad65 = PlatformNode::Iommu(IommuUnitNode {
        unit_id: 11,
        input_address_width: 65,
        output_address_width: 48,
        coherency: true,
        interrupt_remapping: false,
        page_size_mask: 1u32 << 12,
        provenance: p(),
    });
    assert_eq!(
        b2.add_node(bad65).unwrap_err(),
        PlatformError::InvalidProperty
    );
}

#[test]
fn iommu_output_width_zero_and_65_rejected() {
    let mut b = builder();
    let bad = PlatformNode::Iommu(IommuUnitNode {
        unit_id: 12,
        input_address_width: 48,
        output_address_width: 0,
        coherency: true,
        interrupt_remapping: false,
        page_size_mask: 1u32 << 12,
        provenance: p(),
    });
    assert_eq!(b.add_node(bad).unwrap_err(), PlatformError::InvalidProperty);

    let mut b2 = builder();
    let bad2 = PlatformNode::Iommu(IommuUnitNode {
        unit_id: 13,
        input_address_width: 48,
        output_address_width: 65,
        coherency: true,
        interrupt_remapping: false,
        page_size_mask: 1u32 << 12,
        provenance: p(),
    });
    assert_eq!(
        b2.add_node(bad2).unwrap_err(),
        PlatformError::InvalidProperty
    );
}

#[test]
fn iommu_page_size_mask_zero_rejected_even_with_valid_widths() {
    let mut b = builder();
    let bad = PlatformNode::Iommu(IommuUnitNode {
        unit_id: 20,
        input_address_width: 48,
        output_address_width: 48,
        coherency: true,
        interrupt_remapping: true,
        page_size_mask: 0,
        provenance: p(),
    });
    assert_eq!(b.add_node(bad).unwrap_err(), PlatformError::InvalidBitmask);
}

#[test]
fn iommu_various_nonzero_masks_accepted() {
    for mask in [1u32 << 12, 1u32 << 21, 1u32 << 31, 0xFFFF_FFFFu32] {
        let mut b = builder();
        let i = PlatformNode::Iommu(IommuUnitNode {
            unit_id: 30,
            input_address_width: 48,
            output_address_width: 48,
            coherency: false,
            interrupt_remapping: false,
            page_size_mask: mask,
            provenance: p(),
        });
        let _ = b.add_node(i).unwrap();
        assert!(b.finalize().is_ok(), "mask {:#x} should be valid", mask);
    }
}

#[test]
fn iommu_precedence_width_error_before_mask() {
    // input=0 + mask=0 must yield InvalidProperty (widths checked first)
    let mut b = builder();
    let bad = PlatformNode::Iommu(IommuUnitNode {
        unit_id: 40,
        input_address_width: 0,
        output_address_width: 0,
        coherency: false,
        interrupt_remapping: false,
        page_size_mask: 0,
        provenance: p(),
    });
    assert_eq!(b.add_node(bad).unwrap_err(), PlatformError::InvalidProperty);

    // valid widths + mask=0 -> InvalidBitmask
    let mut b2 = builder();
    let bad2 = PlatformNode::Iommu(IommuUnitNode {
        unit_id: 41,
        input_address_width: 48,
        output_address_width: 48,
        coherency: false,
        interrupt_remapping: false,
        page_size_mask: 0,
        provenance: p(),
    });
    assert_eq!(
        b2.add_node(bad2).unwrap_err(),
        PlatformError::InvalidBitmask
    );
}

// -----------------------------------------------------------------------------
// 16. Relation flags tests (via builder)
// -----------------------------------------------------------------------------

fn make_dev_bus_pair() -> (PlatformNode, PlatformNode) {
    (
        PlatformNode::Device(DeviceNode::new(
            DeviceClass::Network,
            DeviceLocator::Virtual {
                transport: 1,
                identifier: 1,
            },
            DeviceCapabilities::from_bits(0),
            p(),
        )),
        PlatformNode::Bus(crate::platform::node::BusNode {
            bus_id: 1,
            class: BusClass::Pci,
            addressing_domain: 0,
            hotplug_capable: false,
            dma_capable: false,
            provenance: p(),
        }),
    )
}

#[test]
fn relation_flags_zero_accepted() {
    let mut b = builder();
    let (dev, bus) = make_dev_bus_pair();
    let d = b.add_node(dev).unwrap();
    let bus_id = b.add_node(bus).unwrap();

    let r = Relation::new(RelationKind::AttachedToBus, d, bus_id);
    assert_eq!(r.flags, 0);
    assert!(b.add_relation(r).is_ok());
    let g = b.finalize().unwrap();
    assert_eq!(g.relation_count(), 1);
}

#[test]
fn relation_flags_nonzero_rejected() {
    let mut b = builder();
    let (dev, bus) = make_dev_bus_pair();
    let d = b.add_node(dev).unwrap();
    let bus_id = b.add_node(bus).unwrap();

    // Use struct literal for nonzero flags (with_flags removed)
    let bad = Relation {
        kind: RelationKind::AttachedToBus,
        source: d,
        target: bus_id,
        flags: 1,
    };
    assert_eq!(
        b.add_relation(bad).unwrap_err(),
        PlatformError::InvalidBitmask
    );
    assert_eq!(b.relation_count(), 0);
}

#[test]
fn relation_flags_all_bits_rejected() {
    let mut b = builder();
    let (dev, bus) = make_dev_bus_pair();
    let d = b.add_node(dev).unwrap();
    let bus_id = b.add_node(bus).unwrap();

    let bad = Relation {
        kind: RelationKind::AttachedToBus,
        source: d,
        target: bus_id,
        flags: u16::MAX,
    };
    assert_eq!(
        b.add_relation(bad).unwrap_err(),
        PlatformError::InvalidBitmask
    );
}

#[test]
fn relation_flags_reject_is_atomic() {
    let mut b = builder();
    let (dev, bus) = make_dev_bus_pair();
    let d = b.add_node(dev).unwrap();
    let bus_id = b.add_node(bus).unwrap();

    let before = b.relation_count();

    let bad = Relation {
        kind: RelationKind::AttachedToBus,
        source: d,
        target: bus_id,
        flags: 0x0001,
    };
    assert!(b.add_relation(bad).is_err());
    assert_eq!(b.relation_count(), before);

    // Now add the valid one
    let good = Relation::new(RelationKind::AttachedToBus, d, bus_id);
    assert!(b.add_relation(good).is_ok());
    assert_eq!(b.relation_count(), before + 1);

    let g = b.finalize().unwrap();
    assert_eq!(g.relation_count(), 1);
    // published relation must have flags == 0
    let rel = g.iter_relations().next().unwrap();
    assert_eq!(rel.flags, 0);
}

#[test]
fn relation_flags_precedence_foreign_before_bitmask() {
    let mut b = builder();
    let (dev, _bus) = make_dev_bus_pair();
    let d = b.add_node(dev).unwrap();

    // Obtain a truly foreign NodeId from a separate builder (different GraphId)
    let other_graph = GraphId::new(0xBEEF);
    let mut other: PlatformGraphBuilder<4, 4> = PlatformGraphBuilder::try_new(other_graph).unwrap();
    let other_dev = PlatformNode::Device(DeviceNode::new(
        DeviceClass::Platform,
        DeviceLocator::Virtual {
            transport: 9,
            identifier: 99,
        },
        DeviceCapabilities::from_bits(0),
        p(),
    ));
    let foreign_id = other.add_node(other_dev).unwrap();

    let bad = Relation {
        kind: RelationKind::AttachedToBus,
        source: d,
        target: foreign_id,
        flags: 1,
    };
    // Must be Foreign (endpoint check before flags)
    assert_eq!(
        b.add_relation(bad).unwrap_err(),
        PlatformError::ForeignNodeId
    );
}

#[test]
fn relation_flags_precedence_self_before_bitmask() {
    let mut b = builder();
    let (dev, _bus) = make_dev_bus_pair();
    let d = b.add_node(dev).unwrap();

    let bad = Relation {
        kind: RelationKind::AliasOf,
        source: d,
        target: d,
        flags: 1,
    };
    assert_eq!(
        b.add_relation(bad).unwrap_err(),
        PlatformError::SelfRelationForbidden
    );
}

#[test]
fn relation_flags_precedence_incompatible_before_bitmask() {
    let mut b = builder();
    let (_dev, bus) = make_dev_bus_pair();
    let bus_id = b.add_node(bus).unwrap();

    // Use incompatible kind pair (Memory -> Bus via AttachedToBus is rejected by the relation matrix).
    // Precedence: IncompatibleRelation is reported before flags validation.
    let mem = PlatformNode::MemoryRegion(crate::platform::node::MemoryRegionNode::new(
        0x1000,
        0x1000,
        MemoryKind::Usable,
        MemoryAttributes::empty(),
        p(),
    ));
    let m = b.add_node(mem).unwrap();

    let bad = Relation {
        kind: RelationKind::AttachedToBus,
        source: m,
        target: bus_id,
        flags: 1,
    };
    assert_eq!(
        b.add_relation(bad).unwrap_err(),
        PlatformError::IncompatibleRelation
    );
}

#[test]
fn relation_flags_compatible_relation_with_bad_flags_yields_invalid_bitmask() {
    let mut b = builder();
    let (dev, bus) = make_dev_bus_pair();
    let d = b.add_node(dev).unwrap();
    let bus_id = b.add_node(bus).unwrap();

    // Compatible endpoints + nonzero flags -> InvalidBitmask (flags checked last)
    let bad = Relation {
        kind: RelationKind::AttachedToBus,
        source: d,
        target: bus_id,
        flags: 1,
    };
    assert_eq!(
        b.add_relation(bad).unwrap_err(),
        PlatformError::InvalidBitmask
    );
}

// -----------------------------------------------------------------------------
// Atomicity: each invalid local node is rejected with count unchanged and
// builder remains usable for subsequent valid nodes (P1-R2D).
// -----------------------------------------------------------------------------

#[test]
fn atomicity_mmio_overflow_rejected_builder_usable() {
    let mut b = builder();
    let before = b.node_count();

    let bad = PlatformNode::Device(DeviceNode::new(
        DeviceClass::Platform,
        DeviceLocator::Mmio {
            base: u64::MAX,
            length: 1,
        },
        DeviceCapabilities::from_bits(0),
        p(),
    ));
    let err = b.add_node(bad).unwrap_err();
    assert_eq!(err, PlatformError::AddressOverflow);
    assert_eq!(
        b.node_count(),
        before,
        "node count must be unchanged on error"
    );

    // builder still usable
    let good = PlatformNode::Device(DeviceNode::new(
        DeviceClass::Platform,
        DeviceLocator::Mmio {
            base: 0xF000_0000,
            length: 0x1000,
        },
        DeviceCapabilities::from_bits(0),
        p(),
    ));
    let _id = b.add_node(good).unwrap();
    let g = b.finalize().unwrap();
    assert_eq!(g.node_count(), 1);
    // ensure only the good node exists (no trace of bad)
}

#[test]
fn atomicity_timer_zero_rejected_builder_usable() {
    let mut b = builder();
    let before = b.node_count();

    let bad = PlatformNode::Timer(TimerSourceNode {
        timer_id: 99,
        scope: 0,
        frequency_hz: Some(0),
        monotonic: true,
        periodic: true,
        per_cpu: false,
        provenance: p(),
    });
    let err = b.add_node(bad).unwrap_err();
    assert_eq!(err, PlatformError::InvalidProperty);
    assert_eq!(b.node_count(), before);

    let good = PlatformNode::Timer(TimerSourceNode {
        timer_id: 1,
        scope: 0,
        frequency_hz: Some(1000),
        monotonic: true,
        periodic: false,
        per_cpu: false,
        provenance: p(),
    });
    let _ = b.add_node(good).unwrap();
    let g = b.finalize().unwrap();
    assert_eq!(g.node_count(), 1);
}

#[test]
fn atomicity_iommu_invalid_width_rejected_builder_usable() {
    let mut b = builder();
    let before = b.node_count();

    let bad = PlatformNode::Iommu(IommuUnitNode {
        unit_id: 7,
        input_address_width: 65,
        output_address_width: 48,
        coherency: false,
        interrupt_remapping: false,
        page_size_mask: 1u32 << 12,
        provenance: p(),
    });
    let err = b.add_node(bad).unwrap_err();
    assert_eq!(err, PlatformError::InvalidProperty);
    assert_eq!(b.node_count(), before);

    let good = PlatformNode::Iommu(IommuUnitNode {
        unit_id: 1,
        input_address_width: 48,
        output_address_width: 48,
        coherency: true,
        interrupt_remapping: false,
        page_size_mask: 1u32 << 12,
        provenance: p(),
    });
    let _ = b.add_node(good).unwrap();
    let g = b.finalize().unwrap();
    assert_eq!(g.node_count(), 1);
}

#[test]
fn atomicity_iommu_zero_page_mask_rejected_builder_usable() {
    let mut b = builder();
    let before = b.node_count();

    let bad = PlatformNode::Iommu(IommuUnitNode {
        unit_id: 8,
        input_address_width: 48,
        output_address_width: 48,
        coherency: false,
        interrupt_remapping: false,
        page_size_mask: 0,
        provenance: p(),
    });
    let err = b.add_node(bad).unwrap_err();
    assert_eq!(err, PlatformError::InvalidBitmask);
    assert_eq!(b.node_count(), before);

    let good = PlatformNode::Iommu(IommuUnitNode {
        unit_id: 2,
        input_address_width: 48,
        output_address_width: 48,
        coherency: false,
        interrupt_remapping: false,
        page_size_mask: 0xFFFF_F000,
        provenance: p(),
    });
    let _ = b.add_node(good).unwrap();
    let g = b.finalize().unwrap();
    assert_eq!(g.node_count(), 1);
}
