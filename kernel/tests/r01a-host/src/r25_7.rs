//! Phase 25.6b/25.7 — DMAR boot-wiring + RMRR deny-list pins (R0.7
//! GAP-25-5/9, rulings P25-R6/R7, DQ-25-5/6).
//!
//! REAL behavioral coverage:
//! - `apply_dmar_inventory` (the exact helper `install_from_madt` calls)
//!   joins parsed DRHD scopes into units + endpoint records and authors
//!   RMRR deny entries; non-PCI scope kinds under-declare rather than
//!   fail open; malformed RMRR windows fail closed.
//! - `DeviceTree` deny-list semantics: scope coverage (endpoint/bus),
//!   idempotent re-registration, capacity bound, inverted-window reject.
//! - `IommuAssignmentPolicy`: an RMRR-covered device is denied unless an
//!   identity-map policy exists, and the deny-list precedes every §6
//!   verdict in both directions.
//! - The `dma_domain_attach_device` gate (B1 harness shape): an
//!   RMRR-covered device cannot be assigned even when IOMMU coverage is
//!   `Covered`; a covered non-RMRR device still reaches the §5.1
//!   interrupt-remapping precondition (`UnsupportedBackend`).

#[cfg(test)]
mod tests {
    use crate::acpi::dmar::{
        DeviceScope as DmarDeviceScope, DeviceScopePath, DmarTable, Drhd, Rmrr,
        DMAR_SCOPE_TYPE_BRIDGE, DMAR_SCOPE_TYPE_ENDPOINT,
    };
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::DmaDomainError;
    use crate::pci::device::Bdf;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::broker::{DeviceBroker, IommuAssignmentPolicy};
    use crate::platform::broker::policy::{
        IommuAcsEvidence, IommuAssignmentInput, IommuAssignmentReason, IommuAssignmentResult,
        IommuUnsafeCapabilities,
    };
    use crate::platform::device_tree::{
        AuthorityGrantClass, DeviceId, DeviceScope, DeviceTree, DeviceType, IommuUnit,
        IommuUnitId, PlatformDevice, RmrrDenyEntry, MAX_RMRR_DENY_ENTRIES,
    };
    use crate::platform::error::PlatformError;
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::iommu_wiring::{
        DeviceProtection, FirmwareIommuScope, FirmwareRmrr, register_rmrr_deny_list,
        resolve_protection,
    };
    use crate::platform::wiring::{apply_dmar_inventory, PHASE2_BROKER};
    use crate::virtio::handoff::register_device;
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    // ── small builders ────────────────────────────────────────────────

    fn bdf(bus: u8, device: u8, function: u8) -> PciBdf {
        PciBdf::new(0, bus, device, function).expect("bdf")
    }

    fn single_hop_path(device: u8, function: u8) -> heapless::Vec<DeviceScopePath, 8> {
        let mut path = heapless::Vec::new();
        path.push(DeviceScopePath { device, function })
            .expect("one-hop path fits");
        path
    }

    fn raw_endpoint(bus: u8, device: u8, function: u8) -> DmarDeviceScope {
        DmarDeviceScope {
            scope_type: DMAR_SCOPE_TYPE_ENDPOINT,
            enumeration_id: 0,
            bus,
            device,
            function,
            path: single_hop_path(device, function),
            path_truncated: false,
        }
    }

    fn raw_bridge(bus: u8) -> DmarDeviceScope {
        DmarDeviceScope {
            scope_type: DMAR_SCOPE_TYPE_BRIDGE,
            enumeration_id: 0,
            bus,
            device: 0,
            function: 0,
            path: single_hop_path(0, 0),
            path_truncated: false,
        }
    }

    fn raw_scope(scope_type: u8, bus: u8, device: u8, function: u8) -> DmarDeviceScope {
        DmarDeviceScope {
            scope_type,
            enumeration_id: 0,
            bus,
            device,
            function,
            path: single_hop_path(device, function),
            path_truncated: false,
        }
    }

