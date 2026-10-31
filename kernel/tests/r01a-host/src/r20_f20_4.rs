//! FASE 20.6d / F-20-4 — retained-frame re-drive: a mapping record whose
//! PTE was cleared but whose acknowledged shootdown timed out is
//! shootdown-PENDING; the next reclaim pass must RE-DRIVE the shootdown
//! (not resolve `translate → None` and drop it as stale bookkeeping).
//!
//! `unmap_frame_translations` and the reclaim pass are REAL production
//! code; `mm::vmm`/`mm::tlb` are the harness mirrors with the
//! `SHOOTDOWN_WEDGED` seam modelling a CPU that never ACKs. Software-
//! model evidence only — no hardware claim.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::{PhysAddr, VirtAddr};
    use crate::mm::pmm::PMM;
    use crate::mm::vmm::{self, PageTableManager};
    use crate::sched::scheduler;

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

    /// Root CNode (radix 6) with its self-cap at slot 0 — same fixture
    /// shape as r20_c2n1.
    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        scheduler::reset_pending_exits();
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        vmm::reset_vspaces();
        vmm::SHOOTDOWN_WEDGED.store(false, core::sync::atomic::Ordering::Relaxed);
        scheduler::DELETE_THREAD_VSPACE_CLASS.lock().clear();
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

    /// Carve a Frame object from a fresh PMM-owned untyped; returns
    /// (frame object id, phys base).
    fn fresh_frame(space: &mut CapabilitySpace, root: u64, ut_slot: usize, frame_slot: u64,
                   ut_base: u64) -> (u64, PhysAddr) {
        let ut = UntypedMemory::new_owned(PhysAddr::new(ut_base), 20, 5);
        let ut_handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                ut_slot,
                Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle),
            )
            .expect("untyped cap");
        let frame_cap = space
            .retype_into_slot(crate::cnode_h(&*space, root), ut_handle, CapRights::ALL, frame_slot, CapType::Frame, 12, 1,
                space.test_untyped_cap_edge(ut_handle.id))
            .expect("retype frame");
        let frame_id = frame_cap.object_ref;
        let phys = space.frame_object(frame_id).expect("frame object").phys_base();
        (frame_id, phys)
    }

    /// Core F-20-4 scenario: wedged shootdown ⇒ record goes
    /// shootdown-pending and the frame is retained; a still-wedged second
    /// pass retains again; once the CPU "recovers" the re-drive ACKs and
    /// the frame is reclaimed.
    #[test]
    fn shootdown_pending_redrive_retains_then_reclaims() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let (frame_id, frame_phys) = fresh_frame(&mut space, root, 1, 2, 0xA0_0000);
        let vspace = PhysAddr::new(0x0300_0000);
        let va = VirtAddr::new(0x0000_0040_0000);
        vmm::register_vspace(vspace, crate::cap::capability::ObjectHandle::NONE);
        PageTableManager::new_for_process(vspace).seed_page(va, frame_phys);
        let root_h = crate::cnode_h(&space, root);
        space
            .frame_object_mut(frame_id)
            .expect("frame object")
            .add_mapping(vspace, va.as_u64(), 0, root_h).expect("add_mapping");

        // CPU wedged: the unmap clears the PTE, the shootdown times out.
        vmm::SHOOTDOWN_WEDGED.store(true, core::sync::atomic::Ordering::Relaxed);
        space
            .revoke_cap_in_slot(root, 2)
            .expect("revoke the frame cap");

        assert!(
            space.frame_object(frame_id).is_some(),
            "F-20-4: frame must be RETAINED while the shootdown is unproven"
        );
        assert!(
            space
                .frame_object(frame_id)
                .expect("frame object")
                .mappings()
                .iter()
                .flatten()
                .any(|m| m.vspace_root == vspace
                    && m.user_vaddr == va.as_u64()
                    && m.shootdown_pending),
            "the record must be marked shootdown-pending (PTE gone, TLB unproven)"
        );
        assert_eq!(
            PageTableManager::new_for_process(vspace).translate(va),
            None,
            "the PTE was already cleared by the timed-out unmap"
        );

        // Still wedged: the re-drive fails and the frame stays retained
        // — critically, the record is NOT dropped on translate→None.
        space.drain_pending_reclaim_for();
        assert!(
            space.frame_object(frame_id).is_some(),
            "wedged re-drive must retain (no stale-bookkeeping drop)"
        );

        // CPU recovered: the re-drive ACKs, the record drops, the frame
        // is reclaimed.
        vmm::SHOOTDOWN_WEDGED.store(false, core::sync::atomic::Ordering::Relaxed);
        space.drain_pending_reclaim_for();
        assert!(
            space.frame_object(frame_id).is_none(),
            "post-recovery re-drive must drop the record and free the frame"
        );
    }

    /// A pending record whose owner vspace dies between the failure and
    /// the re-drive resolves via the Destroyed arm — the tables are
    /// already reclaimed, so the record drops without a flush.
    #[test]
    fn pending_record_drops_when_owner_is_destroyed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let (frame_id, frame_phys) = fresh_frame(&mut space, root, 1, 2, 0xA0_0000);
        let vspace = PhysAddr::new(0x0301_0000);
        let va = VirtAddr::new(0x0000_0040_0000);
        vmm::register_vspace(vspace, crate::cap::capability::ObjectHandle::NONE);
        PageTableManager::new_for_process(vspace).seed_page(va, frame_phys);
        let root_h = crate::cnode_h(&space, root);
        space
            .frame_object_mut(frame_id)
            .expect("frame object")
            .add_mapping(vspace, va.as_u64(), 0, root_h).expect("add_mapping");

        vmm::SHOOTDOWN_WEDGED.store(true, core::sync::atomic::Ordering::Relaxed);
        space
            .revoke_cap_in_slot(root, 2)
            .expect("revoke the frame cap");
        assert!(space.frame_object(frame_id).is_some(), "retained while wedged");

        // Owner vspace destroyed while the record is still pending —
        // its tables (and any stale TLB relevance) died with it.
        vmm::destroy_vspace(vspace, vmm::vspace_generation_of(vspace), &space).expect("destroy_vspace");
        vmm::SHOOTDOWN_WEDGED.store(false, core::sync::atomic::Ordering::Relaxed);
        space.drain_pending_reclaim_for();
        assert!(
            space.frame_object(frame_id).is_none(),
            "destroyed owner drops the pending record; frame reclaimed"
        );
    }
}
