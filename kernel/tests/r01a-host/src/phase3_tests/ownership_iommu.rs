//! Phase 3 — IOMMU-unit ownership (directive 5.1 re-proof, C-8 concrete).
//!
//! Phase 2 recorded 5.1 as satisfied *vacuously* (empty hardware unit set).
//! These tests re-prove it with real units: firmware IOMMU units are reduced
//! deterministically into broker-owned platform records, the registered set
//! equals the hardware unit set, and duplicates/overlaps are rejected
//! fail-closed. The platform device tree IS the broker inventory, so every
//! unit registered here is broker-owned before any user-space path exists.

use crate::platform::attributes::DeviceCapabilities;
use crate::platform::device_tree::{
    DeviceId, DeviceScope, DeviceTree, DeviceType, IommuUnitId, PlatformDevice,
};
use crate::platform::error::PlatformError;
use crate::platform::interrupt::{InterruptSource, PciBdf};
use crate::platform::iommu_wiring::{
    materialize_iommu_units, resolve_protection, DeviceProtection, FirmwareIommuScope,
    FirmwareIommuUnit,
};

fn endpoint(bus: u8, device: u8, function: u8) -> FirmwareIommuScope {
    FirmwareIommuScope {
        bus,
        device,
        function,
        bus_scope: false,
    }
}

fn bridge(bus: u8) -> FirmwareIommuScope {
    FirmwareIommuScope {
        bus,
        device: 0,
        function: 0,
        bus_scope: true,
    }
}

/// Two firmware units: an include-all Intel-style unit (segment 0) and an
/// AMD-style unit with one endpoint scope (segment 1).
fn two_units<'a>(s0: &'a [FirmwareIommuScope], s1: &'a [FirmwareIommuScope]) -> Vec<FirmwareIommuUnit<'a>> {
    vec![
        FirmwareIommuUnit {
            segment: 0,
            include_all: true,
            scopes: s0,
        },
        FirmwareIommuUnit {
            segment: 1,
            include_all: false,
            scopes: s1,
        },
    ]
}

// ---------------------------------------------------------------------------
// 5.1 — deterministic ownership (set == unit set, identical across runs)
// ---------------------------------------------------------------------------

#[test]
fn ownership_set_equals_unit_set() {
    let scopes0: [FirmwareIommuScope; 0] = [];
    let scopes1 = [endpoint(0, 0x1f, 0)];
    let units = two_units(&scopes0, &scopes1);
    let out = materialize_iommu_units::<8>(&units).expect("materialize");
    assert_eq!(out.len(), 2, "ownership set must equal unit set");
    // ids are (segment << 8) | index, deterministic.
    assert_eq!(out[0].id(), IommuUnitId::new(0));
    assert_eq!(out[1].id(), IommuUnitId::new(0x100 | 1));
    assert_ne!(out[0].id(), out[1].id());
}

#[test]
fn ownership_assignment_is_deterministic() {
    let scopes0: [FirmwareIommuScope; 0] = [];
    let scopes1 = [endpoint(0, 0x1f, 0)];
    let units = two_units(&scopes0, &scopes1);
    let a = materialize_iommu_units::<8>(&units).expect("materialize a");
    let b = materialize_iommu_units::<8>(&units).expect("materialize b");
    assert_eq!(a.len(), b.len());
    for (left, right) in a.iter().zip(b.iter()) {
        assert_eq!(left.id(), right.id());
        assert_eq!(left.scope(), right.scope());
    }
}

#[test]
fn all_units_registered_in_broker_tree() {
    let scopes0: [FirmwareIommuScope; 0] = [];
    let scopes1 = [endpoint(0, 0x1f, 0)];
    let units = two_units(&scopes0, &scopes1);
    let records = materialize_iommu_units::<8>(&units).expect("materialize");

    // The platform device tree IS the broker-owned inventory.
    let mut tree = DeviceTree::<512>::new();
    for record in records {
        tree.register_iommu(record).expect("register unit");
    }
    assert_eq!(tree.iommu_count(), units.len());
    assert_eq!(tree.iommu_units().count(), units.len());
}

// ---------------------------------------------------------------------------
// Scope reduction
// ---------------------------------------------------------------------------

