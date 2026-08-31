#![allow(clippy::err_expect)]
//! IOMMU semantic authority map contracts (P2-R6).

use crate::platform::adapters::{
    AdapterError, IommuPhysicalLocator, IommuSemanticAuthorityMap, IommuSemanticDescriptor,
};

fn smmu(base: u64) -> IommuPhysicalLocator {
    IommuPhysicalLocator::ArmSmmuV3 {
        register_base: base,
    }
}

fn desc(locator: IommuPhysicalLocator, unit_id: u32) -> IommuSemanticDescriptor {
    IommuSemanticDescriptor::try_new(locator, unit_id, 48, 48, true, false, 1 << 12)
        .expect("valid descriptor")
}

#[test]
fn empty_map() {
    let map = IommuSemanticAuthorityMap::<4>::try_new().expect("empty");
    assert!(map.is_empty());
    assert_eq!(map.len(), 0);
    assert!(map.find_by_locator(smmu(0x1000)).is_none());
    assert!(map.find_by_unit_id(1).is_none());
    assert_eq!(map.iter().count(), 0);
}

#[test]
fn first_insertion_and_lookup() {
    let mut map = IommuSemanticAuthorityMap::<4>::try_new().unwrap();
    let d = desc(smmu(0xF000_0000), 7);
    map.try_insert(d).unwrap();
    assert_eq!(map.len(), 1);
    assert!(!map.is_empty());
    let found = map.find_by_locator(smmu(0xF000_0000)).unwrap();
    assert_eq!(found.unit_id(), 7);
    assert_eq!(map.find_by_unit_id(7).unwrap().locator(), smmu(0xF000_0000));
}

#[test]
fn dense_storage_and_exact_capacity() {
    let mut map = IommuSemanticAuthorityMap::<3>::try_new().unwrap();
    map.try_insert(desc(smmu(0x1000), 1)).unwrap();
    map.try_insert(desc(smmu(0x2000), 2)).unwrap();
    map.try_insert(desc(smmu(0x3000), 3)).unwrap();
    assert_eq!(map.len(), 3);
    let err = map.try_insert(desc(smmu(0x4000), 4)).unwrap_err();
    assert_eq!(err, AdapterError::IommuAuthorityCapacityExceeded);
    assert_eq!(map.len(), 3);
}

#[test]
fn locator_duplicate_rejected() {
    let mut map = IommuSemanticAuthorityMap::<4>::try_new().unwrap();
    map.try_insert(desc(smmu(0x1000), 1)).unwrap();
    let err = map.try_insert(desc(smmu(0x1000), 2)).unwrap_err();
    assert_eq!(
        err,
        AdapterError::DuplicateIommuAuthorityLocator {
            locator: smmu(0x1000)
        }
    );
}

#[test]
fn unit_id_duplicate_rejected() {
    let mut map = IommuSemanticAuthorityMap::<4>::try_new().unwrap();
    map.try_insert(desc(smmu(0x1000), 9)).unwrap();
    let err = map.try_insert(desc(smmu(0x2000), 9)).unwrap_err();
    assert_eq!(
        err,
        AdapterError::DuplicateIommuAuthorityUnitId { unit_id: 9 }
    );
}

#[test]
fn invalid_descriptor_fields() {
    assert!(matches!(
        IommuSemanticDescriptor::try_new(smmu(0), 1, 48, 48, true, false, 1 << 12),
        Err(AdapterError::InvalidIommuSemanticDescriptor)
    ));
    assert!(matches!(
        IommuSemanticDescriptor::try_new(smmu(0x1000), 1, 0, 48, true, false, 1 << 12),
        Err(AdapterError::InvalidIommuSemanticDescriptor)
    ));
    assert!(matches!(
        IommuSemanticDescriptor::try_new(smmu(0x1000), 1, 48, 65, true, false, 1 << 12),
        Err(AdapterError::InvalidIommuSemanticDescriptor)
    ));
    assert!(matches!(
        IommuSemanticDescriptor::try_new(smmu(0x1000), 1, 48, 48, true, false, 0),
        Err(AdapterError::InvalidIommuSemanticDescriptor)
    ));
}

#[test]
fn iterator_clone_and_fused() {
    let mut map = IommuSemanticAuthorityMap::<4>::try_new().unwrap();
    map.try_insert(desc(smmu(0x1000), 1)).unwrap();
    map.try_insert(desc(smmu(0x2000), 2)).unwrap();
    let mut it = map.iter();
    let mut it2 = it.clone();
    assert_eq!(it.next().unwrap().unit_id(), 1);
    assert_eq!(it2.next().unwrap().unit_id(), 1);
    assert_eq!(it.next().unwrap().unit_id(), 2);
    assert!(it.next().is_none());
    assert!(it.next().is_none()); // fused
}

#[test]
fn same_smmuv3_locator_usable_by_acpi_and_dt_identity() {
    // Source-independent: same register base → same locator value.
    let a = IommuPhysicalLocator::ArmSmmuV3 {
        register_base: 0x9000_0000,
    };
    let b = IommuPhysicalLocator::ArmSmmuV3 {
        register_base: 0x9000_0000,
    };
    assert_eq!(a, b);
    let mut map = IommuSemanticAuthorityMap::<2>::try_new().unwrap();
    map.try_insert(desc(a, 42)).unwrap();
    assert_eq!(map.find_by_locator(b).unwrap().unit_id(), 42);
}

#[test]
fn no_source_dependent_identity_in_locator() {
    // Locators do not encode source kind; Intel/AMD include segment only.
    let intel = IommuPhysicalLocator::IntelVtd {
        segment: 0,
        register_base: 0xFED9_0000,
    };
    let amd = IommuPhysicalLocator::AmdVi {
        segment: 0,
        register_base: 0xFED9_0000,
    };
    assert_ne!(intel, amd);
    assert_eq!(intel.register_base(), 0xFED9_0000);
}

#[test]
fn panic_free_failure_paths() {
    let mut map = IommuSemanticAuthorityMap::<1>::try_new().unwrap();
    map.try_insert(desc(smmu(0x1000), 1)).unwrap();
    assert!(map.try_insert(desc(smmu(0x2000), 2)).is_err());
    assert!(map.try_insert(desc(smmu(0x1000), 3)).is_err());
}
