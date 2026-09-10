//! FASE 19.6 / R-19-2 slice 2 — IoMem teardown and table sharing.
//!
//! Tests that:
//! - an IoMem slot is reclaimed at residual rank (5);
//! - IoMem never calls PMM::free, even when its slot is parent-less;
//! - Frame and IoMem in the same table are distinguished by generation.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, ParentRef};
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;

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
                root,
                ut_id,
                CapRights::ALL,
                dest_slot as u64,
                CapType::IoMem,
                12,
                1,
            )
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

    /// IoMem has Foreign provenance through its parent untyped and must never
    /// invoke `PMM::free` itself.
    #[test]
    fn iomem_free_never_calls_pmm_free() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let ut_id = install_untyped(&mut space, root, 1, 0xFEC0_0000, 16, 4);
        let _ = retype_iomem_cap(&mut space, root, ut_id, 2);

        let report = space.destroy_cspace(root).expect("destroy root");
        assert_eq!(report.iomems, 1);
        assert_eq!(report.untypeds, 1);

        // The only PMM call should be the untyped free (if at all; in this
        // case the IoMem base is a non-PMM region, but the parent untyped
        // still records order 4 from construction). IoMem itself makes none.
        let log = PMM.lock().take_free_log();
        assert!(
            log.iter().all(|(_, order, _)| *order == 4),
            "only the parent untyped's recorded order may appear"
        );
    }

    /// Frame and IoMem share the `frames` table but must be distinguished by
    /// the identity triple (cap_type, index, generation) and by parent ref.
    #[test]
    fn iomem_and_frame_same_table_distinguished_by_generation() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        // Two untypeds, one in non-RAM (for IoMem) and one in RAM (for Frame).
        let ut_io = install_untyped(&mut space, root, 1, 0xFEC0_0000, 16, 4);
        let ut_ram = install_untyped(&mut space, root, 3, 0xA0_0000, 20, 5);

        let iomem_cap = retype_iomem_cap(&mut space, root, ut_io, 2);
        let frame_cap = retype_frame_cap(&mut space, root, ut_ram, 4);

        // Same table, different types: the (cap_type, index, generation)
        // triple distinguishes the two slots.
        assert_ne!(
            iomem_cap.object_ref, frame_cap.object_ref,
            "Frame and IoMem occupy distinct slots"
        );
        let iomem_parent = space
            .test_slot_parent(CapType::IoMem, iomem_cap.object_ref)
            .expect("IoMem parent");
        let frame_parent = space
            .test_slot_parent(CapType::Frame, frame_cap.object_ref)
            .expect("Frame parent");
        assert!(
            iomem_parent != frame_parent,
            "different source untypeds produce different ParentRef"
        );

        // Destroy frees both and the parent untypeds.
        let report = space.destroy_cspace(root).expect("destroy root");
        assert_eq!(report.iomems, 1);
        assert_eq!(report.frames, 1);
        assert_eq!(report.untypeds, 2);
    }
}