    // `Drhd`/`Rmrr`/`DmarTable` are `Debug`-only (not `Clone`), so
    // tables are built field-by-field rather than cloned.
    fn dmar_table() -> DmarTable {
        DmarTable {
            host_address_width: 48,
            flags: 0,
            structures: heapless::Vec::new(),
            drhds: heapless::Vec::new(),
            rmrrs: heapless::Vec::new(),
        }
    }

    fn push_drhd(table: &mut DmarTable, scopes: &[DmarDeviceScope]) {
        let mut drhd = Drhd {
            flags: 0,
            segment: 0,
            register_base: 0xFED9_0000,
            include_all: false,
            scopes: heapless::Vec::new(),
        };
        for scope in scopes {
            drhd.scopes.push(scope.clone()).expect("scope bound");
        }
        table.drhds.push(drhd).expect("drhd bound");
    }

    fn push_rmrr(table: &mut DmarTable, base: u64, limit: u64, scopes: &[DmarDeviceScope]) {
        let mut rmrr = Rmrr {
            segment: 0,
            base,
            limit,
            scopes: heapless::Vec::new(),
        };
        for scope in scopes {
            rmrr.scopes.push(scope.clone()).expect("scope bound");
        }
        table.rmrrs.push(rmrr).expect("rmrr bound");
    }

    fn deny_exact(id: DeviceId, base: u64, limit: u64) -> RmrrDenyEntry {
        RmrrDenyEntry::new(DeviceScope::exact(id), base, limit).expect("deny entry")
    }

    fn policy_input() -> IommuAssignmentInput {
        let bdf = bdf(0, 4, 0);
        IommuAssignmentInput {
            device_id: DeviceId::Pci(bdf),
            bdf: Some(bdf),
            coverage: DeviceProtection::Covered(IommuUnitId::new(1)),
            iommu_unit: Some(IommuUnitId::new(1)),
            downstream_port_translates_p2p: true,
            acs: IommuAcsEvidence {
                peer_forwarding_disabled: Some(true),
            },
            peer_group: None,
            peer_group_members_assigned: false,
            unsafe_capabilities: IommuUnsafeCapabilities {
                sriov_enabled: Some(false),
                ari_enabled: Some(false),
                ats_enabled: Some(false),
                pri_enabled: Some(false),
                pasid_enabled: Some(false),
            },
            rmrr_covered: false,
            identity_map_policy: false,
        }
    }

    // ── 25.6b: apply_dmar_inventory join ──────────────────────────────

    /// The boot-path join: one DRHD unit + one RMRR become an IOMMU
    /// registration, an authored endpoint record, and a deny entry —
    /// observed on the tree, not on mocks.
    #[test]
    fn dmar_join_authors_unit_endpoint_and_rmrr_deny() {
        let mut table = dmar_table();
        push_drhd(&mut table, &[raw_endpoint(0, 4, 0)]);
        push_rmrr(&mut table, 0x8_0000, 0x8_FFFF, &[raw_endpoint(0, 5, 0)]);
        let mut tree = DeviceTree::<512>::new();
        let (endpoints, denied) =
            apply_dmar_inventory(&mut tree, &table).expect("join must succeed");

        let covered_id = DeviceId::Pci(bdf(0, 4, 0));
        let rmrr_id = DeviceId::Pci(bdf(0, 5, 0));

        // DRHD scope joined: unit exists, endpoint record authored with a
        // populated dma_scope, protection resolves Covered.
        assert_eq!(tree.iommu_count(), 1);
        assert_eq!(endpoints, 1);
        assert!(tree.device(&covered_id).is_some());
        assert_eq!(
            tree.resolve_device_iommu(&covered_id),
            Some(IommuUnitId::new(0))
        );
        assert_eq!(
            resolve_protection(&tree, &covered_id),
            DeviceProtection::Covered(IommuUnitId::new(0))
        );

        // RMRR authored a deny entry preserving the window bounds;
        // coverage is per-scope, not table-wide.
        assert_eq!(denied, 1);
        assert!(tree.rmrr_covers(&rmrr_id));
        assert!(!tree.rmrr_covers(&covered_id));
        let entry = tree.rmrr_deny_entries().next().expect("one deny entry");
        assert_eq!(entry.scope(), DeviceScope::exact(rmrr_id));
        assert_eq!(entry.base(), 0x8_0000);
        assert_eq!(entry.limit(), 0x8_FFFF);
    }

