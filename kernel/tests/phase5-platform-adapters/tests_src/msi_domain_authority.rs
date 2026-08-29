#![allow(clippy::err_expect)]
//! MSI domain semantic authority map contracts (P2-R9).

use crate::platform::adapters::{
    ARM_MSI_DOMAIN_ID_BASE, AdapterError, IommuPhysicalLocator, MsiDomainPhysicalLocator,
    MsiDomainSemanticAuthorityMap, MsiDomainSemanticDescriptor, PciConfigLayout,
    RISCV_MSI_DOMAIN_ID_BASE, SemanticSourceObjectMap, SemanticSourceObjectOrigin,
    X86_MSI_DOMAIN_ID_BASE, try_seed_source_object_map,
};
use crate::platform::FirmwareSource;

fn arm_its(base: u64) -> MsiDomainPhysicalLocator {
    MsiDomainPhysicalLocator::ArmGicIts {
        register_base: base,
    }
}

fn imsic(base: u64) -> MsiDomainPhysicalLocator {
    MsiDomainPhysicalLocator::RiscVImsic {
        register_base: base,
    }
}

fn x86_vtd(base: u64) -> MsiDomainPhysicalLocator {
    MsiDomainPhysicalLocator::X86InterruptRemapping {
        iommu: IommuPhysicalLocator::IntelVtd {
            segment: 0,
            register_base: base,
        },
    }
}

fn desc(locator: MsiDomainPhysicalLocator, domain_id: u32) -> MsiDomainSemanticDescriptor {
    MsiDomainSemanticDescriptor::try_new(locator, domain_id).expect("valid descriptor")
}

#[test]
fn empty_map() {
    let map = MsiDomainSemanticAuthorityMap::<4>::try_new().expect("empty");
    assert!(map.is_empty());
    assert_eq!(map.len(), 0);
    assert!(map.find_by_locator(arm_its(0x1000)).is_none());
    assert!(map.find_by_domain_id(ARM_MSI_DOMAIN_ID_BASE).is_none());
    assert_eq!(map.iter().count(), 0);
}

#[test]
fn arm_descriptor_insert_and_lookup() {
    let mut map = MsiDomainSemanticAuthorityMap::<4>::try_new().unwrap();
    let d = desc(arm_its(0xF000_0000), ARM_MSI_DOMAIN_ID_BASE + 7);
    map.try_insert(d).unwrap();
    assert_eq!(map.len(), 1);
    let found = map.find_by_locator(arm_its(0xF000_0000)).unwrap();
    assert_eq!(found.domain_id(), ARM_MSI_DOMAIN_ID_BASE + 7);
    assert_eq!(
        map.find_by_domain_id(ARM_MSI_DOMAIN_ID_BASE + 7)
            .unwrap()
            .locator(),
        arm_its(0xF000_0000)
    );
}

#[test]
fn riscv_descriptor() {
    let mut map = MsiDomainSemanticAuthorityMap::<2>::try_new().unwrap();
    let d = desc(imsic(0x2800_0000), RISCV_MSI_DOMAIN_ID_BASE);
    map.try_insert(d).unwrap();
    assert_eq!(
        map.find_by_locator(imsic(0x2800_0000)).unwrap().domain_id(),
        RISCV_MSI_DOMAIN_ID_BASE
    );
}

#[test]
fn x86_descriptor() {
    let mut map = MsiDomainSemanticAuthorityMap::<2>::try_new().unwrap();
    let d = desc(x86_vtd(0xFED9_0000), X86_MSI_DOMAIN_ID_BASE + 1);
    map.try_insert(d).unwrap();
    assert_eq!(
        map.find_by_domain_id(X86_MSI_DOMAIN_ID_BASE + 1)
            .unwrap()
            .locator(),
        x86_vtd(0xFED9_0000)
    );
}

