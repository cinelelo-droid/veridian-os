//! FASE 20.6e / F-20-5 — `add_mapping` is fallible: at MAX_MAPPINGS the
//! record insert returns `Err` and `has_mapping_capacity` is the
//! pre-map gate both map syscalls check BEFORE committing a PTE.
//!
//! `FrameObject` is REAL production code (cap::space via #[path]). The
//! syscall arms are kernel-side; the host-model assertion is that the
//! capacity check is observable and the record set is unchanged on
//! refusal. Software-model evidence only.

#[cfg(test)]
mod tests {
    use crate::cap::space::CapabilitySpace;
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::cap::cdt::CDT;
    use crate::mm::pmm::PMM;
    use crate::mm::vmm;
    use crate::sched::scheduler;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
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
        CDT.lock().init(2048);
        PMM.lock().reset();
        scheduler::reset_pending_exits();
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        vmm::reset_vspaces();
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

    /// MAX_MAPPINGS=4: the first four inserts succeed, the fifth is
    /// refused — `has_mapping_capacity` reports full BEFORE the PTE
    /// would be committed, and the record set is untouched.
    #[test]
    fn fifth_mapping_refused_records_unchanged() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let ut = UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 20, 5);
        let ut_handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle),
            )
            .expect("untyped cap");
        let frame_cap = space
            .retype_into_slot(crate::cnode_h(&*space, root), ut_handle, CapRights::ALL, 2, CapType::Frame, 12, 1,
                space.test_untyped_cap_edge(ut_handle.id))
            .expect("retype frame");
        let frame_id = frame_cap.object_ref;
        let root_h = crate::cnode_h(&space, root);

        let frame = space.frame_object_mut(frame_id).expect("frame object");
        for i in 0..4u64 {
            assert!(
                frame.has_mapping_capacity(),
                "slot must be free before insert {i}"
            );
            frame
                .add_mapping(PhysAddr::new(0x0300_0000 + i * 0x1000), 0x40_0000, 0, root_h)
                .expect("first four mappings fit");
        }
        assert!(!frame.has_mapping_capacity(), "record set full at 4");
        assert_eq!(
            frame.add_mapping(PhysAddr::new(0x0304_0000), 0x40_0000, 0, root_h),
            Err("frame mapping record capacity reached"),
            "fifth mapping must be refused, not silently dropped"
        );
        assert_eq!(
            frame.mappings().iter().flatten().count(),
            4,
            "refused insert must leave the record set unchanged"
        );
        assert!(
            frame
                .mappings()
                .iter()
                .flatten()
                .all(|m| m.vspace_root != PhysAddr::new(0x0304_0000)),
            "the refused record must not appear"
        );
    }
}