    /// Scope kinds that do not name PCI devices (IOAPIC/HPET/ACPI-ns and
    /// reserved values) are preserved in the raw parse but author no PCI
    /// coverage — under-declaring stays fail-closed, never silently
    /// Covered.
    #[test]
    fn dmar_join_skips_non_pci_scope_kinds() {
        // scope_type 3 = IOAPIC, 4 = HPET per the DMAR spec; 0x7f is a
        // reserved value firmware could emit. None may author coverage.
        let mut table = dmar_table();
        push_drhd(
            &mut table,
            &[
                raw_scope(3, 0, 4, 0),
                raw_scope(4, 0, 5, 0),
                raw_scope(0x7f, 0, 6, 0),
            ],
        );
        let mut tree = DeviceTree::<512>::new();
        let (endpoints, denied) =
            apply_dmar_inventory(&mut tree, &table).expect("join succeeds, authors nothing");
        assert_eq!((endpoints, denied), (0, 0));
        assert_eq!(tree.iommu_count(), 0);
        for dev in [4u8, 5, 6] {
            let id = DeviceId::Pci(bdf(0, dev, 0));
            assert_eq!(resolve_protection(&tree, &id), DeviceProtection::Blocked);
        }
    }

    /// A DRHD whose PCI scopes collide with another unit's scope fails
    /// the whole join — a device must resolve to at most one unit.
    #[test]
    fn dmar_join_scope_collision_fails_closed() {
        let mut table = dmar_table();
        push_drhd(&mut table, &[raw_endpoint(0, 4, 0)]);
        push_drhd(&mut table, &[raw_endpoint(0, 4, 0)]);
        let mut tree = DeviceTree::<512>::new();
        assert_eq!(
            apply_dmar_inventory(&mut tree, &table),
            Err(PlatformError::IommuScopeCollision)
        );
    }

    /// A bridge (type-2) DRHD entry registers the unit and claims the
    /// bridge function exactly — M-1 (26.9): the record's start bus is
    /// the bridge's PARENT bus, and this layer cannot read the
    /// secondary..=subordinate span (the join runs pre-probe, unsafe-
    /// free), so the inventory under-claims to `Exact(bridge)` and the
    /// manager side authors the true range from the PCI topology.
    #[test]
    fn dmar_join_bridge_scope_covers_bridge_exactly() {
        let mut table = dmar_table();
        push_drhd(&mut table, &[raw_bridge(7)]);
        let mut tree = DeviceTree::<512>::new();
        let (endpoints, _) = apply_dmar_inventory(&mut tree, &table).expect("join");
        assert_eq!(
            endpoints, 1,
            "the bridge function itself authors an exact endpoint record"
        );
        assert_eq!(tree.iommu_count(), 1);
        // The named bridge (07:00.0) resolves Covered by the unit.
        assert_eq!(
            tree.resolve_device_iommu(&DeviceId::Pci(bdf(7, 0, 0))),
            Some(IommuUnitId::new(0))
        );
        // Nothing else on the parent bus is claimed — start_bus is a
        // reachability coordinate, not coverage; the true downstream
        // range is authored manager-side once the topology is probed.
        assert_eq!(tree.resolve_device_iommu(&DeviceId::Pci(bdf(7, 9, 3))), None);
        assert_eq!(
            resolve_protection(&tree, &DeviceId::Pci(bdf(8, 9, 3))),
            DeviceProtection::Blocked
        );
    }

    /// An RMRR with an inverted window rejects the whole join — the deny
    /// list never silently truncates.
    #[test]
    fn dmar_join_rejects_inverted_rmrr_window() {
        let mut table = dmar_table();
        push_rmrr(&mut table, 0x9_0000, 0x8_FFFF, &[raw_endpoint(0, 5, 0)]);
        let mut tree = DeviceTree::<512>::new();
        assert_eq!(
            apply_dmar_inventory(&mut tree, &table),
            Err(PlatformError::InvalidProperty)
        );
    }

