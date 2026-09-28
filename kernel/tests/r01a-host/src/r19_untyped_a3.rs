//! FASE 19.6 / R-19-2 slice 2 — DMA-pinned frames and untyped ordering.
//!
//! Tests that:
//! - a DMA-pinned frame pins its parent untyped (live child);
//! - DmaDomain teardown at rank 3 releases the frame DMA ref, then the
//!   frame itself is reclaimed at rank 5, then the untyped at rank 6.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::cap::untyped::UntypedMemory;
    use crate::dma_domain::DMA_PERM_READ;
    use crate::mm::address::{PhysAddr, VirtAddr};
    use crate::mm::pmm::PMM;
    use crate::mm::vmm;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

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

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let foreign = space.test_create_cnode(5).expect("foreign CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        space
            .test_insert_cap(
                foreign,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, foreign),
            )
            .expect("foreign self cap");
        (space, root, foreign)
    }

    fn install_authority(space: &mut CapabilitySpace, root: u64) {
        // TEST-ONLY issuance: install a `VM_HOSTING` `Authority` cap
        // into `root` itself at slot 3 (production: SYS_DEVICE_CLAIM
        // only — R0.8 §6).
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                0,
                3,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
    }

    fn create_dma_domain(space: &mut CapabilitySpace, root: u64, slot: usize) -> u64 {
        let auth_cptr = 3u64;
        space
            .dma_domain_create(crate::cnode_h(&*space, root), auth_cptr, 0, slot)
            .expect("create DmaDomain")
    }

    fn install_untyped(
        space: &mut CapabilitySpace,
        root: u64,
        slot: usize,
        base: u64,
        size_bits: u8,
        order: u8,
    ) -> u64 {
        let ut = UntypedMemory::new_owned(PhysAddr::new(base), size_bits, order);
        let handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                slot,
                Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
            )
            .expect("untyped cap");
        handle.id
    }

    fn retype_frame_cap(
        space: &mut CapabilitySpace,
        root: u64,
        ut_id: u64,
        dest_slot: usize,
    ) -> Capability {
        space
            .retype_into_slot(
                crate::cnode_h(&*space, root),
                crate::untyped_h(&*space, ut_id),
                CapRights::ALL,
                dest_slot as u64,
                CapType::Frame,
                12,
                1,
                space.test_untyped_cap_edge(ut_id))
            .expect("retype frame")
    }

    /// §2.4 variant B: a frame delegated into another CSpace and mapped into
    /// a live DmaDomain remains pinned, so its parent untyped stays live.
    #[test]
    fn dma_pinned_frame_pins_its_parent_untyped() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, foreign) = fresh_space();

        let ut_id = install_untyped(&mut space, root, 1, 0xA0_0000, 20, 5);
        let frame_cap = retype_frame_cap(&mut space, root, ut_id, 2);
        // Keep the frame live in `foreign` at slot 1 (slot 0 is foreign's self cap).
        space
            .test_insert_cap(foreign, 1, frame_cap.clone())
            .expect("foreign frame cap");

        // Create and map a DmaDomain in the *foreign* CSpace.
        install_authority(&mut space, foreign);
        let _domain_id = create_dma_domain(&mut space, foreign, 2);
        let domain_cptr = 2u64;
        let frame_cptr = 1u64;
        space
            .dma_domain_map(crate::cnode_h(&*space, foreign), domain_cptr, frame_cptr, 0x10000, 0x1000, DMA_PERM_READ)
            .expect("map frame");
        space
            .dma_domain_quiesce(crate::cnode_h(&*space, foreign), domain_cptr)
            .expect("quiesce domain");

        // Destroy root. The frame is still DMA-pinned in the foreign domain,
        // so the parent untyped must stay live.
        let report = space.destroy_cspace(root).expect("destroy root");
        assert_eq!(report.frames, 0, "DMA-pinned frame stays live");
        assert_eq!(report.untypeds, 0, "untyped pinned by DMA-pinned frame");
        assert_eq!(report.untypeds_pinned, 1);
        assert!(space.untyped_object(ut_id).is_some());
        assert!(space.frame_object(frame_cap.object_ref).is_some());
        assert_eq!(
            space.frame_object(frame_cap.object_ref)
                .unwrap()
                .dma_ref_count(),
            1
        );
    }

    /// A-19-2: when the DmaDomain is destroyed (rank 3) it releases the frame
    /// ref; the frame is reclaimed at rank 5; the parent untyped is freed at
    /// rank 6. The event log proves the ordering.
    #[test]
    fn domain_teardown_at_rank_3_unpins_frame_then_untyped() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, _foreign) = fresh_space();

        install_authority(&mut space, root);

        let ut_id = install_untyped(&mut space, root, 1, 0xA0_0000, 20, 5);
        let frame_cap = retype_frame_cap(&mut space, root, ut_id, 2);
        let frame_id = frame_cap.object_ref;

        let domain_id = create_dma_domain(&mut space, root, 4);
        let domain_cptr = 4u64;
        let frame_cptr = 2u64;

        space
            .dma_domain_map(crate::cnode_h(&*space, root), domain_cptr, frame_cptr, 0x10000, 0x1000, DMA_PERM_READ)
            .expect("map frame");
        space.dma_domain_quiesce(crate::cnode_h(&*space, root), domain_cptr).expect("quiesce");

        let report = space.destroy_cspace(root).expect("destroy root");
        assert_eq!(report.dma_domains_freed, 1);
        assert_eq!(report.frames, 1);
        assert_eq!(report.untypeds, 1);
        assert_eq!(report.untypeds_pinned, 0);

        // Ordering: DmaDomain (3), Frame (5), Untyped (6).
        let domain_rank = report
            .events
            .iter()
            .find(|e| e.0 == CapType::DmaDomain)
            .map(|e| e.2)
            .expect("domain event");
        let frame_rank = report
            .events
            .iter()
            .find(|e| e.0 == CapType::Frame)
            .map(|e| e.2)
            .expect("frame event");
        let untyped_rank = report
            .events
            .iter()
            .find(|e| e.0 == CapType::Untyped)
            .map(|e| e.2)
            .expect("untyped event");
        assert_eq!(domain_rank, 3);
        assert_eq!(frame_rank, 5);
        assert_eq!(untyped_rank, 6);

        // All gone.
        assert!(space.dma_domain_object(domain_id).is_none());
        assert!(space.frame_object(frame_id).is_none());
        assert!(space.untyped_object(ut_id).is_none());

        // PMM received exactly the untyped base at order 5.
        let log = PMM.lock().take_free_log();
        let ut_frees: Vec<_> = log.iter().filter(|(_, o, _)| *o == 5).collect();
        assert_eq!(ut_frees.len(), 1);
        assert_eq!(ut_frees[0].0, PhysAddr::new(0xA0_0000));
    }

    /// REV-02 / ruling 9 (19.11): a frame mapped into a live user VSpace
    /// is unmapped BEFORE the slot clears — and before the parent
    /// untyped's range returns to the PMM. Without unmap-then-free the
    /// translation outlives the reclaimed frame (the mutation check:
    /// `translate` would still return the HPA after the PMM free).
    #[test]
    fn vspace_mapped_frame_is_unmapped_before_free() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, _foreign) = fresh_space();
        vmm::reset_vspaces();

        let ut_id = install_untyped(&mut space, root, 1, 0xA0_0000, 20, 5);
        let frame_cap = retype_frame_cap(&mut space, root, ut_id, 2);
        let frame_id = frame_cap.object_ref;
        let hpa = space.frame_object(frame_id).unwrap().phys_base();

        // A live VSpace — independent of the dying CSpace — translating
        // user VA 0x40_0000 → the frame's HPA.
        let vspace_root = PhysAddr::new(0x500_000);
        vmm::register_vspace(vspace_root, crate::cnode_h(&*space, root));
        vmm::PageTableManager::new_for_process(vspace_root)
            .seed_page(VirtAddr::new(0x40_0000), hpa);
        let root_h = crate::cnode_h(&space, root);
        space
            .frame_object_mut(frame_id)
            .unwrap()
            .add_mapping(vspace_root, 0x40_0000, 0x1, root_h).expect("add_mapping");

        // Destroy the owning CSpace: the frame dies while the VSpace lives.
        let report = space.destroy_cspace(root).expect("destroy root");
        assert_eq!(report.frames, 1);
        assert_eq!(report.untypeds, 1);
        assert!(space.frame_object(frame_id).is_none());
        assert!(space.untyped_object(ut_id).is_none());

        // The VSpace no longer translates the HPA.
        assert_eq!(
            vmm::PageTableManager::new_for_process(vspace_root)
                .translate(VirtAddr::new(0x40_0000)),
            None,
            "unmap-then-free: the VSpace must not translate a reclaimed frame"
        );

        // Ordering: the unmap ran inside the frame's rank-5 free, which
        // precedes the parent untyped's rank-6 PMM free.
        let frame_rank = report
            .events
            .iter()
            .find(|e| e.0 == CapType::Frame)
            .map(|e| e.2)
            .expect("frame event");
        let untyped_rank = report
            .events
            .iter()
            .find(|e| e.0 == CapType::Untyped)
            .map(|e| e.2)
            .expect("untyped event");
        assert!(frame_rank < untyped_rank);
        let log = PMM.lock().take_free_log();
        assert!(
            log.iter()
                .any(|(a, o, _)| *a == PhysAddr::new(0xA0_0000) && *o == 5),
            "parent range returned to the PMM after the unmap"
        );
        vmm::reset_vspaces();
    }

    /// REV-02 / ruling 9 (19.11): a frame mapped into a LIVE GuestMemory
    /// is removed from the guest-physical translation before the slot
    /// clears. The gmem itself survives (a foreign cap keeps it alive);
    /// the frame+untyped die and the parent range reaches the PMM only
    /// after the gmem unmap.
    #[test]
    fn gmem_mapped_frame_is_unmapped_before_free() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, foreign) = fresh_space();
        vmm::reset_vspaces();

        // The Vm + GuestMemory live in `foreign`; frame + untyped in `root`.
        install_authority(&mut space, foreign);
        space
            .vm_create(
                crate::cnode_h(&*space, foreign),
                3,
                0,
                1,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("vm create");
        let vm_id = space.test_slot_cap(foreign, 1).unwrap().object_ref;
        let gmem_id = space.vm_object(vm_id).unwrap().gmem_id;
        space
            .vm_derive_gmem(crate::cnode_h(&*space, foreign), 1, 0, 2)
            .expect("gmem cap in foreign");
        // An independent gmem cap inside `root` so `gmem_map` resolves
        // both cptrs from one space.
        let gmem_cap = space.test_slot_cap(foreign, 2).unwrap();
        space
            .test_insert_cap(root, 5, gmem_cap)
            .expect("gmem cap in root");

        let ut_id = install_untyped(&mut space, root, 1, 0xA0_0000, 20, 5);
        let frame_cap = retype_frame_cap(&mut space, root, ut_id, 2);
        let frame_id = frame_cap.object_ref;
        let frame_phys = space.frame_object(frame_id).unwrap().phys_base().as_u64();

        space
            .gmem_map(crate::cnode_h(&*space, root), 5, 2, 0x40_0000, 0x3)
            .expect("gmem map");
        assert!(space
            .gmem_object(gmem_id)
            .unwrap()
            .mappings
            .iter()
            .any(|iv| iv.covers_hpa(frame_phys)));

        // Destroy `root`: the gmem survives via the foreign cap, but the
        // frame must be unmapped from it before the slot clears.
        let report = space.destroy_cspace(root).expect("destroy root");
        assert_eq!(report.frames, 1);
        assert_eq!(report.untypeds, 1);
        assert!(space.frame_object(frame_id).is_none());
        assert!(space.untyped_object(ut_id).is_none());
        assert!(space.gmem_object(gmem_id).is_some(), "live gmem survives");
        assert!(
            space
                .gmem_object(gmem_id)
                .unwrap()
                .mappings
                .iter()
                .all(|iv| !iv.covers_hpa(frame_phys)),
            "the live gmem must not translate a reclaimed frame"
        );

        // Ordering: frame rank 5 (with the gmem unmap inside) precedes
        // the untyped's rank-6 PMM free.
        let frame_rank = report
            .events
            .iter()
            .find(|e| e.0 == CapType::Frame)
            .map(|e| e.2)
            .expect("frame event");
        let untyped_rank = report
            .events
            .iter()
            .find(|e| e.0 == CapType::Untyped)
            .map(|e| e.2)
            .expect("untyped event");
        assert!(frame_rank < untyped_rank);
        let log = PMM.lock().take_free_log();
        assert!(log
            .iter()
            .any(|(a, o, _)| *a == PhysAddr::new(0xA0_0000) && *o == 5));
    }
}