#[test]
fn include_all_maps_to_segment_scope() {
    let scopes: [FirmwareIommuScope; 0] = [];
    let units = [FirmwareIommuUnit {
        segment: 2,
        include_all: true,
        scopes: &scopes,
    }];
    let out = materialize_iommu_units::<8>(&units).expect("materialize");
    assert_eq!(out[0].scope(), DeviceScope::PciSegment { segment: 2 });
}

#[test]
fn endpoint_scope_maps_to_exact() {
    let scopes = [endpoint(0, 0x1f, 0)];
    let units = [FirmwareIommuUnit {
        segment: 0,
        include_all: false,
        scopes: &scopes,
    }];
    let out = materialize_iommu_units::<8>(&units).expect("materialize");
    assert_eq!(
        out[0].scope(),
        DeviceScope::Exact(DeviceId::Pci(PciBdf::new(0, 0, 0x1f, 0).unwrap()))
    );
}

#[test]
fn bridge_scope_maps_to_bus() {
    let scopes = [bridge(3)];
    let units = [FirmwareIommuUnit {
        segment: 0,
        include_all: false,
        scopes: &scopes,
    }];
    let out = materialize_iommu_units::<8>(&units).expect("materialize");
    assert_eq!(
        out[0].scope(),
        DeviceScope::PciBus {
            segment: 0,
            bus: 3
        }
    );
}

#[test]
fn non_include_all_with_no_scopes_rejected() {
    let scopes: [FirmwareIommuScope; 0] = [];
    let units = [FirmwareIommuUnit {
        segment: 0,
        include_all: false,
        scopes: &scopes,
    }];
    assert_eq!(
        materialize_iommu_units::<8>(&units),
        Err(PlatformError::InvalidProperty)
    );
}

// ---------------------------------------------------------------------------
// 5.2 — negative access (fail-closed registration)
// ---------------------------------------------------------------------------

#[test]
fn negative_duplicate_unit_id_rejected() {
    let scopes = [endpoint(0, 0x1f, 0)];
    let units = [FirmwareIommuUnit {
        segment: 0,
        include_all: false,
        scopes: &scopes,
    }];
    let records = materialize_iommu_units::<8>(&units).expect("materialize");
    let mut tree = DeviceTree::<512>::new();
    tree.register_iommu(records[0]).expect("first");
    assert_eq!(
        tree.register_iommu(records[0]),
        Err(PlatformError::DuplicateIommuUnit)
    );
}

/// 25.13c / F-7: a segment-wide unit plus an exact scope inside it is
/// precedence (the canonical DMAR shape), not a collision — the exact
/// unit owns its device while the segment unit keeps the rest. Only
/// same-specificity overlap is still a fail-closed collision.
#[test]
fn negative_overlapping_scope_rejected() {
    let mut tree = DeviceTree::<512>::new();
    let a = crate::platform::device_tree::IommuUnit::new(
        IommuUnitId::new(0),
        DeviceScope::PciSegment { segment: 0 },
    );
    let b = crate::platform::device_tree::IommuUnit::new(
        IommuUnitId::new(1),
        DeviceScope::Exact(DeviceId::Pci(PciBdf::new(0, 0, 0, 0).unwrap())),
    );
    tree.register_iommu(a).expect("segment scope");
    tree.register_iommu(b)
        .expect("exact scope inside the segment joins under precedence");

    // Same-rank overlap — two units both claiming the whole segment —
    // remains conflicting authority and is rejected.
    let c = crate::platform::device_tree::IommuUnit::new(
        IommuUnitId::new(2),
        DeviceScope::PciSegment { segment: 0 },
    );
    assert_eq!(
        tree.register_iommu(c),
        Err(PlatformError::IommuScopeCollision)
    );

    // The exact claim outranks the wildcard on the shared device.
    tree.register_device(PlatformDevice::new(
        DeviceId::Pci(PciBdf::new(0, 0, 0, 0).unwrap()),
        DeviceType::Generic(0),
        DeviceCapabilities::from_bits(0),
        InterruptSource::PciMsi {
            bdf: PciBdf::new(0, 0, 0, 0).unwrap(),
            message: 0,
        },
    ))
    .expect("device registers");
    assert_eq!(
        tree.resolve_device_iommu(&DeviceId::Pci(PciBdf::new(0, 0, 0, 0).unwrap())),
        Some(IommuUnitId::new(1))
    );
}