    // ── 25.7: deny-list storage semantics ─────────────────────────────

    /// Registration + coverage: an Exact-scoped entry covers its device
    /// and nothing else; the preserved window is readable verbatim.
    #[test]
    fn rmrr_deny_register_covers_exact_scope() {
        let mut tree = DeviceTree::<512>::new();
        let id = DeviceId::Pci(bdf(0, 5, 0));
        let entry = deny_exact(id, 0x8_0000, 0x8_FFFF);
        assert_eq!(tree.register_rmrr_deny(entry), Ok(true));
        assert!(tree.rmrr_covers(&id));
        assert!(!tree.rmrr_covers(&DeviceId::Pci(bdf(0, 5, 1))));
        assert!(!tree.rmrr_covers(&DeviceId::Pci(bdf(1, 5, 0))));
    }

    /// A bus-scope deny entry covers every function on that bus — bridge
    /// RMRRs reserve the window for the whole downstream hierarchy.
    #[test]
    fn rmrr_deny_bus_scope_covers_whole_bus() {
        let mut tree = DeviceTree::<512>::new();
        let entry = RmrrDenyEntry::new(
            DeviceScope::PciBus { segment: 0, bus: 7 },
            0x8_0000,
            0x8_FFFF,
        )
        .expect("entry");
        tree.register_rmrr_deny(entry).unwrap();
        assert!(tree.rmrr_covers(&DeviceId::Pci(bdf(7, 0, 0))));
        assert!(tree.rmrr_covers(&DeviceId::Pci(bdf(7, 31, 7))));
        assert!(!tree.rmrr_covers(&DeviceId::Pci(bdf(8, 0, 0))));
    }

    /// Re-registration of an identical entry is a no-op; capacity
    /// exhaustion fails closed rather than dropping deny entries.
    #[test]
    fn rmrr_deny_dedup_and_capacity_bound() {
        let mut tree = DeviceTree::<512>::new();
        let entry = deny_exact(DeviceId::Pci(bdf(0, 5, 0)), 0x8_0000, 0x8_FFFF);
        assert_eq!(tree.register_rmrr_deny(entry), Ok(true));
        assert_eq!(tree.register_rmrr_deny(entry), Ok(false));
        assert_eq!(tree.rmrr_deny_entries().count(), 1);

        for i in 0..MAX_RMRR_DENY_ENTRIES - 1 {
            let id = DeviceId::Pci(bdf(0, 6, (i % 8) as u8));
            let entry = RmrrDenyEntry::new(
                DeviceScope::exact(id),
                0x9_0000 + i as u64,
                0x9_0FFF + i as u64,
            )
            .unwrap();
            assert_eq!(tree.register_rmrr_deny(entry), Ok(true));
        }
        let extra = deny_exact(DeviceId::Pci(bdf(0, 9, 0)), 0xA_0000, 0xA_0FFF);
        assert_eq!(
            tree.register_rmrr_deny(extra),
            Err(PlatformError::IommuCapacityExceeded)
        );
    }

    /// `base > limit` is malformed — rejected at entry construction.
    #[test]
    fn rmrr_deny_rejects_inverted_window() {
        assert_eq!(
            RmrrDenyEntry::new(DeviceScope::exact(DeviceId::Pci(bdf(0, 5, 0))), 2, 1),
            Err(PlatformError::InvalidProperty)
        );
    }

    /// `register_rmrr_deny_list` authors one entry per scope; a
    /// scope-less RMRR is malformed input and rejects the batch.
    #[test]
    fn rmrr_deny_list_per_scope_and_empty_reject() {
        let mut tree = DeviceTree::<512>::new();
        let scopes = [
            FirmwareIommuScope {
                bus: 0,
                device: 5,
                function: 0,
                bus_scope: false,
            },
            FirmwareIommuScope {
                bus: 7,
                device: 0,
                function: 0,
                bus_scope: true,
            },
        ];
        let rmrrs = [FirmwareRmrr {
            segment: 0,
            base: 0x8_0000,
            limit: 0x8_FFFF,
            scopes: &scopes,
        }];
        assert_eq!(register_rmrr_deny_list(&mut tree, &rmrrs), Ok(2));
        assert!(tree.rmrr_covers(&DeviceId::Pci(bdf(0, 5, 0))));
        assert!(tree.rmrr_covers(&DeviceId::Pci(bdf(7, 3, 1))));

        let empty = [FirmwareRmrr {
            segment: 0,
            base: 0x9_0000,
            limit: 0x9_0FFF,
            scopes: &[],
        }];
        assert_eq!(
            register_rmrr_deny_list(&mut tree, &empty),
            Err(PlatformError::InvalidProperty)
        );
    }

