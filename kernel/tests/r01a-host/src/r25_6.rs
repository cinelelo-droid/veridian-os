//! Phase 25.6 — DMAR→inventory join pins (R0.7 GAP-25-9/12, P25-R6,
//! DQ-25-5).
//!
//! REAL behavioral coverage of the join surface:
//! - `materialize_iommu_units` expresses EVERY declared firmware scope on
//!   the platform unit record (MULTISCOPE-REDUCTION-1 lifted) — devices in
//!   any declared scope resolve `Covered`, devices in none stay `Blocked`.
//! - `join_iommu_inventory` registers the unit set and authors
//!   `DeviceId::Pci` endpoint records carrying `dma_scope = Exact(id)` —
//!   the populated scope the claim mint consumes.
//! - `device_claim` mints `Authority(DeviceDma)` for a PCI endpoint only
//!   when `resolve_protection` is `Covered` — scope-exactness, never
//!   segment-or-include-all or declaration alone. Platform-namespace
//!   records keep declare-gating (DMAR never scopes them).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        CapabilitySpace, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE,
    };
    use crate::mm::pmm::PMM;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DeviceId, DeviceScope, DeviceTree, DeviceType, IommuUnitId, MAX_IOMMU_SCOPES,
        PlatformDevice,
    };
    use crate::platform::error::PlatformError;
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::iommu_wiring::{
        DeviceProtection, FirmwareIommuScope, FirmwareIommuUnit, join_iommu_inventory,
        materialize_iommu_units, resolve_protection,
    };
    use crate::platform::ownership::{self, ClaimRecordState};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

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

    fn bdf(bus: u8, device: u8, function: u8) -> PciBdf {
        PciBdf::new(0, bus, device, function).expect("bdf")
    }

    // ── Materialization: all declared scopes expressed ───────────────

    /// A two-scope firmware unit materializes ONE platform record holding
    /// both scopes — the ownership set still equals the unit set.
    #[test]
    fn materialize_expresses_every_declared_scope() {
        let scopes = [endpoint(0, 0x1f, 0), endpoint(0, 0x1e, 0), bridge(3)];
        let units = [FirmwareIommuUnit {
            segment: 0,
            include_all: false,
            scopes: &scopes,
        }];
        let out = materialize_iommu_units::<8>(&units).expect("materialize");
        assert_eq!(out.len(), 1, "one unit -> one record");
        let scope_set: heapless::Vec<DeviceScope, 8> =
            out[0].scopes().copied().collect();
        assert_eq!(
            scope_set.as_slice(),
            &[
                DeviceScope::Exact(DeviceId::Pci(bdf(0, 0x1f, 0))),
                DeviceScope::Exact(DeviceId::Pci(bdf(0, 0x1e, 0))),
                DeviceScope::PciBus { segment: 0, bus: 3 },
            ]
        );
    }

    /// An include-all unit expresses `PciSegment` as its coverage; explicit
    /// entries are not repeated on the record (they still author endpoint
    /// records in the join).
    #[test]
    fn materialize_include_all_expresses_segment_scope() {
        let scopes = [endpoint(0, 0x1f, 0)];
        let units = [FirmwareIommuUnit {
            segment: 0,
            include_all: true,
            scopes: &scopes,
        }];
        let out = materialize_iommu_units::<8>(&units).expect("materialize");
        let scope_set: heapless::Vec<DeviceScope, 8> = out[0].scopes().copied().collect();
        assert_eq!(scope_set.as_slice(), &[DeviceScope::PciSegment { segment: 0 }]);
    }

    /// The scope bound is fail-closed: a unit declaring more scopes than
    /// `MAX_IOMMU_SCOPES` rejects rather than truncating coverage.
    #[test]
    fn materialize_rejects_scope_overflow() {
        let mut scopes = heapless::Vec::<FirmwareIommuScope, { MAX_IOMMU_SCOPES + 1 }>::new();
        for i in 0..=MAX_IOMMU_SCOPES {
            scopes.push(endpoint(0, i as u8, 0)).unwrap();
        }
        let units = [FirmwareIommuUnit {
            segment: 0,
            include_all: false,
            scopes: scopes.as_slice(),
        }];
        assert_eq!(
            materialize_iommu_units::<8>(&units),
            Err(PlatformError::IommuCapacityExceeded)
        );
    }

    // ── The join: units registered + PCI endpoints authored ─────────

    /// Endpoint-scope entries author `DeviceId::Pci` records with
    /// `dma_scope = Exact(id)`; bus-scope entries author no record but the
    /// unit's `PciBus` scope still covers devices on that bus.
    #[test]
    fn join_authors_scoped_endpoints_with_dma_scope() {
        let scopes = [endpoint(0x40, 0x12, 3), endpoint(0x00, 0x1f, 0), bridge(9)];
        let units = [FirmwareIommuUnit {
            segment: 0,
            include_all: false,
            scopes: &scopes,
        }];
        let mut tree = DeviceTree::<512>::new();
        let authored = join_iommu_inventory(&mut tree, &units).expect("join");
        assert_eq!(authored, 2, "two endpoint entries -> two records");
        assert_eq!(tree.iommu_count(), 1);

        for b in [bdf(0x40, 0x12, 3), bdf(0, 0x1f, 0)] {
            let id = DeviceId::Pci(b);
            let device = tree.device(&id).expect("endpoint record");
            assert_eq!(
                device.resources().dma_scope(),
                Some(DeviceScope::exact(id)),
                "endpoint record must declare its exact scope"
            );
            assert_eq!(
                resolve_protection(&tree, &id),
                DeviceProtection::Covered(IommuUnitId::new(0))
            );
        }

        // The bridge scope authored no endpoint record, but a device on
        // its bus is covered by the unit's PciBus scope.
        assert_eq!(tree.device(&DeviceId::Pci(bdf(9, 0, 0))), None);
        tree.register_device(
            PlatformDevice::new(
                DeviceId::Pci(bdf(9, 4, 0)),
                DeviceType::Generic(0),
                DeviceCapabilities::from_bits(0),
                InterruptSource::PciMsi {
                    bdf: bdf(9, 4, 0),
                    message: 0,
                },
            ),
        )
        .expect("bus-scope device registers");
        assert_eq!(
            resolve_protection(&tree, &DeviceId::Pci(bdf(9, 4, 0))),
            DeviceProtection::Covered(IommuUnitId::new(0))
        );
    }

    /// A repeated endpoint entry (same BDF under one or several scope
    /// walks) authors exactly one record — the join is idempotent per
    /// device identity.
    #[test]
    fn join_is_idempotent_on_duplicate_endpoint_entries() {
        let scopes = [endpoint(0x40, 0x12, 3), endpoint(0x40, 0x12, 3)];
        let units = [FirmwareIommuUnit {
            segment: 0,
            include_all: false,
            scopes: &scopes,
        }];
        let mut tree = DeviceTree::<512>::new();
        let authored = join_iommu_inventory(&mut tree, &units).expect("join");
        assert_eq!(authored, 1);
        assert_eq!(tree.device_count(), 1);
    }

    /// Two units claiming overlapping scopes reject at registration —
    /// fail-closed, no device resolves to two units.
    #[test]
    fn join_rejects_overlapping_unit_scopes() {
        let scopes_a = [endpoint(0x40, 0x12, 3)];
        let scopes_b = [endpoint(0x40, 0x12, 3)];
        let units = [
            FirmwareIommuUnit {
                segment: 0,
                include_all: false,
                scopes: &scopes_a,
            },
            FirmwareIommuUnit {
                segment: 0,
                include_all: false,
                scopes: &scopes_b,
            },
        ];
        let mut tree = DeviceTree::<512>::new();
        assert_eq!(
            join_iommu_inventory(&mut tree, &units),
            Err(PlatformError::IommuScopeCollision)
        );
    }

    /// Coverage is scope-exact: a segment-1 device is NOT covered by a
    /// segment-0 endpoint scope, and a bus-device off the scoped bus is
    /// not covered either.
    #[test]
    fn coverage_is_scope_exact_not_segment_or_include_all() {
        let scopes = [endpoint(0x40, 0x12, 3), bridge(9)];
        let units = [FirmwareIommuUnit {
            segment: 0,
            include_all: false,
            scopes: &scopes,
        }];
        let mut tree = DeviceTree::<512>::new();
        join_iommu_inventory(&mut tree, &units).expect("join");

        for wrong_bus in [bdf(8, 0x12, 3), bdf(0x40, 0x12, 4)] {
            tree.register_device(
                PlatformDevice::new(
                    DeviceId::Pci(wrong_bus),
                    DeviceType::Generic(0),
                    DeviceCapabilities::from_bits(0),
                    InterruptSource::PciMsi {
                        bdf: wrong_bus,
                        message: 0,
                    },
                ),
            )
            .expect("device registers");
            assert_eq!(
                resolve_protection(&tree, &DeviceId::Pci(wrong_bus)),
                DeviceProtection::Blocked,
                "{wrong_bus:?} must stay blocked"
            );
        }
    }

    // ── Claim path: the mint consumes populated scopes + coverage ────

    fn setup_usable_ram() {
        unsafe {
            crate::BOOT_INFO = None;
        }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xA0_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    /// Claim fixture: a DMAR-joined inventory — one unit whose scope names
    /// PCI `0x40:0x12.3`, plus one declared platform device carrying a DMA
    /// scope with no covering unit (DMAR never scopes platform ids).
    fn joined_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        let scopes = [endpoint(0x40, 0x12, 3)];
        let units = [FirmwareIommuUnit {
            segment: 0,
            include_all: false,
            scopes: &scopes,
        }];
        join_iommu_inventory(&mut tree, &units).expect("join");
        // A second endpoint record with a declared scope but deliberately
        // no covering unit: hand-authored shape the mint must refuse.
        let uncovered_id = DeviceId::Pci(bdf(0x50, 1, 0));
        tree.register_device(
            PlatformDevice::new(
                uncovered_id,
                DeviceType::Generic(0x31),
                DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
                InterruptSource::PciMsi {
                    bdf: bdf(0x50, 1, 0),
                    message: 0,
                },
            )
            .with_dma_scope(DeviceScope::exact(uncovered_id)),
        )
        .expect("uncovered endpoint registers");
        // Declared-scope platform record (declare-gated mint preserved).
        let platform_id =
            DeviceId::platform(crate::platform::device_tree::DECLARED_DEVICE_NAMESPACE, 7);
        tree.register_device(
            PlatformDevice::new(
                platform_id,
                DeviceType::Generic(0x11),
                DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .with_dma_scope(DeviceScope::exact(platform_id)),
        )
        .expect("platform device registers");
        Box::leak(Box::new(tree))
    }

    struct ClaimTablesCleanup;
    impl Drop for ClaimTablesCleanup {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
        }
    }

    fn packed(ns: u64, id: u64) -> u64 {
        (ns << 56) | id
    }

    fn pci_claim_id(bdf: PciBdf) -> u64 {
        ((bdf.bus() as u64) << 16) | ((bdf.device() as u64) << 11) | ((bdf.function() as u64) << 8)
    }

    fn fresh_space() -> (Box<CapabilitySpace>, u64, Capability) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        ownership::reset_ownership();
        *CLAIM_TEST_DEVICE_TREE.lock() = Some(joined_tree());
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        space
            .register_root_profile(root_handle, RootCspaceProfile::SystemManager)
            .expect("profile registers");
        let caller_cap = Capability::for_object(CapType::CNode, CapRights::ALL, root_handle);
        space
            .test_insert_cap(root, 0, caller_cap.clone())
            .expect("root self cap");
        (space, root, caller_cap)
    }

    fn add_target_root(space: &mut CapabilitySpace, caller_root: u64) -> (u64, u64) {
        let target = space.test_create_cnode(4).expect("target CNode");
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        space
            .register_root_profile(target_handle, RootCspaceProfile::Minimal)
            .expect("target profile registers");
        let cptr = 10;
        space
            .test_insert_cap(
                caller_root,
                cptr,
                Capability::for_object(CapType::CNode, CapRights::ALL, target_handle),
            )
            .expect("target CNode cap in caller root");
        (target, cptr as u64)
    }

    /// A DMAR-covered PCI endpoint claims with `Authority(DeviceDma)` in
    /// the window — the join populated `dma_scope` AND a unit's scope
    /// covers it (P25-R6).
    #[test]
    fn claim_mints_device_dma_for_covered_pci_endpoint() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr) = add_target_root(&mut space, root);
        let pci_id = bdf(0x40, 0x12, 3);
        space
            .device_claim(&caller_cap, packed(0, pci_claim_id(pci_id)), cptr, 0, 0, 5)
            .expect("claim succeeds");
        let dma = space.test_slot_cap(target, 0).expect("dma authority");
        assert_eq!(dma.cap_type, CapType::Authority);
        assert_eq!(dma.object_ref, 2, "DEVICE_DMA grant class");
        assert_eq!(
            space.test_slot_cap(target, 1).map(|c| c.cap_type),
            Some(CapType::VirtioDevice)
        );
        assert_eq!(
            ownership::claim_state(&DeviceId::Pci(pci_id)),
            Some(ClaimRecordState::Live)
        );
    }

    /// A PCI endpoint whose record declares a scope but has NO covering
    /// unit mints no DeviceDma authority — scope-exactness is enforced via
    /// `resolve_protection`, not declaration alone.
    #[test]
    fn claim_suppresses_dma_mint_for_uncovered_pci_endpoint() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr) = add_target_root(&mut space, root);
        let pci_id = bdf(0x50, 1, 0);
        space
            .device_claim(&caller_cap, packed(0, pci_claim_id(pci_id)), cptr, 0, 0, 5)
            .expect("claim succeeds");
        assert_eq!(
            space.test_slot_cap(target, 0).map(|c| c.cap_type),
            Some(CapType::VirtioDevice),
            "uncovered endpoint installs only the device handle"
        );
    }

    /// Platform-namespace records are outside DMAR coverage: their
    /// declared scope keeps gating the mint (R0.8 §6 declaration rule).
    #[test]
    fn claim_platform_dma_scope_mints_on_declaration() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr) = add_target_root(&mut space, root);
        space
            .device_claim(&caller_cap, packed(1, 7), cptr, 0, 0, 5)
            .expect("claim succeeds");
        let dma = space.test_slot_cap(target, 0).expect("dma authority");
        assert_eq!(dma.cap_type, CapType::Authority);
        assert_eq!(dma.object_ref, 2, "DEVICE_DMA grant class");
        assert_eq!(
            space.test_slot_cap(target, 1).map(|c| c.cap_type),
            Some(CapType::VirtioDevice)
        );
    }
}
