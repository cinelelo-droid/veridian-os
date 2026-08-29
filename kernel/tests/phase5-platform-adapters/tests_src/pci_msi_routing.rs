#![allow(clippy::err_expect)]
//! Common PCI MSI routing contracts (P2-R9C).

use crate::platform::adapters::{
    ARM_MSI_DOMAIN_ID_BASE, AdapterError, MsiDomainPhysicalLocator, MsiDomainSemanticAuthorityMap,
    MsiDomainSemanticDescriptor, PciMsiRoutingMode, PciMsiSemanticReport, X86_MSI_DOMAIN_ID_BASE,
    try_seed_source_object_map,
};
use crate::platform::adapters::{
    PciConfigLayout, SemanticSourceObjectMap, SemanticSourceObjectOrigin,
};
use crate::platform::FirmwareSource;

#[test]
fn disabled_mode_is_explicit() {
    // Mode has no Default — callers must choose.
    let m = PciMsiRoutingMode::Disabled;
    assert_eq!(m, PciMsiRoutingMode::Disabled);
    let _ = PciMsiRoutingMode::Foundational;
}

#[test]
fn report_default_is_zero() {
    let r = PciMsiSemanticReport::default();
    assert_eq!(r.pci_devices_considered, 0);
    assert_eq!(r.devices_routed, 0);
    assert_eq!(r.served_by_relations_emitted, 0);
    assert_eq!(r.conflicting_routes, 0);
}

#[test]
fn source_map_seed_capacity_and_preserve() {
    let mut src = SemanticSourceObjectMap::<4>::try_new(FirmwareSource::PciEnumeration, 2).unwrap();
    let o1 = SemanticSourceObjectOrigin::PciBus { segment: 0, bus: 0 };
    let o2 = SemanticSourceObjectOrigin::PciHost {
        segment: 0,
        layout: PciConfigLayout::Ecam,
        bus_start: 0,
        bus_end: 0,
    };
    assert_eq!(src.intern(o1).unwrap().value(), 1);
    assert_eq!(src.intern(o2).unwrap().value(), 2);
    let dest = try_seed_source_object_map::<4, 8>(&src).unwrap();
    assert_eq!(dest.len(), 2);
    assert_eq!(dest.find_by_origin(o1).unwrap().id().value(), 1);
    let err = match try_seed_source_object_map::<4, 1>(&src) {
        Ok(_) => panic!("expected capacity"),
        Err(e) => e,
    };
    assert_eq!(err, AdapterError::SemanticSourceObjectSeedCapacityExceeded);
}

#[test]
fn authority_namespaces_and_duplicates() {
    let mut m = MsiDomainSemanticAuthorityMap::<2>::try_new().unwrap();
    m.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::ArmGicIts {
                register_base: 0x1000,
            },
            ARM_MSI_DOMAIN_ID_BASE,
        )
        .unwrap(),
    )
    .unwrap();
    let err = m
        .try_insert(
            MsiDomainSemanticDescriptor::try_new(
                MsiDomainPhysicalLocator::ArmGicIts {
                    register_base: 0x2000,
                },
                ARM_MSI_DOMAIN_ID_BASE,
            )
            .unwrap(),
        )
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::DuplicateMsiDomainAuthorityId { .. }
    ));
    assert!(matches!(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::X86InterruptRemapping {
                iommu: crate::platform::adapters::IommuPhysicalLocator::IntelVtd {
                    segment: 0,
                    register_base: 0xFED9_0000,
                },
            },
            ARM_MSI_DOMAIN_ID_BASE,
        ),
        Err(AdapterError::InvalidMsiDomainSemanticDescriptor)
    ));
    let _ = X86_MSI_DOMAIN_ID_BASE;
}

#[test]
fn report_r9d_counters_default_zero() {
    let r = PciMsiSemanticReport::default();
    assert_eq!(r.route_assignments_staged, 0);
    assert_eq!(r.route_evidence_candidates_staged, 0);
    assert_eq!(r.route_evidence_relations_emitted, 0);
    assert_eq!(r.route_evidence_relations_reused, 0);
}

#[test]
fn arm_namespace_accepts_arm_base() {
    let d = MsiDomainSemanticDescriptor::try_new(
        MsiDomainPhysicalLocator::ArmGicIts {
            register_base: 0x1000,
        },
        ARM_MSI_DOMAIN_ID_BASE + 9,
    )
    .unwrap();
    assert_eq!(d.domain_id(), ARM_MSI_DOMAIN_ID_BASE + 9);
}