    // ── 25.7: policy verdicts + precedence ────────────────────────────

    /// P25-R7: RMRR-covered + no identity-map policy → deny.
    #[test]
    fn policy_denies_rmrr_covered_device() {
        let mut input = policy_input();
        input.rmrr_covered = true;
        assert_eq!(
            IommuAssignmentPolicy::evaluate(&input),
            IommuAssignmentResult::Blocked(IommuAssignmentReason::RmrrRequiresIdentityMap)
        );
    }

    /// The identity-map policy is the documented escape hatch: with it,
    /// an otherwise-clean RMRR-covered device remains assignable.
    #[test]
    fn policy_identity_map_escape_allows_rmrr_device() {
        let mut input = policy_input();
        input.rmrr_covered = true;
        input.identity_map_policy = true;
        assert_eq!(
            IommuAssignmentPolicy::evaluate(&input),
            IommuAssignmentResult::Assignable
        );
    }

    /// The deny-list precedes §6 verdicts: even with ambiguous coverage
    /// AND unknown ACS state, the verdict is the RMRR reason — and with
    /// the escape hatch set, the downstream §6 verdicts take over again
    /// (coverage ambiguity surfaces as its own reason).
    #[test]
    fn policy_rmrr_precedence_both_directions() {
        let mut input = policy_input();
        input.rmrr_covered = true;
        input.coverage = DeviceProtection::Blocked;
        input.iommu_unit = None;
        input.acs.peer_forwarding_disabled = None;
        assert_eq!(
            IommuAssignmentPolicy::evaluate(&input),
            IommuAssignmentResult::Blocked(IommuAssignmentReason::RmrrRequiresIdentityMap)
        );

        input.identity_map_policy = true;
        assert_eq!(
            IommuAssignmentPolicy::evaluate(&input),
            IommuAssignmentResult::Blocked(
                IommuAssignmentReason::MissingOrAmbiguousIommuCoverage
            )
        );
    }

    /// Non-RMRR devices are unaffected: the same clean input that
    /// evaluates Assignable keeps doing so with rmrr_covered = false.
    #[test]
    fn policy_non_rmrr_device_unaffected() {
        assert_eq!(
            IommuAssignmentPolicy::evaluate(&policy_input()),
            IommuAssignmentResult::Assignable
        );
    }

    // ── 25.7: attach-gate integration (B1 harness shape) ──────────────