#[test]
fn resolve_device_to_owning_unit() {
    let scopes = [endpoint(0, 0x1f, 0)];
    let units = [FirmwareIommuUnit {
        segment: 0,
        include_all: false,
        scopes: &scopes,
    }];
    let records = materialize_iommu_units::<8>(&units).expect("materialize");
    let mut tree = DeviceTree::<512>::new();
    tree.register_iommu(records[0]).expect("register");

    fn device(bdf: PciBdf) -> PlatformDevice {
        PlatformDevice::new(
            DeviceId::Pci(bdf),
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi { bdf, message: 0 },
        )
    }

    // A device at segment 0 / bus 0 / dev 1f / fn 0 resolves to the unit.
    let bdf = PciBdf::new(0, 0, 0x1f, 0).unwrap();
    tree.register_device(device(bdf)).expect("register device");
    assert_eq!(
        tree.resolve_device_iommu(&DeviceId::Pci(bdf)),
        Some(records[0].id())
    );

    // A device outside the scope resolves to nothing (deterministic miss).
    let other_bdf = PciBdf::new(0, 0, 0x1e, 0).unwrap();
    tree.register_device(device(other_bdf)).expect("register other");
    assert_eq!(tree.resolve_device_iommu(&DeviceId::Pci(other_bdf)), None);
}

// ---------------------------------------------------------------------------
// C-9 — multi-scope coverage is expressed and fail-closed (R0.7 25.6 lifted
// MULTISCOPE-REDUCTION-1: every declared scope is retained on the unit)
// ---------------------------------------------------------------------------

#[test]
fn additional_scope_device_is_covered() {
    // One firmware unit with TWO explicit scopes: both are retained on the
    // materialized record (first scope plus extra scope).
    let scopes = [endpoint(0, 0x1f, 0), endpoint(0, 0x1e, 0)];
    let units = [FirmwareIommuUnit {
        segment: 0,
        include_all: false,
        scopes: &scopes,
    }];
    let records = materialize_iommu_units::<8>(&units).expect("materialize");
    let mut tree = DeviceTree::<512>::new();
    tree.register_iommu(records[0]).expect("register unit");

    fn dev(bdf: PciBdf) -> PlatformDevice {
        PlatformDevice::new(
            DeviceId::Pci(bdf),
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi { bdf, message: 0 },
        )
    }

    let first_bdf = PciBdf::new(0, 0, 0x1f, 0).unwrap();
    let second_bdf = PciBdf::new(0, 0, 0x1e, 0).unwrap();
    tree.register_device(dev(first_bdf)).expect("first-scope device");
    tree.register_device(dev(second_bdf)).expect("second-scope device");

    // Both declared scopes are covered by the same unit.
    assert_eq!(
        resolve_protection(&tree, &DeviceId::Pci(first_bdf)),
        DeviceProtection::Covered(records[0].id())
    );
    assert_eq!(
        tree.resolve_device_iommu(&DeviceId::Pci(second_bdf)),
        Some(records[0].id())
    );
    assert_eq!(
        resolve_protection(&tree, &DeviceId::Pci(second_bdf)),
        DeviceProtection::Covered(records[0].id())
    );

    // A device in NO declared scope still resolves to no unit — the
    // coverage predicate stays fail-closed, not unprotected-allow.
    let uncovered_bdf = PciBdf::new(0, 0, 0x1d, 0).unwrap();
    tree.register_device(dev(uncovered_bdf))
        .expect("uncovered device");
    assert_eq!(
        resolve_protection(&tree, &DeviceId::Pci(uncovered_bdf)),
        DeviceProtection::Blocked
    );
}

#[test]
fn uncovered_device_cannot_map_without_authority() {
    // A device no unit covers cannot obtain a DmaDomainAuthority: the
    // broker never issues an authority binding for it. The
    // IOMMU boundary is therefore fail-closed: a GuestCandidate domain with no
    // bound authority cannot map any IOVA (Objective 5 gate).
    use crate::iommu_domain::{AuthorityRejection, DmaDomain, DmaDomainId, DmaDomainState};
    use crate::platform::broker::DmaPermissions;

    let domain = DmaDomain::new(DmaDomainId(1), DmaDomainState::GuestCandidate, None);
    assert_eq!(
        domain.authorize_mapping(0x1000, 0x1000, DmaPermissions::DEVICE_READ),
        Err(AuthorityRejection::NotBound)
    );
}
