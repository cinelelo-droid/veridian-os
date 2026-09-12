//! FASE 19.8 / R-19-3 §3.7 — the bounded orphan sweep: registry objects
//! that lost their last valid capability without a reclaim trigger seeing
//! them are collected from a persistent cursor, honoring `reclaim_pins`.
//!
//! Software model evidence only — no hardware claim.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::vm::{self, GmemBackendState, VmBackendState, VmmBackend};

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Bigger than the registry: one call covers every slot once.
    const FULL_SWEEP: usize = usize::MAX;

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
        vm::reset_vm_authorities();
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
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

    fn install_authority(space: &mut CapabilitySpace, root: u64, slot: usize) {
        let authority_ref = vm::register_vm_authority().expect("authority registration");
        space
            .bind_vm_authority_to_cnode_slot(crate::cnode_h(&*space, root), 0, slot, authority_ref)
            .expect("authority mint");
    }

    fn model_vm_create(
        space: &mut CapabilitySpace,
        root: u64,
        auth_cptr: u64,
        dest_slot: usize,
    ) -> u64 {
        space
            .vm_create(
                crate::cnode_h(&*space, root),
                auth_cptr,
                0,
                dest_slot,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("vm create");
        space
            .test_slot_cap(root, dest_slot)
            .expect("vm cap")
            .object_ref
    }

    /// F-4 shape: an object that was allocated but never got a cap (the
    /// create path bailed after `alloc_*`) is collected by the sweep.
    /// A teardown-eligible `DmaDomain` (Quiesced) is freed; a Created one
    /// is retained for the 19.9 kernel-initiated quiesce.
    #[test]
    fn orphan_sweep_collects_an_object_with_no_caps() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, _root) = fresh_space();

        // Allocated, never capped — the F-4 leak shape.
        let eligible = space.test_alloc_dma_domain().expect("alloc domain");
        space
            .dma_domain_object_mut(eligible.id)
            .expect("domain object")
            .lifecycle = crate::dma_domain::DmaDomainLifecycle::Quiesced;
        let ineligible = space.test_alloc_dma_domain().expect("alloc domain 2");
        // `ineligible` stays `Created` — not teardown-eligible.

        let report = space.orphan_sweep(FULL_SWEEP);
        assert!(report.freed >= 1);
        assert!(
            space.dma_domain_object(eligible.id).is_none(),
            "eligible orphan domain is reclaimed"
        );
        assert!(
            space.dma_domain_object(ineligible.id).is_some(),
            "non-Quiesced domain is retained, not freed"
        );
        assert!(report.pinned >= 1);
    }

    /// F-7 shape: an `IoMem` registry entry whose cap vanished is swept
    /// through the shared `frames` table (classified by address, the same
    /// rule `retype_into_slot` applies).
    #[test]
    fn orphan_sweep_collects_leaked_iomem_entries() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        // object_ref=8 → phys 0x8000, outside the usable window → IoMem.
        space
            .test_insert_cap(
                root,
                1,
                Capability::new(CapType::IoMem, CapRights::ALL, 8),
            )
            .expect("iomem cap");
        assert!(space.frame_object(8).is_some());
        space.test_remove_cap(root, 1);

        let report = space.orphan_sweep(FULL_SWEEP);
        assert!(report.freed >= 1);
        assert!(
            space.frame_object(8).is_none(),
            "F-7: the leaked IoMem entry is reclaimed"
        );
    }

    /// A `Frame`/`IoMem` still DMA-mapped (`dma_ref_count > 0`, set through
    /// the real `dma_domain_map` path) is pinned; unmapping lets the next
    /// pass collect it.
    #[test]
    fn orphan_sweep_respects_dma_ref_count() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let frame_id = space.test_create_frame(root, 1).expect("frame");
        let (_domain_id, _gen) = space
            .test_create_dma_domain(root, 4)
            .expect("domain");
        space
            .dma_domain_map(
                crate::cnode_h(&*space, root),
                4,
                1,
                0x1_0000,
                0x1000,
                crate::dma_domain::DMA_PERM_READ,
            )
            .expect("map frame — dma_ref_count = 1");
        space.test_remove_cap(root, 1);

        let report = space.orphan_sweep(FULL_SWEEP);
        assert!(report.pinned >= 1, "DMA-pinned frame is retained");
        assert!(space.frame_object(frame_id).is_some());

        space
            .dma_domain_unmap(crate::cnode_h(&*space, root), 4, 0x1_0000, 0x1000)
            .expect("unmap — dma_ref_count = 0");
        let report = space.orphan_sweep(FULL_SWEEP);
        assert!(report.freed >= 1);
        assert!(space.frame_object(frame_id).is_none());
    }

    /// An untyped with a live carved child is pinned; once the child is
    /// collected the parent frees on the next pass.
    #[test]
    fn orphan_sweep_respects_untyped_parentage() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let ut = UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 16, 4);
        let handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
            )
            .expect("untyped cap");
        let frame_cap = space
            .retype_into_slot(crate::cnode_h(&*space, root), handle, CapRights::ALL, 2, CapType::Frame, 12, 1)
            .expect("retype frame");
        let frame_id = frame_cap.object_ref;

        // Orphan the untyped; its child still lives.
        space.test_remove_cap(root, 1);
        let report = space.orphan_sweep(FULL_SWEEP);
        assert!(report.pinned >= 1);
        assert!(
            space.untyped_object(handle.id).is_some(),
            "untyped pinned by its live child"
        );

        // Remove the child cap: one sweep frees the frame (the untyped is
        // visited before the frame and is still pinned at that point); the
        // next pass frees the parent and returns the range to the PMM.
        space.test_remove_cap(root, 2);
        let _ = space.orphan_sweep(FULL_SWEEP);
        assert!(
            space.frame_object(frame_id).is_none(),
            "child frame collected first"
        );
        assert!(
            space.untyped_object(handle.id).is_some(),
            "parent still pinned until the next pass"
        );
        let report = space.orphan_sweep(FULL_SWEEP);
        assert!(report.freed >= 1);
        assert!(space.untyped_object(handle.id).is_none());
        let log = PMM.lock().take_free_log();
        assert!(
            log.iter()
                .any(|(base, order, _)| *base == PhysAddr::new(0xA0_0000) && *order == 4),
            "untyped range returned to the PMM"
        );
    }

    /// A `GuestMemory` with no cap is still owned by its live `Vm` object
    /// (`vm.gmem_id`) — the sweep must not free it.
    #[test]
    fn orphan_sweep_respects_a_gmem_referenced_by_a_live_vm() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        install_authority(&mut space, root, 1);
        let vm_id = model_vm_create(&mut space, root, 1, 2);
        let gmem_id = space.vm_object(vm_id).expect("vm").gmem_id;
        assert!(space.gmem_object(gmem_id).is_some());
        // No GuestMemory cap was ever minted — it is an orphan candidate
        // whose only owner is the Vm object itself.
        assert!(!space.object_referenced(
            CapType::GuestMemory,
            space
                .test_handle_for(CapType::GuestMemory, gmem_id)
                .expect("live gmem handle")
        ));

        let report = space.orphan_sweep(FULL_SWEEP);
        assert!(report.pinned >= 1);
        assert!(
            space.gmem_object(gmem_id).is_some(),
            "gmem pinned by the live Vm that owns it"
        );
    }

    /// An `Entered` vCPU cannot be detached — the sweep retains it even
    /// when its cap is gone.
    #[test]
    fn orphan_sweep_respects_an_entered_vcpu() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        install_authority(&mut space, root, 1);
        let vm_id = model_vm_create(&mut space, root, 1, 2);
        let _table_slot = space.vcpu_create(crate::cnode_h(&*space, root), 2, 0, 3).expect("vcpu");
        let vcpu_id = space
            .vm_object(vm_id)
            .expect("vm")
            .vcpu_table[0]
            .expect("table slot");

        // Orphan the vCPU and mark it in-flight.
        space.test_remove_cap(root, 3);
        space
            .vcpu_object_mut(vcpu_id)
            .expect("vcpu object")
            .latch
            .lock()
            .run_state = vm::VcpuRunState::Entered { cpu: 0, runner: 0 };

        let report = space.orphan_sweep(FULL_SWEEP);
        assert!(report.pinned >= 1);
        assert!(
            space.vcpu_object(vcpu_id).is_some(),
            "in-flight vCPU is retained, not detached under the runner"
        );

        // Parked again → the sweep collects it and clears the Vm's table.
        space
            .vcpu_object_mut(vcpu_id)
            .expect("vcpu object")
            .latch
            .lock()
            .run_state = vm::VcpuRunState::Parked;
        let _ = space.orphan_sweep(FULL_SWEEP);
        assert!(space.vcpu_object(vcpu_id).is_none());
        assert_eq!(space.vm_object(vm_id).expect("vm").vcpu_table[0], None);
    }

    /// The sweep visits `budget` registry slots per call from a persistent
    /// cursor — bounded work, progress across calls.
    #[test]
    fn orphan_sweep_is_bounded_by_its_budget_and_makes_progress() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, _root) = fresh_space();

        // Three orphan untypeds (no caps) in the untypeds table — which
        // follows the cnodes table in the flat cursor order.
        for i in 0..3u64 {
            let ut = UntypedMemory::new_owned(
                PhysAddr::new(0xA0_0000 + i * 0x1_0000),
                12,
                0,
            );
            space.alloc_untyped(ut).expect("alloc untyped");
        }

        // Budget = exactly the cnodes table: the first call walks all 256
        // cnode slots and frees nothing (the only occupied one is the
        // referenced root).
        let r1 = space.orphan_sweep(256);
        assert_eq!(r1.scanned, 1, "only the live root CNode was occupied");
        assert_eq!(r1.freed, 0);

        // Next call covers the 256-slot untypeds table: all three orphans
        // are collected.
        let r2 = space.orphan_sweep(256);
        assert_eq!(r2.freed, 3, "the three orphan untypeds");
    }

    /// NEW-3 (§19.C2): the clean-revolution clear must not clobber a set
    /// that landed mid-revolution — even behind the cursor. The
    /// `TEST_ORPHAN_MIDREV` seam fires `mark_orphan_work` inside the
    /// first clean revolution, just before the clear: the epoch bump
    /// makes the drainer's `compare_exchange` fail, the pending bit
    /// survives at return (the drain exits on the visit cap with the
    /// flag still set), and the work stays signalled for the next drain.
    /// Mutation criterion: revert the clear to an unconditional
    /// `store(false)` (or a set-only `fetch_or` that does not bump the
    /// epoch) → the mid-revolution set is clobbered and the flag
    /// assertion fails.
    #[test]
    fn orphan_flag_survives_a_mid_revolution_set() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, _root) = fresh_space();

        CapabilitySpace::test_set_orphan_work_pending(true);
        CapabilitySpace::test_arm_orphan_midrev();
        space.drain_pending_reclaim_for();
        assert!(
            CapabilitySpace::test_orphan_work_pending(),
            "NEW-3: a mid-revolution set survives the clean-revolution clear"
        );

        // Leave the signal clean for the next test: a second drain with
        // no pending work completes a clean revolution and clears it.
        space.drain_pending_reclaim_for();
        assert!(
            !CapabilitySpace::test_orphan_work_pending(),
            "a following clean revolution clears the bit"
        );
    }
}
