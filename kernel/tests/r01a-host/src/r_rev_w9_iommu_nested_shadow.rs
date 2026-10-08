//! rev-w9-iommu-nested-shadow — hostile review of `impl/w9-iommu-nested-shadow`
//! (PR #108 -> `wave1/integration`). VERDICT: REVISE (0c/1M/0m/1n).
//!
//! The lane claims a shadowed first-level (FL) ledger
//! `FlMapping{gva,gpa,len,perms}` on `DmaDomain` that mirrors the SLPT
//! twin on every claim-path: plant at program/map-commit on
//! nested-capable coverage, drain by `(gpa,len)` on
//! unmap/unbind/destroy/commit-fail, drain+replant on narrow.
//! Re-derivation confirmed the record machinery verbatim
//! (`map_fl`/`unmap_fl`/`domain_fl_capable` = `map_iova`'s ladder),
//! the consult-last discipline, the member-discriminating guards, and
//! the drain inventory — except where the three defect_* pins below
//! mark it.
//!
//! F-W9INS-REV-1 (M): `sharedframe_dma_widen` — the row-86 door the
//! integration merge unions into this head — rewrites the claim row
//! perms and drains+replants the SL twin `if row_found`, but carries
//! NO `fl_mappings` leg. After a widen the shadow record holds the
//! pre-widen word while the claim row and hardware twin moved — the
//! ledger diverges silently on a served path.
//!
//! F-W9INS-REV-2 (n): `sharedframe_dma_unbind`'s `cfg(test)` arm
//! drains the FL twin with `let _ =` — every `unmap_domain_fl` error
//! class absorbed — where the production arm propagates through
//! `map_iommu_error`; the adjacent comment discloses only the
//! `DomainNotFound` absorb, not the absorb-all shape.
//!
//! A narrower-candidate (the FL replant missing the SL leg's
//! `frame_object_at` guard) was withdrawn on re-execution: the
//! protect door classifies dead-backed installs stale before
//! `narrow_shared_dma_claim` runs, so the divergence is unreachable
//! and the record needs no backing consult.
//!

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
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
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const IOMMU_RS: &str = "kernel/src/iommu/mod.rs";
    const DOMAIN_RS: &str = "kernel/src/iommu/domain.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const CONTRACT_MD: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const LANE_DOC: &str = "docs/tracku/W9_IOMMU_NESTED_SHADOW.md";
    const REVIEW_MD: &str = "docs/reviews/REVIEW_W9_IOMMU_NESTED_SHADOW.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w9-iommu-nested-shadow.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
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
    /// A second member: device 7 — used to stage mixed coverage.
    const DEV_BDF_B: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 7,
        function: 0,
    };
    const BOUND_DID: u16 = 3;
    const DMA_R: u8 = crate::dma_domain::DMA_PERM_READ;
    const DMA_W: u8 = crate::dma_domain::DMA_PERM_WRITE;

    const UNIT_CAP: u64 = 0x002F_0406;
    const ECAP_BASE: u64 = 0x00F0_0F4A;
    const ECAP_NESTED: u64 = ECAP_BASE | (1 << 24) | (1 << 26);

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

    fn stamped(space: &mut CapabilitySpace, dom_id: u64) {
        space.dma_domain_object_mut(dom_id).unwrap().iommu_domain = Some(BOUND_DID);
    }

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

    fn covering_unit(nested: bool) -> IommuUnit {
        let mut unit = IommuUnit::new(IommuBackendKind::IntelVtd, 0, 0xFED9_0000, false);
        unit.add_scope_device(DEV_BDF);
        unit.intel_caps =
            crate::iommu::intel_caps::probe(UNIT_CAP, if nested { ECAP_NESTED } else { ECAP_BASE });
        unit
    }

    fn staged_did(len: u64, unit: IommuUnit) {
        crate::iommu::test_open_guest_domain(DmaDomainId(BOUND_DID), GPA_BASE, len);
        crate::iommu::test_assign_device(DmaDomainId(BOUND_DID), DEV_BDF);
        crate::iommu::test_install_iommu_unit(unit);
    }

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<String>()
    }

    // ---- verified legs: the claims that re-derived true -------------

    /// `map_fl`'s ladder on the live-consulted machinery: bounds ->
    /// state -> capability (fail-closed EVERY live assignment) ->
    /// bound authority -> gva-overlap -> capacity-first push; the
    /// drain is keyed `(gpa, len)` and returns `Ok(None)` on a miss.
    /// Plus the door-consult's own consult-last discipline: an
    /// unassigned bdf refuses before the domain record is touched.
    #[test]
    fn rev_gate_ladder_and_consult_last() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = FlFixture::setup();
        let did = DmaDomainId(1);
        let rw = DmaPerms {
            read: true,
            write: true,
        };

        let mut manager = IommuManager::new();
        assert!(matches!(
            manager.map_fl(did, Gva(0x801), Gpa(0x1000), 4096, rw),
            Err(IommuError::AddressOverflow)
        ));
        manager
            .domains
            .push(DmaDomain::new(did, DmaDomainState::Blocked, None))
            .expect("domain slot");
        assert!(matches!(
            manager.map_fl(did, Gva(0x1000), Gpa(0x1000), 4096, rw),
            Err(IommuError::PermissionDenied)
        ));
        manager.domains[0].state = DmaDomainState::GuestCandidate;
        assert!(matches!(
            manager.map_fl(did, Gva(0x1000), Gpa(0x1000), 4096, rw),
            Err(IommuError::UnsupportedIommu)
        ));

        // The door consult: bdf live-assignment re-check first —
        // an unassigned bdf names no domain to consult.
        staged_did(4096, covering_unit(true));
        assert!(matches!(
            crate::iommu::map_domain_fl(
                DEV_BDF_B,
                DmaDomainId(BOUND_DID),
                Gva(USER_VA),
                Gpa(GPA_BASE),
                4096,
                rw,
            ),
            Err(IommuError::PermissionDenied)
        ));
        // The assigned member consults cleanly.
        assert_eq!(
            crate::iommu::map_domain_fl(
                DEV_BDF,
                DmaDomainId(BOUND_DID),
                Gva(USER_VA),
                Gpa(GPA_BASE),
                4096,
                rw,
            ),
            Ok(())
        );
        // Drain keys on (gpa, len): a len-mismatch position-misses,
        // the record survives, `Ok(None)` is the miss shape.
        assert_eq!(
            crate::iommu::unmap_domain_fl(DmaDomainId(BOUND_DID), Gpa(GPA_BASE), 8192),
            Ok(None)
        );
        assert_eq!(
            crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).len(),
            1
        );
        assert_eq!(
            crate::iommu::unmap_domain_fl(DmaDomainId(BOUND_DID), Gpa(GPA_BASE), 4096)
                .unwrap()
                .unwrap()
                .gva,
            Gva(USER_VA)
        );
        assert!(crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).is_empty());
    }

    /// `domain_fl_capable` fails closed on every degraded coverage
    /// shape — no assignment, uncovered assignment, non-Intel cover,
    /// partial coverage.
    #[test]
    fn rev_capability_matrix_fail_closed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = FlFixture::setup();
        let did = DmaDomainId(BOUND_DID);

        // Domain exists, no assignments.
        crate::iommu::test_open_guest_domain(did, GPA_BASE, 4096);
        assert!(!crate::iommu::domain_fl_capable(did));

        // Assigned to a bdf no unit covers.
        crate::iommu::test_assign_device(did, DEV_BDF_B);
        crate::iommu::test_install_iommu_unit(covering_unit(true));
        assert!(!crate::iommu::domain_fl_capable(did));

        // Assigned member covered capable + second member uncovered.
        crate::iommu::test_assign_device(did, DEV_BDF);
        assert!(!crate::iommu::domain_fl_capable(did));

        // Both members covered capable — a second unit claims BDF_B
        // alone (a unit claiming DEV_BDF too would make coverage
        // Conflicting — itself fail-closed).
        let mut unit2 = IommuUnit::new(IommuBackendKind::IntelVtd, 0, 0xFEDA_0000, false);
        unit2.add_scope_device(DEV_BDF_B);
        unit2.intel_caps = crate::iommu::intel_caps::probe(UNIT_CAP, ECAP_NESTED);
        crate::iommu::test_install_iommu_unit(unit2);
        assert!(crate::iommu::domain_fl_capable(did));
    }

    /// The program -> map-commit plant and idempotent re-program
    /// re-executed at this head (the row-84 door's FL leg runs under
    /// cfg(test) — the model consults the real consults).
    #[test]
    fn rev_program_map_commit_plant() {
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

        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        assert!(crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).is_empty());

        let hpa = space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map on programmed window");
        assert_eq!(hpa, FRAME_PHYS);
        assert_eq!(
            crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).as_slice(),
            &[FlMapping {
                gva: Gva(USER_VA),
                gpa: Gpa(GPA_BASE),
                len: 4096,
                perms: DmaPerms {
                    read: true,
                    write: false
                },
            }]
        );
        // Idempotent re-program keeps exactly one record.
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(1)
        );
        assert_eq!(
            crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).len(),
            1
        );
    }

    /// The whole drain inventory re-executed: unbind, window unmap,
    /// protect narrow at the narrowed word.
    #[test]
    fn rev_drain_inventory() {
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
            .expect("install");
        assert_eq!(
            crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID))[0].perms,
            DmaPerms {
                read: true,
                write: true
            }
        );

        // Narrow: claim row + FL record move to R together.
        assert_eq!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0),
            Ok(1)
        );
        assert_eq!(
            crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID))[0].perms,
            DmaPerms {
                read: true,
                write: false
            }
        );

        // Unbind drains the record by (gpa, len).
        assert_eq!(space.sharedframe_dma_unbind(root_h, sf_cptr, 0, 0), Ok(1));
        assert!(crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).is_empty());
    }

    /// Window unmap + claim-fail drains re-executed.
    #[test]
    fn rev_unmap_and_commit_fail_drains() {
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
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("install");
        assert_eq!(
            crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).len(),
            1
        );
        assert_eq!(space.sharedframe_unmap(root_h, sf_cptr), Ok(1));
        assert!(crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).is_empty());
    }

    /// The non-capable path is byte-identical — the ledger stays
    /// empty end-to-end on `ECAP.NEST=0` coverage.
    #[test]
    fn rev_noncapable_byte_identical() {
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
        staged_did(4096, covering_unit(false));
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        assert!(!crate::iommu::domain_fl_capable(DmaDomainId(BOUND_DID)));
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map");
        assert!(crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).is_empty());
    }

    /// Source-shape pins on the machinery the semantic re-derivation
    /// confirmed: ladder order, drain keying, every-assignment
    /// consult, door legs, parked-arm naming.
    #[test]
    fn rev_source_shapes() {
        let modrs = read_anchor(IOMMU_RS);
        let domain = read_anchor(DOMAIN_RS);
        let space = read_anchor(SPACE_RS);
        let flat_mod = flat(&modrs);
        let flat_dom = flat(&domain);
        let flat_space = flat(&space);

        // domain.rs record decls.
        assert!(flat_dom.contains("pubstructFlMapping"));
        assert!(flat_dom.contains("gva:Gva"));
        assert!(flat_dom.contains("pubfl_mappings:Vec<FlMapping,MAX_DMA_FL_MAPPINGS>"));
        assert!(flat_dom.contains("MAX_DMA_FL_MAPPINGS:usize=MAX_DMA_MAPPINGS"));

        // mod.rs ladder order: bounds -> state -> capability ->
        // authority -> overlap -> push — scoped to map_fl's body (the
        // verbatim-shared needles also occur in map_iova).
        let mapfl = flat_mod
            .split("pubfnmap_fl(")
            .nth(2)
            .expect("map_fl impl body")
            .split("pubfnunmap_fl(")
            .next()
            .expect("map_fl end");
        let ladder = [
            "bounds::validate_map_range(gva.0",
            "DmaDomainState::Blocked=>returnErr(IommuError::PermissionDenied)",
            "self.domain_fl_capable(self.domain(domain)?)",
            "authorize_mapping(gpa.0,len,permissions)",
            "IommuError::AlreadyMapped",
            "fl_mappings.push(FlMapping",
        ];
        let mut cursor = 0usize;
        for needle in ladder {
            let at = mapfl
                .find(needle)
                .unwrap_or_else(|| panic!("missing ladder needle {needle}"));
            assert!(at >= cursor, "ladder order drifted at {needle}");
            cursor = at;
        }
        // Drain-by-record keyed (gpa, len), never capability-gated.
        assert!(flat_mod.contains(".position(|mapping|mapping.gpa==gpa&&mapping.len==len)"));
        // The EVERY-assignment consult.
        assert!(flat_mod.contains("assignment.domain!=domain.id"));
        assert!(flat_mod.contains("ecap_nest(caps.ecap)"));
        assert!(flat_mod.contains("ecap_ecs(caps.ecap)"));
        // revoke drain-by-snapshot + clear.
        assert!(flat_mod.contains(".fl_mappings.clone()"));
        assert!(flat_mod.contains("fl_mappings.clear()"));
        // Free consults carry the bdf re-check.
        assert!(flat_mod.contains("fnmap_domain_fl("));
        assert!(flat_mod.contains("fnunmap_domain_fl("));
        assert!(flat_mod.contains("fndomain_fl_capable("));

        // space.rs door legs.
        assert!(flat_space.contains("\"bounddmadomainflinstallrefused\""));
        let unbind = space
            .split("fn sharedframe_dma_unbind")
            .nth(1)
            .expect("unbind door")
            .split("fn sharedframe_dma_widen")
            .next()
            .expect("unbind body");
        let flat_unbind = flat(unbind);
        // Production arm propagates the FL drain error.
        let fl_call = flat_unbind
            .find("crate::iommu::unmap_domain_fl(did,")
            .expect("prod arm drains the FL twin");
        assert!(
            flat_unbind[fl_call..].contains("Err(err)=>returnErr(map_iommu_error(err))"),
            "prod arm must propagate the FL drain error via map_iommu_error"
        );
        // Narrow's FL leg carries the member discrimination verbatim.
        let narrow = space
            .split("fn narrow_shared_dma_claim")
            .nth(1)
            .expect("narrow helper")
            .split("/// A-D1-1: free a `SharedFrame` object")
            .next()
            .expect("narrow body");
        let flat_narrow = flat(narrow);
        assert!(flat_narrow.contains("crate::iommu::domain_fl_capable(did)"));
        assert!(flat_narrow.contains("Err(crate::iommu::IommuError::PermissionDenied)=>continue"));
        // drop_shared_dma_record + dma_domain_unmap drain twins.
        assert!(flat_space.contains("drop_shared_dma_record"));
        assert!(flat_space.contains("unmap_domain_fl"));
    }

    /// The contract surface at this head: §13 row names record class
    /// + parked arm verbatim; the deferred cell keeps L2 gmem +
    /// EPT/NPT shadow deferred; zero wire-shape change; the error
    /// alphabet grew no FL variant; the manifest carries the
    /// amendment marker in §13 doc order.
    #[test]
    fn rev_dispatch_and_contract() {
        let freeze = read_anchor(FREEZE_MD);
        let flat_freeze = flat(&freeze);
        assert!(flat_freeze.contains("w9-iommu-nested-shadow(A-D1-11nameddeferredresidual"));
        assert!(flat_freeze.contains("shadowedfirst-levelrecord`gva(user_vaddr)->gpa`"));
        assert!(flat_freeze.contains("honestlyparked"));
        assert!(flat_freeze.contains("record-class"));

        let contract = read_anchor(CONTRACT_MD);
        let flat_contract = flat(&contract);
        // The Deferred cell still defers the true L2 nested arm —
        // the lane consumed only the door-family shadow record.
        assert!(flat_contract.contains("L2"));
        assert!(flat_contract.contains("EPT"));

        // The error alphabet grew no FL variant — same refusal words.
        let modrs = read_anchor(IOMMU_RS);
        let flat_mod = flat(&modrs);
        assert!(!flat_mod.contains("FlLedgerFull"));
        assert!(!flat_mod.contains("Shadow"));

        // The manifest carries the amendment marker in §13 doc order:
        // w9 sits immediately before w8's row.
        let manifest = read_anchor(MANIFEST);
        let w9_at = manifest
            .find("w9-iommu-nested-shadow (A-D1-11")
            .expect("w9 amendment row");
        let w8_at = manifest
            .find("w8-dma-bind-widen (")
            .expect("w8 amendment row");
        assert!(
            w9_at < w8_at,
            "w9 amendment row must precede w8 in §13 order"
        );
    }

    // ---- defect pins: red at this head, green on the corr fix ------

    /// F-W9INS-REV-1 (M): `sharedframe_dma_widen` rewrites the claim
    /// row and drains+replants the SL twin — and carries NO FL leg.
    /// The shadow record keeps the pre-widen word while the claim
    /// tuple and hardware twin moved.
    #[test]
    fn defect_M_w9ins_rev1_widen_leaves_shadow_stale() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            defect_M_w9ins_rev1_widen_leaves_shadow_stale_body,
        ));
        drop(_g);
        if let Err(p) = result {
            std::panic::resume_unwind(p);
        }
    }

    fn defect_M_w9ins_rev1_widen_leaves_shadow_stale_body() {
        let _f = FlFixture::setup();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9, 1);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        // R ceiling: the claim row + FL record plant at R even though
        // the install carries W — widening is the door that moves them.
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, DMA_R as u64)
            .expect("bind R");
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11, DEV_BDF);
        stamped_member(DEV_BDF);
        staged_did(4096, covering_unit(true));
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("map");
        let fl = crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID));
        assert_eq!(fl.len(), 1);
        assert_eq!(
            fl[0].perms,
            DmaPerms {
                read: true,
                write: false
            },
            "the ceiling-capped shadow word plants at R"
        );
        // Widen: claim row + SL twin move to R|W, door returns the
        // replant count.
        assert_eq!(
            space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 0),
            Ok(1)
        );
        assert!(space
            .dma_domain_object(dom_id)
            .unwrap()
            .mappings
            .iter()
            .any(|m| m.perms == (DMA_R | DMA_W)));
        // The shadow ledger must mirror — today it holds R.
        let fl = crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID));
        assert_eq!(fl.len(), 1, "the widened install's record must persist");
        assert_eq!(
            fl[0].perms,
            DmaPerms {
                read: true,
                write: true
            },
            "widen must drain + replant the shadow leg at the widened word — F-W9INS-REV-1"
        );
    }

    /// WITHDRAWN — not a finding. A candidate defect (the narrow FL
    /// leg missing the SL leg's `frame_object_at(m.frame)` guard) is
    /// unreachable by construction: `sharedframe_protect`
    /// classifies installs BEFORE narrow — a dead-backed install lands
    /// in `stale_installs` and is `remove_install_exact`-ed, never
    /// reaching `narrow_shared_dma_claim`; the liveness consult is the
    /// upstream `slot_matches_handle` (generation-exact). The SL leg's
    /// extra guard exists to resolve `f.phys_base()` for hardware —
    /// the FL record keys on `dma.mapping.iova` and needs no backing
    /// consult. Re-executed: dead-backed install -> protect returns 0,
    /// the install record is swept, the ledger stays consistent.
    #[test]
    fn rev_narrow_dead_backing_unreachable() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = FlFixture::setup();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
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
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("map");
        assert_eq!(
            crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).len(),
            1
        );
        // Release the claim row — the install record keeps its stale
        // `m.dma` (F-W6DP-REV-4 shape) and the frame's dma_ref pin
        // drops to zero so the backing can die.
        space
            .dma_domain_unmap(root_h, dom_cptr, GPA_BASE, 4096)
            .expect("domain unmap releases the claim row");
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
        let vsp_gen = vmm::vspace_generation_of(PhysAddr::new(VSPACE_ROOT));
        vmm::destroy_vspace(PhysAddr::new(VSPACE_ROOT), vsp_gen, &space).expect("destroy vspace");
        space.test_remove_cap(root, FRAME_SLOT);
        CapabilitySpace::test_set_orphan_work_pending(true);
        let mut freed = false;
        for _ in 0..8 {
            space.drain_pending_reclaim_for();
            if space.frame_object(frame_id).is_none() {
                freed = true;
                break;
            }
        }
        assert!(freed, "the unclaimed backing frame must die in-model");
        // The door classifies the dead-backed install stale and sweeps
        // it — narrow never replants, the ledger stays consistent.
        assert_eq!(
            space.sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0),
            Ok(0)
        );
        assert_eq!(
            space.test_sharedframe_install_count(sf_id),
            0,
            "the stale install record is swept by the protect door"
        );
        assert!(crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID)).is_empty());
    }

    /// F-W9INS-REV-2 (n): the unbind door's `cfg(test)` arm drains the
    /// FL twin with a bare `let _ =` — every `unmap_domain_fl` error
    /// class absorbed — where the production arm above it propagates
    /// through `map_iommu_error`. The comment names only the
    /// `DomainNotFound` absorb. Source-shape pin: red while the test
    /// arm discards, green when the model propagates like production.
    #[test]
    fn defect_n_w9ins_rev2_unbind_test_arm_absorbs_drain_errors() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            defect_n_w9ins_rev2_unbind_test_arm_absorbs_drain_errors_body,
        ));
        drop(_g);
        if let Err(p) = result {
            std::panic::resume_unwind(p);
        }
    }

    fn defect_n_w9ins_rev2_unbind_test_arm_absorbs_drain_errors_body() {
        let space = read_anchor(SPACE_RS);
        let unbind = space
            .split("fn sharedframe_dma_unbind")
            .nth(1)
            .expect("unbind door")
            .split("fn sharedframe_dma_widen")
            .next()
            .expect("unbind body");
        // The cfg(test) arm is the tail: the last cfg marker inside
        // the door splits production from model.
        let test_arm = unbind
            .split("#[cfg(test)]")
            .last()
            .expect("unbind cfg(test) arm");
        let flat_test = flat(test_arm);
        assert!(
            !flat_test.contains("let _ = crate::iommu::unmap_domain_fl(")
                && !flat_test.contains("let_=crate::iommu::unmap_domain_fl("),
            "the model unbind arm must propagate FL drain errors like production — F-W9INS-REV-2"
        );
    }

    // ---- bookkeeping -------------------------------------------------

    /// TRACK-U `| ` census on this branch: the review's own END row.
    #[test]
    fn rev_tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(rows >=  625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */
            /* Re-aim (rev-w9-iommu-nested-shadow): +1 rev END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted (+1: this lane's END row)"
         /* heal (w25-heal-derived, r_rev_w9_iommu_nested_shadow::rev_tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| rev-w9-iommu-nested-shadow |") || successor_admits(last_row)
        );
    }

    /// Bookkeeping cells: lib.rs admits, the lane doc + review doc +
    /// sidecar committed, census literals re-derived at the merged tip.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB);
        let flat_lib = flat(&lib);
        assert!(flat_lib.contains("\"r_rev_w9_iommu_nested_shadow\""));
        assert!(flat_lib.contains("\"|rev-w9-iommu-nested-shadow|\""));
        assert!(lib.contains("pub mod r_rev_w9_iommu_nested_shadow;"));

        let doc = read_anchor(LANE_DOC);
        let flat_doc = flat(&doc);
        assert!(flat_doc.contains("parked"));

        let review = read_anchor(REVIEW_MD);
        let flat_review = flat(&review);
        assert!(flat_review.contains("F-W9INS-REV-1"));
        assert!(flat_review.contains("F-W9INS-REV-2"));
        assert!(flat_review.contains("REVISE"));

        let sidecar = read_anchor(SIDECAR);
        let flat_sidecar = flat(&sidecar);
        assert!(flat_sidecar.contains("rev-w9-iommu-nested-shadow"));
        assert!(flat_sidecar.contains("check-abi-freeze"));

        // The review doc lives where the convention puts it.
        assert!(read_anchor(REVIEW_MD).len() > 0);
    }
}
