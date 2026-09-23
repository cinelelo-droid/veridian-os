//! FASE 19.6 / R-19-2 slice 2 — IoMem teardown and table sharing.
//!
//! Tests that:
//! - an IoMem slot is reclaimed at residual rank (5);
//! - a Foreign-parent IoMem teardown never hands the MMIO base to the PMM;
//! - a Frame born in a recycled IoMem slot rejects the stale IoMem cap.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, ParentRef};
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;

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

    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        (space, root)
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

    fn retype_iomem_cap(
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
                CapType::IoMem,
                12,
                1,
                space.test_untyped_cap_edge(ut_id))
            .expect("retype IoMem")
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

    /// IoMem (F-7): the shared `frames` table slot is cleared at residual
    /// rank, counted as an IoMem, and the parent untyped owns the range.
    #[test]
    fn iomem_registry_slot_is_reclaimed_at_residual_rank() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        // IoMem must come from outside usable RAM. Because `retype_into_slot`
        // validates the address against `is_address_in_usable_ram`, choose a
        // base in a non-RAM region.
        let ut_id = install_untyped(&mut space, root, 1, 0xFEC0_0000, 16, 4);
        let iomem_cap = retype_iomem_cap(&mut space, root, ut_id, 2);
        let iomem_id = iomem_cap.object_ref;

        let report = space.destroy_cspace(root).expect("destroy root");
        assert_eq!(report.iomems, 1, "IoMem counted as IoMem");
        assert_eq!(report.frames, 0, "IoMem not counted as Frame");
        assert_eq!(report.untypeds, 1, "parent untyped freed after IoMem");

        // Event log: IoMem at rank 5, Untyped at rank 6.  Compare positions
        // in the ordered log, not the object-id field.
        let iomem_pos = report
            .events
            .iter()
            .position(|e| e.0 == CapType::IoMem)
            .expect("IoMem event");
        let untyped_pos = report
            .events
            .iter()
            .position(|e| e.0 == CapType::Untyped)
            .expect("untyped event");
        assert_eq!(report.events[iomem_pos].2, 5);
        assert_eq!(report.events[untyped_pos].2, 6);
        assert!(iomem_pos < untyped_pos, "IoMem freed before untyped");

        assert!(space.frame_object(iomem_id).is_none());
    }

    /// §8.3-11 (was `iomem_free_never_calls_pmm_free` — weak): the parent
    /// is `Foreign` for the MMIO range, so teardown must never hand the
    /// MMIO base to the PMM — not by the IoMem slot and not by the parent
    /// untyped itself.
    /// Mutation criterion: make the parent `PmmOwned` (or add a PMM free
    /// of the MMIO base) and the exact-address assertion fails.
    #[test]
    fn foreign_iomem_parent_never_reaches_pmm() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        // Foreign provenance — the MMIO range is firmware/device memory,
        // never PMM-owned.
        let ut = UntypedMemory::new_foreign(PhysAddr::new(0xFEC0_0000), 16);
        let io_handle = space.alloc_untyped(ut).expect("alloc foreign untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::for_object(CapType::Untyped, CapRights::ALL, io_handle),
            )
            .expect("untyped cap");
        let _iomem_cap = retype_iomem_cap(&mut space, root, io_handle.id, 2);

        // Drain any setup noise, then destroy — and watch the PMM.
        let _ = PMM.lock().take_free_log();
        let report = space.destroy_cspace(root).expect("destroy root");
        assert_eq!(report.iomems, 1);
        assert_eq!(report.untypeds, 1);

        let log = PMM.lock().take_free_log();
        assert!(
            !log.iter()
                .any(|(addr, _, _)| *addr == PhysAddr::new(0xFEC0_0000)),
            "the MMIO base must never reach the PMM"
        );
        // Stronger still: a Foreign parent frees NOTHING to the PMM — the
        // entire teardown of this space issues zero PMM frees.
        assert!(
            log.is_empty(),
            "Foreign teardown must issue zero PMM frees, got {log:?}"
        );
    }

    /// §8.3-10 (replaces `iomem_and_frame_same_table_distinguished_by_
    /// generation` — weak/mislabeled): IoMem and Frame share the `frames`
    /// table. When an IoMem slot recycles into a Frame, a stale
    /// IoMem-generation cap with a LIVE CDT edge must not resolve the
    /// replacement object.
    /// Mutation criterion: remove the generation check inside
    /// `cap_usable`/`slot_matches_handle` — the stale cap resolves the
    /// Frame and the assertion fails.
    #[test]
    fn iomem_to_frame_same_slot_reuse_rejects_stale_iomem_cap() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let io_ut = UntypedMemory::new_foreign(PhysAddr::new(0xFEC0_0000), 16);
        let io_handle = space.alloc_untyped(io_ut).expect("alloc io untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::for_object(CapType::Untyped, CapRights::ALL, io_handle),
            )
            .expect("io untyped cap");
        let ram_ut = install_untyped(&mut space, root, 3, 0xA0_0000, 20, 5);

        let iomem_cap = retype_iomem_cap(&mut space, root, io_handle.id, 2);
        let (slot_id, gen0) = (iomem_cap.object_ref, iomem_cap.object_gen);

        // The IoMem dies: the revoke's reclaim pass frees the frames slot.
        space
            .revoke_cap_in_slot(root, 2)
            .expect("revoke the iomem cap");
        assert!(
            space.frame_object(slot_id).is_none(),
            "the slot was cleared by reclaim"
        );

        // A Frame is born in the SAME slot — first-free reuse bumps the
        // generation.
        let frame_cap = retype_frame_cap(&mut space, root, ram_ut, 5);
        assert_eq!(
            frame_cap.object_ref, slot_id,
            "the Frame reuses the freed IoMem slot"
        );
        assert_eq!(
            frame_cap.object_gen,
            gen0 + 1,
            "slot reuse advanced the generation"
        );

        // Fabricate the stale IoMem cap on a LIVE edge — only the
        // generation differs, so the rejection isolates the generation
        // check (not edge death).
        let parent = space.test_slot_cap(root, 0).expect("self cap");
        let (enode, egen) =
            CapabilitySpace::test_derive_cdt_node(parent.cdt_node, parent.cdt_gen)
                .expect("live edge under the root");
        let mut stale = Capability::for_object(
            CapType::IoMem,
            CapRights::ALL,
            crate::cap::capability::ObjectHandle {
                id: slot_id,
                generation: gen0,
            },
        );
        stale.cdt_node = enode;
        stale.cdt_gen = egen;
        assert!(
            !space.cap_usable(&stale),
            "a stale-generation IoMem cap must not resolve the Frame slot"
        );
        assert!(
            space.cap_usable(&frame_cap),
            "the live Frame cap resolves"
        );
    }
}