#[test]
fn x86_namespace_accepts_x86_base() {
    let d = MsiDomainSemanticDescriptor::try_new(
        MsiDomainPhysicalLocator::X86InterruptRemapping {
            iommu: crate::platform::adapters::IommuPhysicalLocator::IntelVtd {
                segment: 0,
                register_base: 0xFED9_0000,
            },
        },
        X86_MSI_DOMAIN_ID_BASE + 3,
    )
    .unwrap();
    assert_eq!(d.domain_id(), X86_MSI_DOMAIN_ID_BASE + 3);
}

#[test]
fn riscv_namespace_accepts_riscv_base() {
    let d = MsiDomainSemanticDescriptor::try_new(
        MsiDomainPhysicalLocator::RiscVImsic {
            register_base: 0x2800_0000,
        },
        crate::platform::adapters::RISCV_MSI_DOMAIN_ID_BASE + 1,
    )
    .unwrap();
    assert_eq!(
        d.domain_id(),
        crate::platform::adapters::RISCV_MSI_DOMAIN_ID_BASE + 1
    );
}

#[test]
fn zero_register_base_rejected() {
    assert!(matches!(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::ArmGicIts { register_base: 0 },
            ARM_MSI_DOMAIN_ID_BASE + 1,
        ),
        Err(AdapterError::InvalidMsiDomainSemanticDescriptor)
    ));
}

#[test]
fn authority_map_capacity_exceeded() {
    let mut m = MsiDomainSemanticAuthorityMap::<1>::try_new().unwrap();
    m.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::ArmGicIts {
                register_base: 0x1000,
            },
            ARM_MSI_DOMAIN_ID_BASE,
        )
        .unwrap(),
    )
    .unwrap();
    let err = m
        .try_insert(
            MsiDomainSemanticDescriptor::try_new(
                MsiDomainPhysicalLocator::ArmGicIts {
                    register_base: 0x2000,
                },
                ARM_MSI_DOMAIN_ID_BASE + 1,
            )
            .unwrap(),
        )
        .unwrap_err();
    assert!(matches!(
        err,
        AdapterError::MsiDomainAuthorityCapacityExceeded
    ));
}

#[test]
fn seed_empty_source_map() {
    let src = SemanticSourceObjectMap::<4>::try_new(FirmwareSource::Acpi, 1).unwrap();
    let dest = try_seed_source_object_map::<4, 4>(&src).unwrap();
    assert_eq!(dest.len(), 0);
}

#[test]
fn seed_preserves_instance() {
    let mut src = SemanticSourceObjectMap::<4>::try_new(FirmwareSource::DeviceTree, 7).unwrap();
    let o = SemanticSourceObjectOrigin::PciBus { segment: 1, bus: 2 };
    src.intern(o).unwrap();
    let dest = try_seed_source_object_map::<4, 4>(&src).unwrap();
    assert_eq!(dest.source_instance(), 7);
    assert_eq!(dest.source(), FirmwareSource::DeviceTree);
}

#[test]
fn find_by_locator_roundtrip() {
    let mut m = MsiDomainSemanticAuthorityMap::<4>::try_new().unwrap();
    let loc = MsiDomainPhysicalLocator::ArmGicIts {
        register_base: 0xABC0_0000,
    };
    m.try_insert(MsiDomainSemanticDescriptor::try_new(loc, ARM_MSI_DOMAIN_ID_BASE + 4).unwrap())
        .unwrap();
    assert_eq!(
        m.find_by_locator(loc).unwrap().domain_id(),
        ARM_MSI_DOMAIN_ID_BASE + 4
    );
}

#[test]
fn find_by_domain_id_roundtrip() {
    let mut m = MsiDomainSemanticAuthorityMap::<4>::try_new().unwrap();
    let id = ARM_MSI_DOMAIN_ID_BASE + 11;
    m.try_insert(
        MsiDomainSemanticDescriptor::try_new(
            MsiDomainPhysicalLocator::ArmGicIts {
                register_base: 0x1111,
            },
            id,
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(m.find_by_domain_id(id).unwrap().domain_id(), id);
}

#[test]
fn locator_register_base_x86_uses_iommu() {
    let loc = MsiDomainPhysicalLocator::X86InterruptRemapping {
        iommu: crate::platform::adapters::IommuPhysicalLocator::AmdVi {
            segment: 0,
            register_base: 0xFEE0_0000,
        },
    };
    assert_eq!(loc.register_base(), 0xFEE0_0000);
}