    const BDF_RMRR: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 4,
        function: 0,
    };
    const BDF_CLEAN: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 6,
        function: 0,
    };
    const PCI_RMRR: PciBdf = match PciBdf::new(0, 0, 4, 0) {
        Ok(b) => b,
        Err(_) => panic!("invalid rmrr BDF"),
    };
    const PCI_CLEAN: PciBdf = match PciBdf::new(0, 0, 6, 0) {
        Ok(b) => b,
        Err(_) => panic!("invalid clean BDF"),
    };

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        crate::cap::cdt::CDT.lock().init(2048);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let destination = space.test_create_cnode(5).expect("destination CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::WRITE, destination),
            )
            .expect("destination CNode capability");
        (space, root, destination)
    }

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    fn install_authority(space: &mut CapabilitySpace, root: u64, auth_slot: usize) {
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                auth_slot,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
    }

    fn virtio_handle_for(bdf: Bdf) -> u64 {
        let mut dev = create_mock_device();
        dev.bdf = bdf;
        let auth = create_mock_authority();
        let grant = create_broker_mmio_grant();
        register_device(dev, auth, grant, bdf).expect("register virtio device")
    }

    fn pci_device(id: DeviceId) -> PlatformDevice {
        let DeviceId::Pci(bdf) = id else {
            panic!("pci device id required")
        };
        PlatformDevice::new(
            id,
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::PciMsi { bdf, message: 0 },
        )
    }

    /// One inventory: two IOMMU-covered PCI devices — PCI_RMRR also sits
    /// under an RMRR deny entry, PCI_CLEAN does not.
    fn set_rmrr_device_tree() {
        let mut tree = DeviceTree::<512>::new();
        let id_rmrr = DeviceId::Pci(PCI_RMRR);
        let id_clean = DeviceId::Pci(PCI_CLEAN);
        tree.register_device(pci_device(id_rmrr)).unwrap();
        tree.register_device(pci_device(id_clean)).unwrap();
        let mut unit = IommuUnit::new(IommuUnitId::new(1), DeviceScope::exact(id_rmrr));
        unit.push_scope(DeviceScope::exact(id_clean)).unwrap();
        tree.register_iommu(unit).unwrap();
        tree.register_rmrr_deny(deny_exact(id_rmrr, 0x8_0000, 0x8_FFFF))
            .unwrap();
        *crate::cap::space::B1_TEST_DEVICE_TREE.lock() = Some(Box::leak(Box::new(tree)));
    }

    fn reset_fixtures() {
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        for slot in table.iter_mut() {
            *slot = None;
        }
        drop(table);
        *PHASE2_BROKER.lock() = None;
        *crate::cap::space::B1_TEST_DEVICE_TREE.lock() = None;
    }

    fn install_broker(devices: &[DeviceId]) {
        let manifest = Box::leak(Box::new({
            let mut tree = DeviceTree::<512>::new();
            for &id in devices {
                tree.register_device(pci_device(id)).unwrap();
            }
            tree
        }));
        *PHASE2_BROKER.lock() = Some(DeviceBroker::new(manifest));
    }

    /// The end-to-end gate pin: the RMRR-covered device — though fully
    /// `Covered` by an IOMMU unit — is denied by policy BEFORE the §5.1
    /// interrupt-remapping precondition, while the covered non-RMRR
    /// sibling still reaches that precondition (`UnsupportedBackend`).
    /// Precedence is observable: `InvalidState` (policy) vs
    /// `UnsupportedBackend` (IR gate).
    #[test]
    fn attach_denies_rmrr_covered_device_not_sibling() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_fixtures();
        set_rmrr_device_tree();

        let (mut space, root, dest) = fresh_space();
        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);
        space
            .dma_domain_create(crate::cnode_h(&*space, root), auth_cptr, 2, 5)
            .unwrap();
        let dma_cptr = dest_cptr(5);

        let rmrr_handle = virtio_handle_for(BDF_RMRR);
        space
            .test_insert_cap(
                dest,
                6,
                Capability::new(CapType::VirtioDevice, CapRights::READ, rmrr_handle),
            )
            .unwrap();
        let clean_handle = virtio_handle_for(BDF_CLEAN);
        space
            .test_insert_cap(
                dest,
                7,
                Capability::new(CapType::VirtioDevice, CapRights::READ, clean_handle),
            )
            .unwrap();
        install_broker(&[DeviceId::Pci(PCI_RMRR), DeviceId::Pci(PCI_CLEAN)]);

        // RMRR-covered: the policy gate denies — never reaches the IR
        // precondition that returns UnsupportedBackend.
        let res = space.dma_domain_attach_device(
            crate::cnode_h(&*space, root),
            dma_cptr,
            dest_cptr(6),
        );
        assert!(matches!(res, Err(DmaDomainError::InvalidState(_))), "{:?}", res);

        // Covered, no RMRR: passes policy, dies at the §5.1 IR gate —
        // exactly the pre-RMRR-list behavior for covered devices.
        let res = space.dma_domain_attach_device(
            crate::cnode_h(&*space, root),
            dma_cptr,
            dest_cptr(7),
        );
        assert!(
            matches!(res, Err(DmaDomainError::UnsupportedBackend(_))),
            "{:?}",
            res
        );
    }
}
