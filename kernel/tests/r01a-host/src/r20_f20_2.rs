//! FASE 20.6a / F-20-2 — generation-exact root identity at every
//! capability-bearing entry point.
//!
//! Pre-fix the syscall arms reduced `current_cspace_root()` to
//! `object_ref` (a bare u64) and the CAP_SPACE internals resolved the
//! root by index inside the hold — a revoke+recycle between validation
//! and use walked/installed into the recycled occupant. The fix makes
//! each entry point take the `ObjectHandle` and gate on
//! `slot_matches_handle` inside the hold; the stale generation is
//! refused before any mutation. Software-model evidence only.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::mm::vmm;
    use crate::sched::scheduler;
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    use crate::platform::device_tree::AuthorityGrantClass;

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

    /// Root CNode (radix 6) + self-cap — same fixture shape as r20_c2n1.
    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        setup_usable_ram();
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
            .expect("root self-cap");
        (space, root)
    }

    /// Recycle the root slot: free the object, re-allocate at the same
    /// index (registry bumps the generation). Returns the recycled id
    /// (asserted equal — same index) so callers can rebuild fixtures.
    fn recycle_root(space: &mut CapabilitySpace, root: u64) {
        space.test_free_cnode(root);
        let recycled = space.test_create_cnode(6).expect("recycled root");
        assert_eq!(
            recycled, root,
            "allocator must reuse the freed index for the recycle test"
        );
        space
            .test_insert_cap(
                recycled,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, recycled),
            )
            .expect("recycled self-cap");
    }

    #[test]
    fn recycle_bumps_generation_and_stale_handle_is_refused() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root) = fresh_space();
        let stale = crate::cnode_h(&space, root);
        recycle_root(&mut space, root);
        let live = crate::cnode_h(&space, root);
        assert_eq!(stale.id, live.id, "same index recycled");
        assert_ne!(
            stale.generation, live.generation,
            "recycle must bump the slot generation"
        );

        // Every gated entry point refuses the stale handle.
        assert!(space.dma_domain_create(stale, 0, 0, 1).is_err());
        assert!(space
            .dma_domain_map(stale, 1, 1, 0x1_0000, 0x1000, 1)
            .is_err());
        assert!(space.dma_domain_unmap(stale, 1, 0x1_0000, 0x1000).is_err());
        assert!(space.dma_domain_quiesce(stale, 1).is_err());
        assert!(space.dma_domain_get_fault(stale, 1).is_err());
        assert!(space.dma_domain_attach_device(stale, 1, 2).is_err());
        assert!(space.dma_domain_detach_device(stale, 1, 2).is_err());
        assert!(space
            .vm_create(
                stale,
                0,
                0,
                1,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .is_err());
        assert!(space.vcpu_create(stale, 0, 0, 1).is_err());
        assert!(space.vm_derive_gmem(stale, 0, 0, 1).is_err());
        assert!(space.gmem_map(stale, 1, 1, 0, 0).is_err());
        assert!(space.gmem_unmap(stale, 1, 0).is_err());
        assert!(space.vm_inject_interrupt(stale, 1, 0).is_err());
        assert!(space.vm_set_msr_intercept(stale, 1, 0, 0).is_err());
        assert!(space.vm_set_io_intercept(stale, 1, 0, 0).is_err());
        assert!(space.vcpu_pause(stale, 1).is_err());
        assert!(space
            .bind_virtio_to_cnode_slot(stale, 0, 1, 0xA1, CapRights::ALL)
            .is_err());
        assert!(space
            .test_install_authority_cap(stale, 0, 1, AuthorityGrantClass::VmHosting)
            .is_err());
    }

    #[test]
    fn stale_root_leaves_no_mutation() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root) = fresh_space();
        // Live untyped as the retype source — the *root* goes stale.
        let ut = space
            .alloc_untyped(UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 20, 8))
            .expect("untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::new(CapType::Untyped, CapRights::ALL, ut.id),
            )
            .expect("untyped cap");

        let stale = crate::cnode_h(&space, root);
        let ut_h = crate::untyped_h(&space, ut.id);
        recycle_root(&mut space, root);

        // Retype through the recycled root's stale handle: refused, and
        // the untyped watermark is untouched (zero mutation).
        let before = space.untyped_object(ut.id).expect("untyped").watermark;
        assert!(space
            .retype_into_slot(stale, ut_h, CapRights::ALL, 2, CapType::Frame, 12, 1,
                space.test_untyped_cap_edge(ut_h.id))
            .is_err());
        let after = space.untyped_object(ut.id).expect("untyped").watermark;
        assert_eq!(before, after, "refused retype must not bump the watermark");
        assert!(
            space.test_slot_cap(root, 2).is_none(),
            "refused retype must not install a cap"
        );
    }

    #[test]
    fn recycled_source_untyped_handle_is_refused() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root) = fresh_space();
        let ut = space
            .alloc_untyped(UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 20, 8))
            .expect("untyped");
        let stale_ut = crate::untyped_h(&space, ut.id);
        // Recycle the untyped slot: free + re-alloc reuses the index.
        space.test_free_untyped(ut.id);
        let ut2 = space
            .alloc_untyped(UntypedMemory::new_owned(PhysAddr::new(0xB0_0000), 20, 8))
            .expect("recycled untyped");
        assert_eq!(ut2.id, ut.id, "untyped index recycled");
        assert_ne!(stale_ut.generation, ut2.generation);

        let root_h = crate::cnode_h(&space, root);
        assert!(space
            .retype_into_slot(root_h, stale_ut, CapRights::ALL, 2, CapType::Frame, 12, 1,
                space.test_untyped_cap_edge(stale_ut.id))
            .is_err());
        assert!(
            space.test_slot_cap(root, 2).is_none(),
            "stale source handle must install nothing"
        );
    }

    #[test]
    fn live_handle_after_recycle_still_works() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root) = fresh_space();
        recycle_root(&mut space, root);
        // The *live* handle for the recycled root passes the same gates.
        let live = crate::cnode_h(&space, root);
        let ut = space
            .alloc_untyped(UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 20, 8))
            .expect("untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::new(CapType::Untyped, CapRights::ALL, ut.id),
            )
            .expect("untyped cap into recycled root");
        space
            .retype_into_slot(
                live,
                crate::untyped_h(&space, ut.id),
                CapRights::ALL,
                2,
                CapType::Frame,
                12,
                1,
                space.test_untyped_cap_edge(ut.id))
            .expect("live root + live source retype succeeds");
        assert!(
            space.test_slot_cap(root, 2).is_some(),
            "cap installed under the recycled root"
        );
    }
}
