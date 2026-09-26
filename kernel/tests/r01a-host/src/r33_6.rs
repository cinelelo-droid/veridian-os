//! Phase 33.6 (p33/6-corrective): the 33-rev corrective — the SOUND
//! verdict's two minors closed, four notes pinned.
//!
//! - **m-33-1** — `device_claim`'s plan tail is fail-closed:
//!   `MAX_CLAIM_IOMEM_PAGES` (72) is enforced on the WHOLE IoMem set and
//!   every tail push (Interrupt / DeviceDma / DeviceHandle) propagates
//!   `?` — an over-bound record refuses `ClaimError::Failed` with
//!   nothing minted and nothing journaled (never a truncated install
//!   set).
//! - **m-33-2** — `walk_upstream` marks a devtype-7 (PCIe→PCI) first-hop
//!   transit: the endpoint's conventional-PCI segment is authored as the
//!   record's §6.5 `peer_group` (`seg<<16 | bus<<8 | 0xFF` — device field
//!   impossible for a real function), so every function on the bus
//!   co-assigns or blocks. Unreachable on q35 — ECAM shadow fixtures.
//! - **n-33-2** — the `Revoked` bridge arm in `issue_dma_attachment` is
//!   pinned: a stale-gen claim binding refuses; a revoked-then-reclaimed
//!   device admits only at the live generation.
//! - **n-33-3** — the BAR mask-probe masks COMMAND.MSE|BME for the arm
//!   window and restores the full original dword; ordering pinned.
//! - **n-33-4** — `pt_leg`'s inventory lookup is fail-closed typed
//!   absence (miss → journal + skip), not an `u32::MAX` bound sentinel.
//! - **n-33-1** — the 33.5 ledger row's suite count corrected to 2109.

