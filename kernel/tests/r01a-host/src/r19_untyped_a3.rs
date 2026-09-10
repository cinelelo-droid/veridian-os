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
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::vm;

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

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
        vm::reset_vm_authorities();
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
        let authority_ref = vm::register_vm_authority().expect("authority registration");
        // Bind the authority into `root` itself at slot 3.
        space
            .bind_vm_authority_to_cnode_slot(root, 0, 3, authority_ref)
            .expect("authority mint");
    }

    fn create_dma_domain(space: &mut CapabilitySpace, root: u64, slot: usize) -> u64 {
        let auth_cptr = 3u64;
        space
            .dma_domain_create(root, auth_cptr, 0, slot)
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
                root,
                ut_id,
                CapRights::ALL,
                dest_slot as u64,
                CapType::Frame,
                12,
                1,
            )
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
            .dma_domain_map(foreign, domain_cptr, frame_cptr, 0x10000, 0x1000, DMA_PERM_READ)
            .expect("map frame");
        space
            .dma_domain_quiesce(foreign, domain_cptr)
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
            .dma_domain_map(root, domain_cptr, frame_cptr, 0x10000, 0x1000, DMA_PERM_READ)
            .expect("map frame");
        space.dma_domain_quiesce(root, domain_cptr).expect("quiesce");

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
}