#[test]
fn namespace_validation() {
    // Arm locator requires Arm namespace.
    assert!(matches!(
        MsiDomainSemanticDescriptor::try_new(arm_its(0x1000), X86_MSI_DOMAIN_ID_BASE),
        Err(AdapterError::InvalidMsiDomainSemanticDescriptor)
    ));
    // RISC-V locator rejects Arm id.
    assert!(matches!(
        MsiDomainSemanticDescriptor::try_new(imsic(0x1000), ARM_MSI_DOMAIN_ID_BASE),
        Err(AdapterError::InvalidMsiDomainSemanticDescriptor)
    ));
    // x86 locator rejects RISC-V id.
    assert!(matches!(
        MsiDomainSemanticDescriptor::try_new(x86_vtd(0x1000), RISCV_MSI_DOMAIN_ID_BASE),
        Err(AdapterError::InvalidMsiDomainSemanticDescriptor)
    ));
    // Boundary: last valid Arm id accepted.
    assert!(MsiDomainSemanticDescriptor::try_new(arm_its(0x1000), 0x22FF_FFFF).is_ok());
    // Boundary: first invalid past Arm range rejected.
    assert!(matches!(
        MsiDomainSemanticDescriptor::try_new(arm_its(0x1000), 0x2300_0000),
        Err(AdapterError::InvalidMsiDomainSemanticDescriptor)
    ));
}

#[test]
fn zero_base_rejected() {
    assert!(matches!(
        MsiDomainSemanticDescriptor::try_new(arm_its(0), ARM_MSI_DOMAIN_ID_BASE),
        Err(AdapterError::InvalidMsiDomainSemanticDescriptor)
    ));
    assert!(matches!(
        MsiDomainSemanticDescriptor::try_new(imsic(0), RISCV_MSI_DOMAIN_ID_BASE),
        Err(AdapterError::InvalidMsiDomainSemanticDescriptor)
    ));
    assert!(matches!(
        MsiDomainSemanticDescriptor::try_new(x86_vtd(0), X86_MSI_DOMAIN_ID_BASE),
        Err(AdapterError::InvalidMsiDomainSemanticDescriptor)
    ));
}

#[test]
fn duplicate_locator_rejected() {
    let mut map = MsiDomainSemanticAuthorityMap::<4>::try_new().unwrap();
    map.try_insert(desc(arm_its(0x1000), ARM_MSI_DOMAIN_ID_BASE))
        .unwrap();
    let err = map
        .try_insert(desc(arm_its(0x1000), ARM_MSI_DOMAIN_ID_BASE + 1))
        .unwrap_err();
    assert_eq!(
        err,
        AdapterError::DuplicateMsiDomainAuthorityLocator {
            locator: arm_its(0x1000)
        }
    );
}

#[test]
fn duplicate_domain_id_rejected() {
    let mut map = MsiDomainSemanticAuthorityMap::<4>::try_new().unwrap();
    map.try_insert(desc(arm_its(0x1000), ARM_MSI_DOMAIN_ID_BASE + 9))
        .unwrap();
    let err = map
        .try_insert(desc(arm_its(0x2000), ARM_MSI_DOMAIN_ID_BASE + 9))
        .unwrap_err();
    assert_eq!(
        err,
        AdapterError::DuplicateMsiDomainAuthorityId {
            domain_id: ARM_MSI_DOMAIN_ID_BASE + 9
        }
    );
}

#[test]
fn exact_capacity() {
    let mut map = MsiDomainSemanticAuthorityMap::<3>::try_new().unwrap();
    map.try_insert(desc(arm_its(0x1000), ARM_MSI_DOMAIN_ID_BASE))
        .unwrap();
    map.try_insert(desc(arm_its(0x2000), ARM_MSI_DOMAIN_ID_BASE + 1))
        .unwrap();
    map.try_insert(desc(arm_its(0x3000), ARM_MSI_DOMAIN_ID_BASE + 2))
        .unwrap();
    assert_eq!(map.len(), 3);
    let err = map
        .try_insert(desc(arm_its(0x4000), ARM_MSI_DOMAIN_ID_BASE + 3))
        .unwrap_err();
    assert_eq!(err, AdapterError::MsiDomainAuthorityCapacityExceeded);
    assert_eq!(map.len(), 3);
}

#[test]
fn capacity_exceeded() {
    let mut map = MsiDomainSemanticAuthorityMap::<1>::try_new().unwrap();
    map.try_insert(desc(arm_its(0x1000), ARM_MSI_DOMAIN_ID_BASE))
        .unwrap();
    assert!(matches!(
        map.try_insert(desc(arm_its(0x2000), ARM_MSI_DOMAIN_ID_BASE + 1)),
        Err(AdapterError::MsiDomainAuthorityCapacityExceeded)
    ));
}

