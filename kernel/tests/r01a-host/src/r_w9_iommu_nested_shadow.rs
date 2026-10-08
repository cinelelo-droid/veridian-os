//! w9-iommu-nested-shadow — the A-D1-11 named deferred residual
//! 'nested/shadow programming': row 84's `SYS_SHAREDFRAME_DMA_PROGRAM`
//! coverage gains a shadowed first-level leg on nested-capable
//! coverage.
//!
//! This rig's emulated VT-d reports `ECAP.NEST=0`/`ECS=0` — real
//! nested-program hardware semantics are NOT representable, so the
//! lane lands the shadow-table record + door surface per the mission's
//! honest-parked clause: `DmaDomain.fl_mappings` is the record-class
//! ledger a first-level arm would program, gated on every covering
//! unit's `ECAP.NEST && ECAP.ECS`; the leaf-write/context-entry arm is
//! named parked, never fabricated.
//!
//! Pin legs: (a) TRACK-U census + END-row; (b) the `map_fl` gate
//! battery on a local manager — bounds, state, capability, authority,
//! gva-overlap, capacity — `map_iova`'s ladder verbatim; (c) the
//! door-level plant through `sharedframe_dma_program` +
//! `sharedframe_map` on a staged nested-capable fixture, and the
//! byte-identical second-level-only path on incapable coverage;
//! (d) the drains — unbind, window unmap, claim-fail, protect narrow
//! re-plant; (e) the refusal battery through the door; (f)
//! source-shape pins; (g) census/bookkeeping.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::DmaDomainError;
    use crate::iommu::intel_caps::VtdUnitCaps;
    use crate::iommu::{
        DmaDomain, DmaDomainId, DmaDomainState, DmaPerms, FlMapping, Gpa, Gva, IommuBackendKind,
        IommuError, IommuManager, IommuUnit,
    };
    use crate::mm::address::PhysAddr;
    use crate::mm::vmm;
    use crate::pci::device::Bdf;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::virtio::handoff::register_device;
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const IOMMU_RS: &str = "kernel/src/iommu/mod.rs";
    const DOMAIN_RS: &str = "kernel/src/iommu/domain.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const CONTRACT_MD: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const TCB_MD: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const LANE_DOC: &str = "docs/tracku/W9_IOMMU_NESTED_SHADOW.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w9-iommu-nested-shadow.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const USER_VA2: u64 = 0x0000_0040_1000;
    const GPA_BASE: u64 = 0x1000;
    const FRAME_SLOT: usize = 1;
    const FRAME_PHYS: u64 = 0x1_0000_0000 + (FRAME_SLOT as u64) * 0x1000;
    /// The anchor member: segment 0, bus 0, device 6, fn 0 — packed
    /// `seg<<16 | bus<<8 | dev<<3 | fn` = 0x30.
    const DEV_BDF: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 6,
        function: 0,
    };
    const BOUND_DID: u16 = 3;

    /// A CAP register fixture: ND=6 (16-bit DIDs), SAGAW bit 2
    /// (48-bit/4-level) inside a 48-bit MGAW — `VtdUnitCaps::probe`
    /// resolves aw=2.
    const UNIT_CAP: u64 = 0x002F_0406;
    /// This rig's emulated VT-d ECAP verbatim — NEST(26)=0, ECS(24)=0:
    /// the coverage the door's second-level-only path must be
    /// byte-identical on.
    const ECAP_BASE: u64 = 0x00F0_0F4A;
    /// The same ECAP with the nested arm's conjuncts — ECS(24) +
    /// NEST(26): the coverage the first-level leg engages on.
    const ECAP_NESTED: u64 = ECAP_BASE | (1 << 24) | (1 << 26);

    /// The live manager is global — reset on entry AND drop so a
    /// staged nested-capable domain never bleeds into a sibling pin's
    /// door consult.
    struct FlFixture;
    impl FlFixture {
        fn setup() -> Self {
            crate::iommu::test_reset_iommu_manager();
            FlFixture
        }
    }
    impl Drop for FlFixture {
        fn drop(&mut self) {
            crate::iommu::test_reset_iommu_manager();
        }
    }

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
        vmm::reset_vspaces();
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        for slot in table.iter_mut() {
            *slot = None;
        }
        drop(table);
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

    fn model_vm_family(space: &mut CapabilitySpace, root: u64, destination: u64) -> (u64, u64) {
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        let _ = space
            .vm_create(
                crate::cnode_h(&*space, root),
                dest_cptr(4),
                2,
                5,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("model vm create");
        assert_eq!(
            space.vcpu_create(crate::cnode_h(&*space, root), dest_cptr(5), 2, 7),
            Ok(0)
        );
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");
        let gmem_id = space.test_slot_cap(destination, 8).unwrap().object_ref;
        (gmem_id, dest_cptr(8))
    }

    /// Back `pages` gmem slots starting at GPA_BASE — derive's
    /// committed-coverage loop requires every window page. `base_slot`
    /// is the root-cnode slot run the frame caps land in (root slot 0
    /// is the self-cap and slot 2 the destination cptr's resolver).
    fn backed_gmem_pages(
        space: &mut CapabilitySpace,
        root: u64,
        gmem_cptr: u64,
        base_slot: usize,
        pages: usize,
    ) -> u64 {
        let mut first = 0;
        for page in 0..pages {
            let frame_id = space
                .test_create_frame(root, base_slot + page)
                .expect("backing frame");
            if page == 0 {
                first = frame_id;
            }
            space
                .gmem_map(
                    crate::cnode_h(&*space, root),
                    gmem_cptr,
                    (base_slot + page) as u64,
                    GPA_BASE + page as u64 * 0x1000,
                    crate::syscall::GMAP_PERM_READ as u8,
                )
                .expect("gmem commit");
        }
        first
    }

    fn backed_gmem(space: &mut CapabilitySpace, root: u64, gmem_cptr: u64) -> u64 {
        backed_gmem_pages(space, root, gmem_cptr, FRAME_SLOT, 1)
    }

    /// A `pages`-page window at GPA_BASE — the pin's install span.
    fn derived_window(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        gmem_cptr: u64,
        slot: u64,
        pages: u64,
    ) -> (u64, u64) {
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, slot as usize, GPA_BASE, pages)
            .expect("sharedframe derive");
        let sf_id = space
            .test_slot_cap(destination, slot as usize)
            .unwrap()
            .object_ref;
        (sf_id, dest_cptr(slot))
    }

    fn minted_domain(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        slot: u64,
    ) -> (u64, u64, ObjectHandle) {
        let root_h = crate::cnode_h(&*space, root);
        let domain_id = space
            .dma_domain_create(root_h, dest_cptr(4), 2, slot as usize)
            .expect("dma domain create");
        let cap = space
            .test_slot_cap(destination, slot as usize)
            .expect("domain cap");
        assert_eq!(cap.cap_type, CapType::DmaDomain);
        assert!(cap.has_right(CapRights::WRITE));
        (
            domain_id,
            dest_cptr(slot),
            ObjectHandle {
                id: cap.object_ref,
                generation: cap.object_gen,
            },
        )
    }

    /// Register `bdf` as a VirtioDevice and install its READ cap into
    /// `destination` slot `slot` — the `SYS_DMA_ATTACH_DEVICE`@64
    /// selector convention the w6/w7 pin family carries.
    fn device_cap(space: &mut CapabilitySpace, destination: u64, slot: u64, bdf: Bdf) -> u64 {
        let mut dev = create_mock_device();
        dev.bdf = bdf;
        let handle = register_device(
            dev,
            create_mock_authority(),
            create_broker_mmio_grant(),
            bdf,
        )
        .expect("register virtio device");
        space
            .test_insert_cap(
                destination,
                slot as usize,
                Capability::new(CapType::VirtioDevice, CapRights::READ, handle),
            )
            .expect("device cap");
        dest_cptr(slot)
    }

    /// The stamped-domain fixture (w6 grammar verbatim — pins stamp
    /// the DID directly; the attach test-arm never writes one).
    fn stamped(space: &mut CapabilitySpace, dom_id: u64) {
        space.dma_domain_object_mut(dom_id).unwrap().iommu_domain = Some(BOUND_DID);
    }

    /// The model's member stamp: the handoff entry carries the bound
    /// DID, standing in for the production arm's live assignment.
    fn stamped_member(bdf: Bdf) {
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        let mut stamped = false;
        for entry in table.iter_mut().flatten() {
            if entry.bdf == bdf {
                entry.iommu_domain = Some(crate::iommu::DmaDomainId(BOUND_DID));
                stamped = true;
            }
        }
        assert!(stamped);
    }

    /// A covering Intel unit over the anchor bdf — `nested` toggles
    /// ECAP.NEST|ECS; `probe` resolves the recorded caps verbatim.
    fn covering_unit(nested: bool) -> IommuUnit {
        let mut unit = IommuUnit::new(IommuBackendKind::IntelVtd, 0, 0xFED9_0000, false);
        unit.add_scope_device(DEV_BDF);
        unit.intel_caps =
            crate::iommu::intel_caps::probe(UNIT_CAP, if nested { ECAP_NESTED } else { ECAP_BASE });
        unit
    }

    /// The staged manager-side posture the door's FL leg consults: a
    /// `GuestCandidate` domain with bound authority over `[gpa, gpa+len)`,
    /// the anchor bdf assigned, and `unit` claiming it.
    fn staged_did(len: u64, unit: IommuUnit) {
        crate::iommu::test_open_guest_domain(DmaDomainId(BOUND_DID), GPA_BASE, len);
        crate::iommu::test_assign_device(DmaDomainId(BOUND_DID), DEV_BDF);
        crate::iommu::test_install_iommu_unit(unit);
    }

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<String>()
    }

    /// (a) TRACK-U `| ` census on this branch: this lane's END row.
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */
            /* Re-aim (w9-iommu-nested-shadow): +1 lane END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted (+1: this lane's END row)"
         /* heal (w25-heal-derived, r_w9_iommu_nested_shadow::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w9-iommu-nested-shadow |") || successor_admits(last_row));
    }

    /// (b) The `map_fl` gate battery on a local manager — `map_iova`'s
    /// ladder verbatim: bounds → state → capability → authority →
    /// gva-overlap → capacity-first record.
    #[test]
    fn map_fl_gate_battery() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = FlFixture::setup();
        let did = DmaDomainId(1);
        let rw = DmaPerms {
            read: true,
            write: true,
        };

        // Bounds — unaligned gva refuses before any state consult.
        let mut manager = IommuManager::new();
        assert!(matches!(
            manager.map_fl(did, Gva(0x801), Gpa(0x1000), 4096, rw),
            Err(IommuError::AddressOverflow)
        ));

        // State: Blocked → PermissionDenied; ReadOnlyProbe →
        // UnsupportedMapping — verbatim `map_iova`.
        manager
            .domains
            .push(DmaDomain::new(did, DmaDomainState::Blocked, None))
            .expect("domain slot");
        assert!(matches!(
            manager.map_fl(did, Gva(0x1000), Gpa(0x1000), 4096, rw),
            Err(IommuError::PermissionDenied)
        ));
        manager.domains[0].state = DmaDomainState::ReadOnlyProbe;
        assert!(matches!(
            manager.map_fl(did, Gva(0x1000), Gpa(0x1000), 4096, rw),
            Err(IommuError::UnsupportedMapping)
        ));

        // Capability: a GuestCandidate whose coverage carries no
        // first-level arm refuses — no assignments, then assigned but
        // non-nested coverage, then the capable unit.
        manager.domains[0].state = DmaDomainState::GuestCandidate;
        assert!(!manager.domain_fl_capable(&manager.domains[0]));
        assert!(matches!(
            manager.map_fl(did, Gva(0x1000), Gpa(0x1000), 4096, rw),
            Err(IommuError::UnsupportedIommu)
        ));
        manager.attach_device(did, DEV_BDF).expect("attach");
        manager.units.push(covering_unit(false)).expect("unit slot");
        assert!(!manager.domain_fl_capable(&manager.domains[0]));
        assert!(matches!(
            manager.map_fl(did, Gva(0x1000), Gpa(0x1000), 4096, rw),
            Err(IommuError::UnsupportedIommu)
        ));
        manager.units.clear();
        manager.units.push(covering_unit(true)).expect("unit slot");
        assert!(manager.domain_fl_capable(&manager.domains[0]));

        // Authority: no bound authority → PermissionDenied.
        assert!(matches!(
            manager.map_fl(did, Gva(0x1000), Gpa(0x1000), 4096, rw),
            Err(IommuError::PermissionDenied)
        ));

        // Bound authority covering the span — the record plants.
        use crate::platform::broker::authority::{
            DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity,
            DmaBufferKind, DmaDomainAuthority, DmaDomainGeneration, DmaDomainId as BrokerDomainId,
            DmaDomainToken, DmaPermissions, MemoryDomainId,
        };
        let domain_token = DmaDomainToken::new(
            BrokerDomainId::new(u64::from(did.0)).expect("nonzero domain id"),
            DmaDomainGeneration::initial(),
        );
        let attachment = DeviceAttachmentToken::new(
            DeviceAttachmentId::new(u64::from(did.0)).expect("nonzero attach id"),
            DeviceAttachmentGeneration::initial(),
            DeviceAttachmentGeneration::initial(),
            domain_token,
            DeviceIdentity::new(1, u64::from(did.0)).expect("nonzero device identity"),
        );
        let mut authority =
            DmaDomainAuthority::<{ crate::iommu::MAX_AUTHORITY_RANGES }>::new_for_test(
                MemoryDomainId::allocate().expect("memory domain id"),
                domain_token,
                attachment,
            )
            .expect("matching binds");
        authority
            .add_range(
                GPA_BASE,
                5 * 4096,
                DmaPermissions {
                    read: true,
                    write: true,
                },
                DmaBufferKind::Pinned,
            )
            .expect("authority range");
        manager.domains[0].bind_authority(authority);

        assert_eq!(
            manager.map_fl(did, Gva(USER_VA), Gpa(GPA_BASE), 4096, rw),
            Ok(())
        );
        assert_eq!(
            manager.domains[0].fl_mappings.as_slice(),
            &[FlMapping {
                gva: Gva(USER_VA),
                gpa: Gpa(GPA_BASE),
                len: 4096,
                perms: rw,
            }]
        );

        // gva-overlap → AlreadyMapped; same gpa under a second gva is
        // legal nesting, not a conflict.
        assert!(matches!(
            manager.map_fl(did, Gva(USER_VA), Gpa(GPA_BASE + 0x1000), 4096, rw),
            Err(IommuError::AlreadyMapped)
        ));
        assert_eq!(
            manager.map_fl(did, Gva(USER_VA2), Gpa(GPA_BASE), 4096, rw),
            Ok(())
        );

        // Capacity-first — the bound is MAX_DMA_FL_MAPPINGS (4); a
        // fifth distinct gva refuses before the record mutates.
        assert_eq!(
            manager.map_fl(did, Gva(0x8000), Gpa(GPA_BASE + 0x1000), 4096, rw),
            Ok(())
        );
        assert_eq!(
            manager.map_fl(did, Gva(0x9000), Gpa(GPA_BASE + 0x2000), 4096, rw),
            Ok(())
        );
        assert!(matches!(
            manager.map_fl(did, Gva(0xA000), Gpa(GPA_BASE + 0x3000), 4096, rw),
            Err(IommuError::CapacityFull)
        ));
        assert_eq!(manager.domains[0].fl_mappings.len(), 4);

        // Drain-by-record keyed (gpa, len) — F-IOMMU-1-13 verbatim:
        // neither capability nor authority consulted; absent → None.
        let drained = manager
            .unmap_fl(did, Gpa(GPA_BASE + 0x2000), 4096)
            .expect("unmap");
        assert_eq!(
            drained,
            Some(FlMapping {
                gva: Gva(0x9000),
                gpa: Gpa(GPA_BASE + 0x2000),
                len: 4096,
                perms: rw,
            })
        );
        assert_eq!(
            manager.unmap_fl(did, Gpa(GPA_BASE + 0x2000), 4096),
            Ok(None)
        );
        assert_eq!(manager.domains[0].fl_mappings.len(), 3);

        // Domain absent → DomainNotFound before any consult.
        assert!(matches!(
            manager.map_fl(DmaDomainId(9), Gva(0x1000), Gpa(0x1000), 4096, rw),
            Err(IommuError::DomainNotFound)
        ));
    }

    /// (c) The program door plants the shadowed first-level record on
    /// nested-capable coverage — program first (no installs → no
    /// records), then a live install commits its `gva -> gpa` twin at
    /// map; the re-program idempotent arm absorbs `AlreadyMapped`.
    #[test]
    fn program_door_plants_fl_twin() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = FlFixture::setup();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9, 1);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0)
            .expect("bind");
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11, DEV_BDF);
        stamped_member(DEV_BDF);
        staged_did(4096, covering_unit(true));
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        // Program with no installs — the SL twin's coverage; no FL
        // record exists to plant.
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        assert!(crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).is_empty());
        assert!(crate::iommu::domain_fl_capable(DmaDomainId(BOUND_DID)));

        // The map commit leg plants the FL twin through the recorded
        // device-set.
        let hpa = space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map on programmed window");
        assert_eq!(hpa, FRAME_PHYS);
        let fl = crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID));
        assert_eq!(fl.len(), 1);
        assert_eq!(
            fl[0],
            FlMapping {
                gva: Gva(USER_VA),
                gpa: Gpa(GPA_BASE),
                len: 4096,
                perms: DmaPerms {
                    read: true,
                    write: false
                },
            }
        );

        // Re-program is idempotent: the live install counts, the
        // AlreadyMapped arm keeps exactly one record.
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(1)
        );
        assert_eq!(
            crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).len(),
            1
        );
    }

    /// (c′) Coverage without the first-level arm takes the
    /// second-level-only path byte-identically — this rig's own ECAP
    /// shape — and an out-of-band `map_domain_fl` fails closed.
    #[test]
    fn noncapable_coverage_second_level_only() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = FlFixture::setup();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9, 1);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0)
            .expect("bind");
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11, DEV_BDF);
        stamped_member(DEV_BDF);
        // Assigned and covered — but the unit reports no NEST arm.
        staged_did(4096, covering_unit(false));
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        assert!(!crate::iommu::domain_fl_capable(DmaDomainId(BOUND_DID)));
        assert!(matches!(
            crate::iommu::map_domain_fl(
                DEV_BDF,
                DmaDomainId(BOUND_DID),
                Gva(USER_VA),
                Gpa(GPA_BASE),
                4096,
                DmaPerms {
                    read: true,
                    write: false
                },
            ),
            Err(IommuError::UnsupportedIommu)
        ));

        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        let hpa = space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map on non-nested coverage");
        assert_eq!(hpa, FRAME_PHYS);
        assert!(crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).is_empty());
        let domain = space.dma_domain_object(dom_id).expect("domain");
        assert!(domain
            .mappings
            .iter()
            .any(|m| m.iova == GPA_BASE && m.len == 4096));
    }

    /// (d1) The unbind drain — FL twins retire by `(gpa, len)` in the
    /// same hold, then the program proof clears.
    #[test]
    fn unbind_drains_fl_twin() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = FlFixture::setup();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9, 1);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0)
            .expect("bind");
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11, DEV_BDF);
        stamped_member(DEV_BDF);
        staged_did(4096, covering_unit(true));
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0)
            .expect("program");
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("install");
        assert_eq!(
            crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).len(),
            1
        );

        assert_eq!(space.sharedframe_dma_unbind(root_h, sf_cptr, 0, 0), Ok(1));
        assert!(crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).is_empty());
        assert_eq!(
            space
                .sharedframe_object(sf_id)
                .unwrap()
                .dma_programmed_devices(),
            [None, None, None, None]
        );
    }

    /// (d2) The window-unmap sweep drains the FL twin through
    /// `drop_shared_dma_record` — the same `(gpa, len)` key.
    #[test]
    fn unmap_drains_fl_twin() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = FlFixture::setup();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9, 1);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0)
            .expect("bind");
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11, DEV_BDF);
        stamped_member(DEV_BDF);
        staged_did(4096, covering_unit(true));
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0)
            .expect("program");
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("install");
        assert_eq!(
            crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).len(),
            1
        );

        assert_eq!(space.sharedframe_unmap(root_h, sf_cptr), Ok(1));
        assert!(crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());
    }

    /// (d3) A protect narrow re-plants the FL twin at the narrowed
    /// word — the `narrow_shared_dma_claim` drain+replant leg.
    #[test]
    fn narrow_replants_fl_twin() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = FlFixture::setup();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9, 1);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0)
            .expect("bind");
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11, DEV_BDF);
        stamped_member(DEV_BDF);
        staged_did(4096, covering_unit(true));
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0)
            .expect("program");
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("writable install");
        let fl = crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID));
        assert_eq!(fl.len(), 1);
        assert_eq!(
            fl[0].perms,
            DmaPerms {
                read: true,
                write: true
            }
        );

        assert_eq!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0),
            Ok(1)
        );
        let fl = crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID));
        assert_eq!(fl.len(), 1);
        assert_eq!(
            fl[0],
            FlMapping {
                gva: Gva(USER_VA),
                gpa: Gpa(GPA_BASE),
                len: 4096,
                perms: DmaPerms {
                    read: true,
                    write: false
                },
            }
        );
    }

    /// (e) The refusal battery through the door — the FL leg's
    /// capacity and authority gates refuse the whole commit with the
    /// SL twin unwound (`bound dma domain fl install refused`).
    #[test]
    fn fl_refusal_battery() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = FlFixture::setup();

        // FL capacity: the ledger pre-filled to MAX_DMA_FL_MAPPINGS —
        // the door's commit leg fails closed before the claim row.
        {
            let (mut space, root, destination) = fresh_space();
            let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
            backed_gmem_pages(&mut space, root, gmem_cptr, 10, 5);
            let root_h = crate::cnode_h(&*space, root);
            let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9, 5);
            let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
            space
                .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0)
                .expect("bind");
            stamped(&mut space, dom_id);
            let dev_cptr = device_cap(&mut space, destination, 11, DEV_BDF);
            stamped_member(DEV_BDF);
            staged_did(5 * 4096, covering_unit(true));
            for page in 0..4u64 {
                crate::iommu::map_domain_fl(
                    DEV_BDF,
                    DmaDomainId(BOUND_DID),
                    Gva(0x2000 + page * 0x1000),
                    Gpa(GPA_BASE + page * 0x1000),
                    4096,
                    DmaPerms {
                        read: true,
                        write: false,
                    },
                )
                .expect("pre-fill");
            }
            space
                .sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0)
                .expect("program");
            vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
            assert!(matches!(
                space.sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 4, 0),
                Err(VmmError::InvalidMapping(_))
            ));
            assert_eq!(space.test_sharedframe_install_count(sf_id), 0);
            assert_eq!(
                crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).len(),
                4
            );
            assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());
        }

        // Authority gap: the bound authority covers the first window
        // page only — the second-page install's FL consult refuses
        // typed before any record mutates.
        {
            crate::iommu::test_reset_iommu_manager();
            let (mut space, root, destination) = fresh_space();
            let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
            backed_gmem_pages(&mut space, root, gmem_cptr, 10, 2);
            let root_h = crate::cnode_h(&*space, root);
            let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9, 2);
            let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
            space
                .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0)
                .expect("bind");
            stamped(&mut space, dom_id);
            let dev_cptr = device_cap(&mut space, destination, 11, DEV_BDF);
            stamped_member(DEV_BDF);
            staged_did(4096, covering_unit(true));
            space
                .sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0)
                .expect("program");
            vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
            space
                .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
                .expect("first-page install");
            assert_eq!(
                crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).len(),
                1
            );
            assert!(matches!(
                space.sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA2, 1, 0),
                Err(VmmError::InvalidMapping(_))
            ));
            assert_eq!(space.test_sharedframe_install_count(sf_id), 1);
            assert_eq!(
                crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).len(),
                1
            );
        }
    }

    /// (f) Source-shape pins: the record + machinery surface, the
    /// door legs, and the cfg lattice.
    #[test]
    fn mechanism_source_shapes() {
        let domain = flat(&read_anchor(DOMAIN_RS));
        for needle in [
            "pubstructGva(pubu64)",
            "pubstructGpa(pubu64)",
            "pubstructFlMapping{",
            "pubgva:Gva",
            "pubgpa:Gpa",
            "pubperms:DmaPerms",
            "MAX_DMA_FL_MAPPINGS:usize=MAX_DMA_MAPPINGS",
            "pubfl_mappings:Vec<FlMapping,MAX_DMA_FL_MAPPINGS>",
        ] {
            assert!(domain.contains(needle), "domain.rs missing {needle}");
        }
        let iommu = flat(&read_anchor(IOMMU_RS));
        for needle in [
            "pubfnmap_fl(",
            "pubfnunmap_fl(",
            "pubfndomain_fl_capable(&self,domain:&DmaDomain)->bool",
            "pubfnmap_domain_fl(",
            "pubfnunmap_domain_fl(",
            "pubfndomain_fl_capable(domain:DmaDomainId)->bool",
            "ecap_nest(caps.ecap)&&intel_encoding::ecap_ecs(caps.ecap)",
            "pubfntest_open_guest_domain(",
            "pubfntest_assign_device(",
            "pubfntest_fl_mappings(",
        ] {
            assert!(iommu.contains(needle), "iommu/mod.rs missing {needle}");
        }
        let space = flat(&read_anchor(SPACE_RS));
        for needle in [
            "crate::iommu::domain_fl_capable(did)",
            "crate::iommu::map_domain_fl(",
            "crate::iommu::unmap_domain_fl(",
            "bounddmadomainflinstallrefused",
            "Gva(install.user_vaddr)",
        ] {
            assert!(space.contains(needle), "space.rs missing {needle}");
        }
        for file in [SHARED_ABI_RS, ABI_RS] {
            let src = read_anchor(file);
            for needle in ["w9-iommu-", "nested-shadow", "first-level"] {
                assert!(src.contains(needle), "{file} missing {needle}");
            }
        }
        let disp = flat(&read_anchor(MOD_RS));
        assert!(disp.contains("(w9-iommu-nested-shadow)"));
    }

    /// (g) Census cells + bookkeeping: the freeze doc's unchanged
    /// dispatch census, the §13 record row, the manifest rebake, the
    /// R0_14 recount, the lib.rs wiring, the sidecar fields, and this
    /// lane's TRACK-U END row.
    #[test]
    fn census_cells_and_bookkeeping() {
        let freeze = read_anchor(FREEZE_MD);
        for needle in [
            "94 `pub const SYS_*` names over 85 rows",
            "85 dispatch arm-pattern members",
            "w9-iommu-nested-shadow",
            "nested/shadow programming",
            "§8 record-class",
        ] {
            assert!(freeze.contains(needle), "freeze doc missing {needle}");
        }
        let manifest = read_anchor(MANIFEST);
        for needle in ["w9-iommu-nested-shadow", "SYS_SHAREDFRAME_DMA_PROGRAM"] {
            assert!(manifest.contains(needle), "manifest missing {needle}");
        }
        let contract = read_anchor(CONTRACT_MD);
        for needle in ["w9-iommu-nested-shadow", "shadowed first-level"] {
            assert!(contract.contains(needle), "contract missing {needle}");
        }
        let tcb = read_anchor(TCB_MD);
        for needle in ["16,660", "155,935"] {
            assert!(tcb.contains(needle), "R0_14 census missing {needle}");
        }
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w9_iommu_nested_shadow;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: impl/w9-iommu-nested-shadow", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "SYS_SHAREDFRAME_DMA_PROGRAM",
            "A-D1-11",
            "fl_mappings",
            "nested/shadow programming",
            "parked",
            "Out of scope",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }
}