#[cfg(test)]
mod tests {
    use crate::acpi::dmar::{
        DeviceScope as DmarDeviceScope, DeviceScopePath, DmarTable, Drhd, DMAR_SCOPE_TYPE_ENDPOINT,
    };
    use crate::acpi::mcfg::{McfgEntry, McfgTable};
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        CapabilitySpace, ClaimError, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE,
    };
    use crate::dma_domain::DmaDomainObject;
    use crate::mm::pmm::PMM;
    use crate::pci::device::Bdf;
    use crate::pci::{capchain, ecam, topology::PciTopology};
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::broker::policy::{
        IommuAcsEvidence, IommuAssignmentInput, IommuAssignmentReason, IommuAssignmentResult,
        IommuUnsafeCapabilities,
    };
    use crate::platform::broker::{
        BrokerError, DeviceBroker, DeviceLifecycle, DriverInstance, IommuAssignmentPolicy,
        ResourceBundle,
    };
    use crate::platform::device_tree::{
        ChainVerdict, DeviceId, DeviceTree, DeviceType, PlatformDevice,
        Sec65Evidence, DECLARED_DEVICE_NAMESPACE,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::iommu_wiring::{
        author_endpoint_sec65, resolve_protection, EndpointBarProbe, EndpointChainProbe,
        EndpointIrqProbe, EndpointMmioVerdict, EndpointSec65Verdict, FirmwareIommuScope,
        FirmwareIommuUnit, join_iommu_inventory, MAX_MMIO_VERDICTS, MAX_SEC65_VERDICTS,
    };
    use crate::platform::ownership::{self, ClaimRecordState};
    use crate::platform::wiring::{apply_dmar_inventory_with_probes, dmar_endpoint_bdfs};
    use crate::source_pins::read_anchor;
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    // ── claim-side fixtures (r33_3/r33_4b idiom, self-contained) ───

    struct ClaimTablesCleanup;
    impl Drop for ClaimTablesCleanup {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
        }
    }

    /// The private `cap::space::MAX_CLAIM_IOMEM_MINTS` value — pinned
    /// by `r33_6_claim_tail_source_pin` against the source constant.
    /// A-38-1 re-expresses the bound in CHUNKS (mints), not pages.
    const CLAIM_IOMEM_BOUND: usize = 192;

    fn packed(ns: u64, id: u64) -> u64 {
        (ns << 56) | id
    }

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

    /// One platform record declaring `windows` ((phys, len) pairs).
    fn tree_with_windows(id: u64, windows: &[(u64, u64)]) -> &'static DeviceTree<512> {
        let mut device = PlatformDevice::new(
            DeviceId::platform(DECLARED_DEVICE_NAMESPACE, id),
            DeviceType::Generic(0x10),
            DeviceCapabilities::from_bits(0),
            InterruptSource::LegacyIsaLine { line: 0 },
        );
        for (phys, len) in windows {
            device = device.try_with_mmio_window(*phys, *len).expect("window declares");
        }
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(device).expect("device registers");
        Box::leak(Box::new(tree))
    }

    /// `root_bits`-slot caller root (the m-33-1 at-bound case claims 73
    /// caps into itself — a 64-slot root cannot hold the window).
    fn fresh_space_with(
        tree: &'static DeviceTree<512>,
        root_bits: u8,
    ) -> (Box<CapabilitySpace>, u64, Capability) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        ownership::reset_ownership();
        *CLAIM_TEST_DEVICE_TREE.lock() = Some(tree);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(root_bits).expect("root CNode");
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

    // ── broker-side fixtures (r33_4b idiom) ────────────────────────

    const NIC_BDF: (u8, u8, u8) = (0, 2, 0);
    const VBLK_BDF: (u8, u8, u8) = (0, 3, 0);

    fn pci_bdf(bus: u8, device: u8, function: u8) -> PciBdf {
        PciBdf::new(0, bus, device, function).expect("bdf")
    }

    fn dev((bus, device, function): (u8, u8, u8)) -> DeviceId {
        DeviceId::Pci(pci_bdf(bus, device, function))
    }

    fn scope_endpoint(bus: u8, device: u8, function: u8) -> FirmwareIommuScope {
        FirmwareIommuScope {
            bus,
            device,
            function,
            bus_scope: false,
        }
    }

    fn pci_claim_id(bdf: PciBdf) -> u64 {
        ((bdf.bus() as u64) << 16)
            | ((bdf.device() as u64) << 11)
            | ((bdf.function() as u64) << 8)
    }

    fn claim_target(bdf: PciBdf) -> u64 {
        packed(0, pci_claim_id(bdf))
    }

    /// Every endpoint DMAR-covered so each claim mints
    /// `Authority(DeviceDma)` — the r33_4b claim-admission shape.
    fn joined_claim_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        let scopes = [
            scope_endpoint(NIC_BDF.0, NIC_BDF.1, NIC_BDF.2),
            scope_endpoint(VBLK_BDF.0, VBLK_BDF.1, VBLK_BDF.2),
        ];
        let units = [FirmwareIommuUnit {
            segment: 0,
            include_all: false,
            scopes: &scopes,
        }];
        join_iommu_inventory(&mut tree, &units).expect("join");
        Box::leak(Box::new(tree))
    }

    fn broker_manifest() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        for id in [dev(NIC_BDF), dev(VBLK_BDF)] {
            tree.register_device(PlatformDevice::new(
                id,
                DeviceType::Generic(0),
                DeviceCapabilities::from_bits(0),
                InterruptSource::PciMsi {
                    bdf: pci_bdf(NIC_BDF.0, NIC_BDF.1, NIC_BDF.2),
                    message: 0,
                },
            ))
            .unwrap();
        }
        Box::leak(Box::new(tree))
    }

    fn fresh_space() -> (Box<CapabilitySpace>, u64, Capability) {
        let (space, root, caller_cap) = fresh_space_with(joined_claim_tree(), 6);
        (space, root, caller_cap)
    }

    fn add_target_root(space: &mut CapabilitySpace, caller_root: u64, cptr: u64) -> (u64, u64) {
        let target = space.test_create_cnode(5).expect("target CNode");
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        space
            .register_root_profile(target_handle, RootCspaceProfile::Minimal)
            .expect("target profile registers");
        space
            .test_insert_cap(
                caller_root,
                cptr as usize,
                Capability::for_object(CapType::CNode, CapRights::ALL, target_handle),
            )
            .expect("target CNode cap in caller root");
        (target, cptr)
    }

    fn claim_device(
        space: &mut CapabilitySpace,
        caller_cap: &Capability,
        id: DeviceId,
        cptr: u64,
        base_slot: u64,
        anchor_slot: u64,
    ) -> u32 {
        let DeviceId::Pci(target_bdf) = id else {
            unreachable!("PCI fixture");
        };
        let claim_gen = space
            .device_claim(
                caller_cap,
                claim_target(target_bdf),
                cptr,
                base_slot,
                0,
                anchor_slot,
            )
            .expect("claim succeeds");
        assert_eq!(
            ownership::claim_state(&id),
            Some(ClaimRecordState::Live),
            "claim must publish a live ownership record"
        );
        claim_gen
    }

    struct OkDriver;
    impl DriverInstance<16> for OkDriver {
        fn activate(&mut self, _bundle: &mut ResourceBundle<16>) -> Result<(), BrokerError> {
            Ok(())
        }
    }

    /// Provision → bind → activate → revoke: the device lands in
    /// `Revoked` — the n-33-2 arm under test.
    fn drive_to_revoked(broker: &mut DeviceBroker, id: DeviceId) {
        let session = broker.provision_device::<16>(id).unwrap();
        let bound = match broker.bind_driver(session, OkDriver) {
            Ok(b) => b,
            Err((e, _s)) => panic!("bind failed: {e:?}"),
        };
        let active = match broker.activate_device(bound) {
            Ok(a) => a,
            Err((e, _s)) => panic!("activate failed: {e:?}"),
        };
        broker.revoke_device(active).expect("revoke");
        assert_eq!(broker.lifecycle_of(id), Some(DeviceLifecycle::Revoked));
    }

    // ── ECAM shadow fixtures (r33_1 idiom) ─────────────────────────

    const ECAM_BASE: u64 = 0xE000_0000;
    const VENDOR: u32 = 0x8086;

    fn ecam_phys(bdf: Bdf, offset: u16) -> u64 {
        ECAM_BASE
            + ((bdf.bus as u64) << 20)
            + ((bdf.device as u64) << 15)
            + ((bdf.function as u64) << 12)
            + offset as u64
    }

    fn seed(bdf: Bdf, offset: u16, value: u32) {
        let mut shadow = ecam::ECAM_TEST_SHADOW.lock();
        let phys = ecam_phys(bdf, offset);
        if let Some(entry) = shadow.iter_mut().find(|e| e.0 == phys) {
            entry.1 = value;
        } else {
            shadow.push((phys, value)).expect("shadow slot");
        }
    }

    fn mcfg() -> McfgTable {
        let mut entries = heapless::Vec::new();
        entries
            .push(McfgEntry {
                base_address: ECAM_BASE,
                segment_group: 0,
                start_bus: 0,
                end_bus: 0xff,
            })
            .expect("mcfg entry");
        McfgTable { entries }
    }

    fn bdf(bus: u8, device: u8, function: u8) -> Bdf {
        Bdf {
            segment: 0,
            bus,
            device,
            function,
        }
    }

    fn seed_endpoint(bdf: Bdf, pcie_devtype: Option<u8>) {
        seed(bdf, 0x00, 0x1234_0000 | VENDOR);
        seed(
            bdf,
            0x04,
            if pcie_devtype.is_some() {
                0x0010_0000
            } else {
                0
            },
        );
        seed(bdf, 0x08, 0);
        seed(bdf, 0x0C, 0);
        if let Some(devtype) = pcie_devtype {
            seed(bdf, 0x34, 0x40);
            seed(bdf, 0x40, 0x10 | ((devtype as u32) << 20));
        }
    }

    fn seed_bridge(bdf: Bdf, secondary: u8, subordinate: u8, pcie_devtype: Option<u8>) {
        seed(bdf, 0x00, 0x1234_0000 | VENDOR);
        seed(
            bdf,
            0x04,
            if pcie_devtype.is_some() {
                0x0010_0000
            } else {
                0
            },
        );
        seed(bdf, 0x08, 0);
        seed(bdf, 0x0C, 0x0001_0000); // header type 1
        seed(
            bdf,
            0x18,
            (secondary as u32) << 8 | (subordinate as u32) << 16,
        );
        if let Some(devtype) = pcie_devtype {
            seed(bdf, 0x34, 0x40);
            seed(bdf, 0x40, 0x10 | ((devtype as u32) << 20));
        }
    }

    fn enumerate(mcfg: &McfgTable) -> PciTopology {
        let mut topology = PciTopology::new();
        ecam::enumerate_into(mcfg, &mut topology).expect("enumerate");
        topology
    }

    fn endpoint(bdf: Bdf) -> Option<Sec65Evidence> {
        let mcfg = mcfg();
        let topology = enumerate(&mcfg);
        capchain::probe_endpoint(&topology, &mcfg, bdf)
    }

    // ── §6.5 join + claim-path evaluation (r33_1 idiom) ────────────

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

    fn joined_tree(scopes: &[DmarDeviceScope]) -> DeviceTree<512> {
        let mcfg = mcfg();
        let topology = enumerate(&mcfg);
        let probes: Vec<EndpointChainProbe> = scopes
            .iter()
            .filter_map(|scope| {
                capchain::probe_endpoint(
                    &topology,
                    &mcfg,
                    bdf(scope.bus, scope.device, scope.function),
                )
                .map(|evidence| EndpointChainProbe {
                    bdf: pci_bdf(scope.bus, scope.device, scope.function),
                    evidence,
                })
            })
            .collect();
        let mut tree = DeviceTree::<512>::new();
        let mut table = dmar_table();
        push_drhd(&mut table, scopes);
        let mut verdicts: heapless::Vec<(PciBdf, EndpointSec65Verdict), MAX_SEC65_VERDICTS> =
            heapless::Vec::new();
        let mut mmio_verdicts: heapless::Vec<(PciBdf, EndpointMmioVerdict), MAX_MMIO_VERDICTS> =
            heapless::Vec::new();
        let irq_probes: [EndpointIrqProbe; 0] = [];
        let bar_probes: [EndpointBarProbe; 0] = [];
        apply_dmar_inventory_with_probes(
            &mut tree,
            &table,
            &irq_probes,
            &bar_probes,
            &[],
            &mut heapless::Vec::new(),
            &mut mmio_verdicts,
        )
        .expect("join must succeed");
        author_endpoint_sec65(
            &mut tree,
            dmar_endpoint_bdfs(&table).as_slice(),
            probes.as_slice(),
            &mut verdicts,
        );
        tree
    }

    /// The claim arm's assembly verbatim — `sec65_assignment` → policy.
    fn evaluate_like_claim(tree: &DeviceTree<512>, bdf: PciBdf) -> IommuAssignmentResult {
        let device_id = DeviceId::Pci(bdf);
        let coverage = resolve_protection(tree, &device_id);
        let iommu_unit = tree.resolve_device_iommu(&device_id);
        let rmrr_covered = tree.rmrr_covers(&device_id);
        let sec65 = tree.sec65_assignment(&device_id);
        IommuAssignmentPolicy::evaluate(&IommuAssignmentInput {
            device_id,
            bdf: Some(bdf),
            coverage,
            iommu_unit,
            downstream_port_translates_p2p: sec65.downstream_port_translates_p2p,
            acs: IommuAcsEvidence {
                peer_forwarding_disabled: sec65.acs_peer_forwarding_disabled,
            },
            peer_group: sec65.peer_group,
            peer_group_members_assigned: false,
            unsafe_capabilities: IommuUnsafeCapabilities {
                sriov_enabled: sec65.unsafe_caps.sriov_enabled,
                ari_enabled: sec65.unsafe_caps.ari_enabled,
                ats_enabled: sec65.unsafe_caps.ats_enabled,
                pri_enabled: sec65.unsafe_caps.pri_enabled,
                pasid_enabled: sec65.unsafe_caps.pasid_enabled,
            },
            rmrr_covered,
            identity_map_policy: false,
        })
    }

    // ── m-33-1: the claim tail is fail-closed ──────────────────────

    /// A record whose windows need more than `MAX_CLAIM_IOMEM_MINTS`
    /// mints refuses — typed `ClaimError::Failed`, nothing minted,
    /// nothing journaled. (A-38-1: page-aligned phys → one mint per
    /// page, so 193 pages = 193 mints > 192.)
    #[test]
    fn r33_6_over_bound_iomem_decl_refuses_all_or_nothing() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let id = DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 41);
        let tree = tree_with_windows(41, &[(0xC10A_0000, 193 * 4096)]);
        let (mut space, root, caller_cap) = fresh_space_with(tree, 7);

        let result = space.device_claim(&caller_cap, packed(1, 41), 0, 10, 0, 120);
        assert_eq!(
            result,
            Err(ClaimError::Failed),
            "over-bound IoMem set refuses — no partial claim"
        );
        for slot in 10..90 {
            assert!(
                space.test_slot_cap(root, slot).is_none(),
                "slot {slot}: refusal must mint no caps"
            );
        }
        assert!(
            space.test_slot_cap(root, 120).is_none(),
            "refusal mints no anchor"
        );
        assert_eq!(
            ownership::claim_state(&id),
            None,
            "journal honest: no ownership record on a refused claim"
        );
        assert_eq!(ownership::owner_of(&id), None);
    }

    /// The bound is on the WHOLE IoMem set: two windows that each fit
    /// alone (100 mints ≤ 192) sum over the budget (200 > 192) and
    /// refuse. Page-aligned bases keep every mint a 4 KiB chunk.
    #[test]
    fn r33_6_iomem_bound_covers_the_whole_set() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let id = DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 42);
        let tree = tree_with_windows(
            42,
            &[(0xC10A_0000, 100 * 4096), (0xC20B_0000, 100 * 4096)],
        );
        let (mut space, root, caller_cap) = fresh_space_with(tree, 8);

        assert_eq!(
            space.device_claim(&caller_cap, packed(1, 42), 0, 10, 0, 250),
            Err(ClaimError::Failed),
            "200 mints across two windows exceed the named 192-mint set bound"
        );
        for slot in 10..90 {
            assert!(space.test_slot_cap(root, slot).is_none());
        }
        assert_eq!(ownership::claim_state(&id), None);
    }

    /// AT the bound the claim succeeds and the tail mints in full:
    /// 192 per-page IoMem caps (A-38-1 counts mints — a page-aligned
    /// window mints per-page) then the VirtioDevice handle — the
    /// window never shrinks to fit.
    #[test]
    fn r33_6_at_bound_claim_installs_the_full_tail() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let id = DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 43);
        let tree =
            tree_with_windows(43, &[(0xC10A_0000, CLAIM_IOMEM_BOUND as u64 * 4096)]);
        let (mut space, root, caller_cap) = fresh_space_with(tree, 8);

        let claim_gen = space
            .device_claim(&caller_cap, packed(1, 43), 0, 10, 0, 250)
            .expect("a claim at the bound admits");
        assert_eq!(
            ownership::claim_state(&id),
            Some(ClaimRecordState::Live),
            "the accepted claim journals Live at gen {claim_gen}"
        );
        for slot in 10..10 + CLAIM_IOMEM_BOUND {
            let cap = space.test_slot_cap(root, slot).expect("IoMem cap at bound");
            assert_eq!(cap.cap_type, CapType::IoMem, "slot {slot}");
        }
        let handle = space
            .test_slot_cap(root, 10 + CLAIM_IOMEM_BOUND)
            .expect("DeviceHandle trails the IoMem set");
        assert_eq!(handle.cap_type, CapType::VirtioDevice);
        assert!(
            space.test_slot_cap(root, 11 + CLAIM_IOMEM_BOUND).is_none(),
            "the install set ends at the handle — nothing extra minted"
        );
        // The anchor carries the BROKER_FACING authority (claim parent).
        let anchor = space.test_slot_cap(root, 250).expect("anchor cap");
        assert_eq!(anchor.cap_type, CapType::Authority);
    }

    /// Source pin: no `let _ = plan.push` survives in `device_claim` —
    /// every mint step propagates `ClaimError` on bound hit.
    #[test]
    fn r33_6_claim_tail_source_pin() {
        let src = flat(&read_anchor("kernel/src/cap/space.rs"));
        assert!(
            !src.contains("let_=plan.push"),
            "every claim plan push must propagate — no discard idiom"
        );
        assert!(
            (src.contains("MAX_CLAIM_IOMEM_MINTS:usize=192")
                || src.contains("MAX_CLAIM_IOMEM_MINTS:usize=veridian_shared::ddenv::CLAIM_IOMEM_MINT_BUDGETasusize")), /* Re-aim (m38-2): budget aliases the shared contract */
            "CLAIM_IOMEM_BOUND tracks the named constant (38.1: mints, not pages)"
        );
        assert!(
            src.contains("mmio_mints>MAX_CLAIM_IOMEM_MINTS"),
            "the named mint bound is enforced on the whole set"
        );
        assert!(
            src.contains("plan.push(ClaimSlot::DeviceHandle{handoff_index}).map_err(|_|ClaimError::Failed)?"),
            "the tail handle push propagates"
        );
    }

    // ── m-33-2: conventional-PCI segment peer grouping ─────────────

    /// devtype-7 transit: every function on the bridge's conventional
    /// secondary bus is authored into ONE peer group — the segment key
    /// `seg<<16|bus<<8|0xFF` — since same-bus P2P completes below the
    /// IOMMU.
    #[test]
    fn r33_6_conventional_segment_clusters_as_one_peer_group() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        // PCIe→PCI bridge on bus 0; its secondary is conventional bus 1.
        seed_bridge(bdf(0, 3, 0), 1, 1, Some(0x7));
        seed_endpoint(bdf(1, 0, 0), None); // conventional fn
        seed_endpoint(bdf(1, 1, 0), None); // same segment, another device

        const SEGMENT_KEY: u64 = (1 << 8) | 0xFF; // seg 0, bus 1
        let first = endpoint(bdf(1, 0, 0)).expect("probed");
        assert_eq!(first.verdict, ChainVerdict::RootComplexIntegrated);
        assert_eq!(first.acs_peer_forwarding_disabled, Some(true));
        assert_eq!(
            first.peer_group,
            Some(SEGMENT_KEY),
            "m-33-2: the conventional segment is the peer group"
        );
        let second = endpoint(bdf(1, 1, 0)).expect("probed");
        assert_eq!(
            second.peer_group,
            Some(SEGMENT_KEY),
            "every function on the bus shares fate — one group key"
        );
    }

    /// The claim path consumes the authored group: with the sibling
    /// unassigned, the §6.5 predicate blocks co-assignment.
    #[test]
    fn r33_6_conventional_segment_blocks_claim_without_co_assignment() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_bridge(bdf(0, 3, 0), 1, 1, Some(0x7));
        seed_endpoint(bdf(1, 0, 0), None);
        seed_endpoint(bdf(1, 1, 0), None);

        let scopes = [raw_endpoint(1, 0, 0), raw_endpoint(1, 1, 0)];
        let tree = joined_tree(&scopes);
        assert_eq!(
            evaluate_like_claim(&tree, pci_bdf(1, 0, 0)),
            IommuAssignmentResult::Blocked(IommuAssignmentReason::PeerGroupNotCoAssigned),
            "a conventional-bus function may only co-assign with its segment"
        );
        assert_eq!(
            evaluate_like_claim(&tree, pci_bdf(1, 1, 0)),
            IommuAssignmentResult::Blocked(IommuAssignmentReason::PeerGroupNotCoAssigned)
        );
    }

    /// Genuinely-PCIe transit stays unmarked: a PCI→PCIe bridge's
    /// (devtype-8) secondary IS PCIe — the endpoint below it keeps the
    /// multifunction-only clustering.
    #[test]
    fn r33_6_pcie_transit_does_not_mark_a_peer_group() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_bridge(bdf(0, 3, 0), 1, 1, Some(0x8)); // PCI→PCIe
        seed_endpoint(bdf(1, 0, 0), Some(0x0)); // PCIe endpoint

        let evidence = endpoint(bdf(1, 0, 0)).expect("probed");
        assert_eq!(evidence.verdict, ChainVerdict::RootComplexIntegrated);
        assert_eq!(
            evidence.peer_group, None,
            "a PCIe segment is not a shared-fate group — only the
             conventional bus below a devtype-7 bridge is"
        );
    }

    /// A devtype-7 transit deeper upstream describes a bus the endpoint
    /// does NOT sit on — it must not mark the record.
    #[test]
    fn r33_6_upstream_devtype7_marks_only_the_covered_bus() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ecam::ECAM_TEST_SHADOW.lock().clear();
        // Endpoint on PCIe bus 3 under a switch USP on bus 2; a devtype-7
        // bridge on bus 1 serves conventional bus 2's OTHER functions.
        seed_bridge(bdf(2, 5, 0), 3, 3, Some(0x5)); // USP claims bus 3
        seed_bridge(bdf(1, 0, 0), 2, 3, Some(0x7)); // devtype-7 claims bus 2
        seed_endpoint(bdf(3, 0, 0), Some(0x0));

        let evidence = endpoint(bdf(3, 0, 0)).expect("probed");
        assert_eq!(
            evidence.peer_group, None,
            "the endpoint is not on the conventional bus — no group"
        );
        // bus 3 → USP transit → bus 2 → devtype-7 transit → bus 1 →
        // unclaimed non-root bus: the chain breaks at the devtype-7.
        assert_eq!(
            evidence.verdict,
            ChainVerdict::ChainBreak {
                at: pci_bdf(1, 0, 0)
            }
        );
    }

    // ── n-33-2: the Revoked bridge arm ─────────────────────────────

    /// Revoked + live claim: a stale-gen binding refuses; the live
    /// generation admits — generation-exactness on the Revoked arm.
    #[test]
    fn r33_6_revoked_arm_refuses_stale_gen_admits_live() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_target, cptr) = add_target_root(&mut space, root, 10);

        let vblk = dev(VBLK_BDF);
        let vblk_gen = claim_device(&mut space, &caller_cap, vblk, cptr, 16, 6);

        let mut broker = DeviceBroker::new(broker_manifest());
        drive_to_revoked(&mut broker, vblk);

        let mut domain = DmaDomainObject::new(1).unwrap();
        domain.claim_binding = Some((vblk, vblk_gen + 1));
        assert!(
            matches!(
                broker.issue_dma_attachment(vblk, &domain, domain.broker_token()),
                Err(BrokerError::InvalidStateTransition)
            ),
            "Revoked + stale-gen claim binding refuses"
        );
        domain.claim_binding = Some((vblk, vblk_gen));
        broker
            .issue_dma_attachment(vblk, &domain, domain.broker_token())
            .expect("Revoked + live-gen same-owner claim admits");
    }

    /// Revoked-then-reclaimed: the claim dies with its anchor, the
    /// re-claim mints a fresh generation, and only the LIVE generation
    /// admits on the Revoked arm.
    #[test]
    fn r33_6_revoked_then_reclaimed_admits_only_live_gen() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_target, cptr) = add_target_root(&mut space, root, 10);

        let vblk = dev(VBLK_BDF);
        let gen1 = claim_device(&mut space, &caller_cap, vblk, cptr, 16, 6);

        let mut broker = DeviceBroker::new(broker_manifest());
        drive_to_revoked(&mut broker, vblk);

        // The claim dies: anchor revoke sweeps the window and releases
        // ownership; the re-claim mints a fresh generation.
        space.revoke_cap_in_slot(root, 6).expect("anchor revoke");
        assert_eq!(ownership::claim_state(&vblk), None);
        let gen2 = claim_device(&mut space, &caller_cap, vblk, cptr, 16, 6);
        assert_ne!(gen2, gen1, "re-claim mints a fresh generation");

        let mut domain = DmaDomainObject::new(1).unwrap();
        domain.claim_binding = Some((vblk, gen1));
        assert!(
            matches!(
                broker.issue_dma_attachment(vblk, &domain, domain.broker_token()),
                Err(BrokerError::InvalidStateTransition)
            ),
            "the dead generation never re-admits"
        );
        domain.claim_binding = Some((vblk, gen2));
        broker
            .issue_dma_attachment(vblk, &domain, domain.broker_token())
            .expect("the live generation admits on the Revoked arm");
    }

    // ── n-33-3: mask-probe ordering (source pin) ───────────────────

    /// The BAR probe must hold COMMAND.MSE|BME masked for the whole
    /// arm/probe/restore window and restore the full original dword —
    /// an all-ones arm under live decode is a bus-facing write.
    #[test]
    fn r33_6_mask_probe_masks_command_for_the_arm_window() {
        let src = flat(&read_anchor("kernel/src/main.rs"));
        let at = src
            .find("fncollect_endpoint_bar_probes(")
            .expect("collector present");
        let body = &src[at..at + 12000];
        let cmd_read = body
            .find("read_config_dword(entry,pci_bdf,COMMAND_DWORD_OFFSET)")
            .expect("command dword read");
        let mask_write = body
            .find("COMMAND_DWORD_OFFSET,command&!COMMAND_MSE_BME")
            .expect("MSE|BME masked before arming");
        let arm = body
            .find("offset,0xFFFF_FFFF")
            .expect("all-ones arm write");
        let bar_restore = body
            .find("offset,bars[index]")
            .expect("BARs restored");
        let cmd_restore = body
            .find("COMMAND_DWORD_OFFSET,command,")
            .expect("full command dword restored");
        assert!(
            cmd_read < mask_write && mask_write < arm,
            "mask COMMAND.MSE|BME BEFORE the all-ones arm"
        );
        assert!(
            arm < bar_restore && bar_restore < cmd_restore,
            "restore BARs, then the full original command dword"
        );
    }

    // ── n-33-4: pt_leg inventory lookup fails closed ───────────────

    /// The `inventory_mmio` lookup must be typed absence — a miss
    /// journals and skips, never unwrapping into an `u32::MAX` bound.
    #[test]
    fn r33_6_pt_leg_inventory_lookup_is_typed_absence() {
        let src = flat(&read_anchor("vmm_smoke/src/pt_leg.rs"));
        assert!(
            src.contains("letSome(bound)=cs.inventory_mmio"),
            "the bound is a typed Option — absence is not a sentinel"
        );
        assert!(
            src.contains("inventorymissbase=0x"),
            "a miss journals the unadvertised BAR"
        );
        assert!(
            !src.contains(".unwrap_or(u32::MAX);"),
            "no u32::MAX bound sentinel survives the lookup"
        );
    }
}