#[test]
fn iterator_clone_and_fused() {
    let mut map = MsiDomainSemanticAuthorityMap::<4>::try_new().unwrap();
    map.try_insert(desc(arm_its(0x1000), ARM_MSI_DOMAIN_ID_BASE))
        .unwrap();
    map.try_insert(desc(arm_its(0x2000), ARM_MSI_DOMAIN_ID_BASE + 1))
        .unwrap();
    let mut it = map.iter();
    let mut it2 = it.clone();
    assert_eq!(it.next().unwrap().domain_id(), ARM_MSI_DOMAIN_ID_BASE);
    assert_eq!(it2.next().unwrap().domain_id(), ARM_MSI_DOMAIN_ID_BASE);
    assert_eq!(it.next().unwrap().domain_id(), ARM_MSI_DOMAIN_ID_BASE + 1);
    assert!(it.next().is_none());
    assert!(it.next().is_none()); // fused
}

#[test]
fn source_independent_arm_identity() {
    let a = arm_its(0x9000_0000);
    let b = arm_its(0x9000_0000);
    assert_eq!(a, b);
    let mut map = MsiDomainSemanticAuthorityMap::<2>::try_new().unwrap();
    map.try_insert(desc(a, ARM_MSI_DOMAIN_ID_BASE + 42))
        .unwrap();
    assert_eq!(
        map.find_by_locator(b).unwrap().domain_id(),
        ARM_MSI_DOMAIN_ID_BASE + 42
    );
}

#[test]
fn source_independent_x86_iommu_identity() {
    // Same Intel VT-d register base → same MSI remapping locator.
    let a = x86_vtd(0xFED9_0000);
    let b = MsiDomainPhysicalLocator::X86InterruptRemapping {
        iommu: IommuPhysicalLocator::IntelVtd {
            segment: 0,
            register_base: 0xFED9_0000,
        },
    };
    assert_eq!(a, b);
    // AMD-Vi with same base is a different locator.
    let amd = MsiDomainPhysicalLocator::X86InterruptRemapping {
        iommu: IommuPhysicalLocator::AmdVi {
            segment: 0,
            register_base: 0xFED9_0000,
        },
    };
    assert_ne!(a, amd);
}

#[test]
fn source_map_seed_preserves_ids() {
    let mut src = SemanticSourceObjectMap::<4>::try_new(FirmwareSource::PciEnumeration, 1).unwrap();
    let o1 = SemanticSourceObjectOrigin::PciHost {
        segment: 0,
        layout: PciConfigLayout::Ecam,
        bus_start: 0,
        bus_end: 0,
    };
    let o2 = SemanticSourceObjectOrigin::PciBus { segment: 0, bus: 0 };
    let id1 = src.intern(o1).unwrap();
    let id2 = src.intern(o2).unwrap();
    assert_eq!(id1.value(), 1);
    assert_eq!(id2.value(), 2);

    let dest = try_seed_source_object_map::<4, 8>(&src).unwrap();
    assert_eq!(dest.len(), 2);
    assert_eq!(dest.source(), FirmwareSource::PciEnumeration);
    assert_eq!(dest.source_instance(), 1);
    assert_eq!(dest.find_by_origin(o1).unwrap().id().value(), 1);
    assert_eq!(dest.find_by_origin(o2).unwrap().id().value(), 2);
}

#[test]
fn source_map_seed_capacity_failure() {
    let mut src = SemanticSourceObjectMap::<4>::try_new(FirmwareSource::PciEnumeration, 0).unwrap();
    src.intern(SemanticSourceObjectOrigin::PciBus { segment: 0, bus: 0 })
        .unwrap();
    src.intern(SemanticSourceObjectOrigin::PciBus { segment: 0, bus: 1 })
        .unwrap();
    let err = match try_seed_source_object_map::<4, 1>(&src) {
        Ok(_) => panic!("expected seed capacity exceeded"),
        Err(e) => e,
    };
    assert_eq!(err, AdapterError::SemanticSourceObjectSeedCapacityExceeded);
}
