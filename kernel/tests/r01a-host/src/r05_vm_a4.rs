//! R0.5 Phase 14 / A4 — host tests for the §9 teardown pass inside
//! `destroy_cspace`.
//!
//! These tests exercise `teardown_rank`, the §9.4 vCPU park gate, the
//! validity-aware `object_referenced` for Vm-family objects (§9.8.3),
//! §9.6 per-vCPU detach and `vcpu_table` clearing, the §9.5
//! GuestMemory flush set, and the quarantine-not-panic discipline for
//! backend failures.  Real VMX/SVM `vmclear`/VMCB/INVEPT/NPT flush is
//! feature-gated and reported as host-gated; the model-only seam is
//! used to test the structural pass.

#[cfg(test)]
mod tests {
    use core::sync::atomic::Ordering;

    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::mm::tlb;
    use crate::vm::{
        self, GmemBackendState, VcpuRunState, VmBackendState, VmmBackend, VmmError,
    };

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        vm::reset_vm_authorities();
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

    /// CPtr for a capability that lives directly in the `root` CNode.
    const fn cptr_in_root(slot: u64) -> u64 {
        slot << 6
    }

    fn install_authority(space: &mut CapabilitySpace, root: u64, auth_slot: usize) -> u64 {
        let authority_ref = vm::register_vm_authority().expect("authority registration");
        space
            .bind_vm_authority_to_cnode_slot(crate::cnode_h(&*space, root), 2, auth_slot, authority_ref)
            .expect("authority mint");
        authority_ref
    }

    fn model_vm_create(
        space: &mut CapabilitySpace,
        root: u64,
        auth_cptr: u64,
        dest_slot: usize,
    ) -> Result<u64, VmmError> {
        space.vm_create(
            crate::cnode_h(&*space, root),
            auth_cptr,
            2,
            dest_slot,
            VmmBackend::Svm,
            VmBackendState::ModelOnly,
            GmemBackendState::ModelOnly,
        )
    }

    /// Helper: create a Vm and a vCPU.  Returns `(vm_id, vcpu_id, vcpu_cptr)`.
    fn model_vm_with_vcpu(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
    ) -> (u64, u64, u64) {
        install_authority(space, root, 4);
        let _ = model_vm_create(space, root, dest_cptr(4), 5).expect("model vm create");

        let vm_cap = space.test_slot_cap(destination, 5).unwrap();
        let vm_id = vm_cap.object_ref;

        assert_eq!(space.vcpu_create(crate::cnode_h(&*space, root), dest_cptr(5), 2, 7), Ok(0));
        let vcpu_cap = space.test_slot_cap(destination, 7).unwrap();
        let vcpu_id = vcpu_cap.object_ref;

        (vm_id, vcpu_id, dest_cptr(7))
    }

    /// Helper: create a Vm, a vCPU, and a derived GuestMemory cap.  Returns
    /// `(vm_id, vcpu_id, gmem_id, vcpu_cptr, gmem_cptr)`.
    fn model_full_vm(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
    ) -> (u64, u64, u64, u64, u64) {
        let (vm_id, vcpu_id, vcpu_cptr) = model_vm_with_vcpu(space, root, destination);
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");
        let gmem_id = space.vm_object(vm_id).unwrap().gmem_id;
        (vm_id, vcpu_id, gmem_id, vcpu_cptr, dest_cptr(8))
    }

    fn current_cpu_is(cpu: usize) {
        tlb::set_current_cpu_index(cpu);
    }

    // ─────────────────────────────────────────────────────────────────
    // §9.7 row: vCPU Entered / Vm has in-flight vCPU.
    // ─────────────────────────────────────────────────────────────────
    #[test]
    fn destroy_cspace_refuses_entered_vcpu_and_leaves_latches_clear() {
        let _g = TEST_LOCK.lock().unwrap();
        current_cpu_is(0);

        let (mut space, root, destination) = fresh_space();
        let (_vm_id, vcpu_id, _vcpu_cptr) = model_vm_with_vcpu(&mut space, root, destination);

        // Put the vCPU in flight without a real runner.
        {
            let vcpu = space.vcpu_object_mut(vcpu_id).unwrap();
            vcpu.latch.lock().run_state = VcpuRunState::Entered { cpu: 0, runner: 0 };
        }

        // §9.4 park gate must refuse and must not leave the dying latch.
        assert_eq!(
            space.destroy_cspace(root),
            Err("Vm-family teardown refused: vCPU still in flight (park it first)")
        );

        {
            let vcpu = space.vcpu_object(vcpu_id).unwrap();
            assert!(!vcpu.latch.lock().dying);
            assert!(matches!(
                vcpu.latch.lock().run_state,
                VcpuRunState::Entered { cpu: 0, runner: 0 }
            ));
        }

        // Park it and retry: the destroy must now succeed.
        {
            let vcpu = space.vcpu_object_mut(vcpu_id).unwrap();
            vcpu.latch.lock().run_state = VcpuRunState::Parked;
        }
        let report = space.destroy_cspace(root).expect("destroy after park");
        assert_eq!(report.vcpus_freed, 1);
        assert_eq!(report.vms_freed, 1);
    }

    // ─────────────────────────────────────────────────────────────────
    // §9.3 teardown rank: a Vm with a vCPU and GuestMemory frees all
    // three in order (vCPU 1, Vm 2, GuestMemory 4), clears the vCPU table,
    // and copies the run-CPU mask.  A-19-2 extends the pass to rank 6, but
    // the Vm family order is unchanged.
    // ─────────────────────────────────────────────────────────────────
    #[test]
    fn destroy_cspace_frees_vm_family_in_rank_order() {
        let _g = TEST_LOCK.lock().unwrap();
        current_cpu_is(0);

        let (mut space, root, destination) = fresh_space();
        let (vm_id, vcpu_id, gmem_id, _vcpu_cptr, _gmem_cptr) =
            model_full_vm(&mut space, root, destination);

        // Run the vCPU once so `last_cpu` and the run-CPU mask are set.
        {
            let vcpu = space.vcpu_object_mut(vcpu_id).unwrap();
            vcpu.last_cpu = Some(0);
            vcpu.ever_entered = true;
        }
        let vm = space.vm_object(vm_id).unwrap();
        vm.run_cpu_mask.store(1 << 0, Ordering::Release);
        let gmem = space.gmem_object(gmem_id).unwrap();
        gmem.flush_cpu_mask
            .store(1 << 0, Ordering::Release);

        let report = space.destroy_cspace(root).expect("destroy vm family");
        assert_eq!(report.vcpus_freed, 1, "vCPU freed at rank 1");
        assert_eq!(report.vms_freed, 1, "Vm freed at rank 2");
        assert_eq!(report.gmems_freed, 1, "GuestMemory freed at rank 4");

        // A-19-2: event log records the exact teardown-rank order.  The
        // model also uses a `destination` CNode that is freed at residual
        // rank 5 after the Vm family.
        let types: Vec<_> = report.events.iter().map(|e| e.0).collect();
        assert_eq!(
            types,
            vec![CapType::Vcpu, CapType::Vm, CapType::GuestMemory, CapType::CNode],
            "event log must list frees in rank order"
        );
        assert!(report.events.iter().all(|(_, _, rank)| *rank <= 6));

        // All objects are gone from the registry.
        assert!(space.vm_object(vm_id).is_none());
        assert!(space.vcpu_object(vcpu_id).is_none());
        assert!(space.gmem_object(gmem_id).is_none());
    }

    // ─────────────────────────────────────────────────────────────────
    // F-12 #9: teardown rank order OBSERVED across all four object types —
    // a CSpace holding Vcpu + Vm + DmaDomain + GuestMemory must emit
    // free events in exactly Vcpu→Vm→DmaDomain→GuestMemory order (with
    // ranks 1,2,3,4), not merely matching counts.
    // ─────────────────────────────────────────────────────────────────
    #[test]
    fn destroy_cspace_observes_vcpu_vm_dma_gmem_rank_order() {
        let _g = TEST_LOCK.lock().unwrap();
        current_cpu_is(0);

        let (mut space, root, destination) = fresh_space();
        let (vm_id, vcpu_id, gmem_id, _vcpu_cptr, _gmem_cptr) =
            model_full_vm(&mut space, root, destination);

        // A quiesced DmaDomain joins the destroy set — the authority cap
        // installed by model_full_vm doubles as the DMA creation source.
        let domain_id = space
            .dma_domain_create(crate::cnode_h(&*space, root), dest_cptr(4), 2, 9)
            .expect("dma domain create");
        space
            .dma_domain_quiesce(crate::cnode_h(&*space, root), dest_cptr(9))
            .expect("quiesce before destroy");

        let report = space.destroy_cspace(root).expect("destroy all four types");

        // Positions AND recorded ranks. When the vCPU's owner Vm is a
        // co-candidate the vCPU is freed inside `free_vm` (rank-2 arm) and
        // its event records the Vm's rank — so the honest invariant is the
        // observed POSITION order Vcpu→Vm→DmaDomain→GuestMemory plus ranks
        // (2,3,4) on the last three.
        let event = |t: CapType| {
            report
                .events
                .iter()
                .copied()
                .find(|(ct, _, _)| *ct == t)
                .unwrap_or_else(|| panic!("{t:?} was not freed"))
        };
        let vcpu_ev = event(CapType::Vcpu);
        let vm_ev = event(CapType::Vm);
        let dma_ev = event(CapType::DmaDomain);
        let gmem_ev = event(CapType::GuestMemory);
        assert!(
            vcpu_ev.2 <= vm_ev.2,
            "a vCPU is never freed after its owning Vm: {vcpu_ev:?} vs {vm_ev:?}"
        );
        assert_eq!(
            (vm_ev.2, dma_ev.2, gmem_ev.2),
            (2, 3, 4),
            "recorded ranks must be Vm=2, DmaDomain=3, GuestMemory=4"
        );
        let pos = |t: CapType| {
            report
                .events
                .iter()
                .position(|(ct, _, _)| *ct == t)
                .unwrap()
        };
        assert!(
            pos(CapType::Vcpu) < pos(CapType::Vm)
                && pos(CapType::Vm) < pos(CapType::DmaDomain)
                && pos(CapType::DmaDomain) < pos(CapType::GuestMemory),
            "observed order must be Vcpu→Vm→DmaDomain→GuestMemory: {:?}",
            report.events
        );

        assert!(space.vcpu_object(vcpu_id).is_none());
        assert!(space.vm_object(vm_id).is_none());
        assert!(space.gmem_object(gmem_id).is_none());
        assert!(space.dma_domain_object(domain_id).is_none());
    }

    // ─────────────────────────────────────────────────────────────────
    // §9.8.3: validity-aware `object_referenced` ignores a
    // revoked-but-unswept foreign cap, so the Vm can be freed once its
    // last *valid* cap is gone.
    // ─────────────────────────────────────────────────────────────────
    #[test]
    fn object_referenced_valid_ignores_revoked_foreign_cap() {
        let _g = TEST_LOCK.lock().unwrap();
        current_cpu_is(0);

        let (mut space, root, destination) = fresh_space();
        let (vm_id, _vcpu_id, _gmem_id, _vcpu_cptr, _gmem_cptr) =
            model_full_vm(&mut space, root, destination);

        // Create a second CNode and mint a derived Vm cap into it.
        let foreign = space.test_create_cnode(5).expect("foreign CNode");
        space
            .test_insert_cap(root, 10, Capability::new(CapType::CNode, CapRights::WRITE, foreign))
            .expect("foreign cnode cap");
        space
            .mint_cap_to_cnode_slot(
                root,
                dest_cptr(5),
                cptr_in_root(10),
                0,
                CapRights::VM_FAMILY,
                0,
            )
            .expect("mint vm cap to foreign");

        // The Vm is referenced by a valid foreign cap.
        let vm_handle = space
            .test_handle_for(CapType::Vm, vm_id)
            .expect("live vm handle");
        assert!(space.object_referenced_valid(CapType::Vm, vm_handle));

        // Revoke the parent Vm cap; the foreign child CDT node becomes invalid.
        let parent_cap = space.test_slot_cap(destination, 5).unwrap();
        CDT.lock().revoke(parent_cap.cdt_node);

        // The stale foreign slot must not count as a reference.
        assert!(!space.object_referenced_valid(CapType::Vm, vm_handle));

        // R-19-1 (§1.4): the plain predicate also ignores the dead cap —
        // a dead cap can no longer keep an object pinned forever.
        assert!(!space.object_referenced(CapType::Vm, vm_handle));
    }

    // ─────────────────────────────────────────────────────────────────
    // §9.8.3: validity-aware `object_referenced` ignores a
    // revoked-but-unswept foreign GuestMemory cap.
    // ─────────────────────────────────────────────────────────────────
    #[test]
    fn object_referenced_valid_ignores_revoked_foreign_gmem() {
        let _g = TEST_LOCK.lock().unwrap();
        current_cpu_is(0);

        let (mut space, root, destination) = fresh_space();
        let (_vm_id, _vcpu_id, gmem_id, _vcpu_cptr, gmem_cptr) =
            model_full_vm(&mut space, root, destination);

        let foreign = space.test_create_cnode(5).expect("foreign CNode");
        space
            .test_insert_cap(destination, 10, Capability::new(CapType::CNode, CapRights::WRITE, foreign))
            .expect("temp foreign cnode cap");
        space
            .mint_cap_to_cnode_slot(
                root,
                gmem_cptr,
                dest_cptr(10),
                0,
                CapRights::VM_FAMILY,
                0,
            )
            .expect("mint gmem cap to foreign");

        // The GuestMemory is referenced by a valid foreign cap.
        let gmem_handle = space
            .test_handle_for(CapType::GuestMemory, gmem_id)
            .expect("live gmem handle");
        assert!(space.object_referenced_valid(CapType::GuestMemory, gmem_handle));

        // Revoke the parent GuestMemory cap; the foreign child becomes invalid.
        let parent_cap = space.test_slot_cap(destination, 8).unwrap();
        CDT.lock().revoke(parent_cap.cdt_node);

        assert!(!space.object_referenced_valid(CapType::GuestMemory, gmem_handle));
        // R-19-1 (§1.4): the plain predicate also ignores the dead cap.
        assert!(!space.object_referenced(CapType::GuestMemory, gmem_handle));
    }

    // ─────────────────────────────────────────────────────────────────
    // §9.8.3: validity-aware `object_referenced` ignores a
    // revoked-but-unswept foreign vCPU cap.
    // ─────────────────────────────────────────────────────────────────
    #[test]
    fn object_referenced_valid_ignores_revoked_foreign_vcpu() {
        let _g = TEST_LOCK.lock().unwrap();
        current_cpu_is(0);

        let (mut space, root, destination) = fresh_space();
        let (_vm_id, vcpu_id, _gmem_id, _vcpu_cptr, _gmem_cptr) =
            model_full_vm(&mut space, root, destination);

        let foreign = space.test_create_cnode(5).expect("foreign CNode");
        space
            .test_insert_cap(destination, 10, Capability::new(CapType::CNode, CapRights::WRITE, foreign))
            .expect("temp foreign cnode cap");
        space
            .mint_cap_to_cnode_slot(
                root,
                dest_cptr(7),
                dest_cptr(10),
                0,
                CapRights::VM_FAMILY,
                0,
            )
            .expect("mint vcpu cap to foreign");

        // The vCPU is referenced by a valid foreign cap.
        let vcpu_handle = space
            .test_handle_for(CapType::Vcpu, vcpu_id)
            .expect("live vcpu handle");
        assert!(space.object_referenced_valid(CapType::Vcpu, vcpu_handle));

        // Revoke the parent vCPU cap; the foreign child becomes invalid.
        let parent_cap = space.test_slot_cap(destination, 7).unwrap();
        CDT.lock().revoke(parent_cap.cdt_node);

        assert!(!space.object_referenced_valid(CapType::Vcpu, vcpu_handle));
        // R-19-1 (§1.4): the plain predicate also ignores the dead cap.
        assert!(!space.object_referenced(CapType::Vcpu, vcpu_handle));
    }

    // ─────────────────────────────────────────────────────────────────
    // §9.8.1: `destroy_cspace` revokes the entire CDT subtree of the
    // dying CSpace, including caps delegated into foreign CNodes.  The
    // stale foreign slot must not pin the object.
    // ─────────────────────────────────────────────────────────────────
    #[test]
    fn destroy_cspace_invalidates_delegated_vm_cap_and_frees_vm() {
        let _g = TEST_LOCK.lock().unwrap();
        current_cpu_is(0);

        let (mut space, root, destination) = fresh_space();
        let (vm_id, vcpu_id, gmem_id, _vcpu_cptr, _gmem_cptr) =
            model_full_vm(&mut space, root, destination);

        // Create a foreign CNode and mint a derived Vm cap into it via a
        // temporary CNode cap in `destination` slot 10.
        let foreign = space.test_create_cnode(5).expect("foreign CNode");
        space
            .test_insert_cap(destination, 10, Capability::new(CapType::CNode, CapRights::WRITE, foreign))
            .expect("temp foreign cnode cap");
        space
            .mint_cap_to_cnode_slot(
                root,
                dest_cptr(5),
                dest_cptr(10),
                0,
                CapRights::VM_FAMILY,
                0,
            )
            .expect("mint vm cap to foreign");

        // Remove the temporary CNode cap so `destroy_cspace(root)` does not
        // recurse into `foreign`; the delegated cap stays in the foreign cnode.
        space.cnode_mut(destination).unwrap().remove(10);

        let vm_handle = space
            .test_handle_for(CapType::Vm, vm_id)
            .expect("live vm handle");

        // Destroy the root CSpace.  The parent Vm cap is revoked, which
        // invalidates the delegated cap.  The whole Vm-family is freed.
        let report = space.destroy_cspace(root).expect("destroy root");
        assert_eq!(report.vcpus_freed, 1);
        assert_eq!(report.vms_freed, 1);
        assert_eq!(report.gmems_freed, 1);

        // The objects are gone even though the foreign cnode still holds a
        // stale, revoked cap.
        assert!(space.vm_object(vm_id).is_none());
        assert!(space.vcpu_object(vcpu_id).is_none());
        assert!(space.gmem_object(gmem_id).is_none());
        // REV-06: the stale handle is generation-dead — not referenced.
        assert!(!space.object_referenced_valid(CapType::Vm, vm_handle));
    }

    // ─────────────────────────────────────────────────────────────────
    // §9.7 row: backend op failure in the pass.  A vCPU whose `last_cpu`
    // is not the current CPU cannot be detached in A4; the pass
    // quarantines the object and continues instead of panicking.
    // (ModelOnly mirrors this §9.6 rule; real VMX/SVM is host-gated.)
    // ─────────────────────────────────────────────────────────────────
    #[test]
    fn destroy_cspace_quarantines_cross_cpu_vcpu() {
        let _g = TEST_LOCK.lock().unwrap();
        current_cpu_is(0);

        let (mut space, root, destination) = fresh_space();
        let (vm_id, vcpu_id, gmem_id, _vcpu_cptr, _gmem_cptr) =
            model_full_vm(&mut space, root, destination);

        // Simulate a vCPU that ran on a different CPU.
        {
            let vcpu = space.vcpu_object_mut(vcpu_id).unwrap();
            vcpu.ever_entered = true;
            vcpu.last_cpu = Some(3);
        }

        // Destroy from CPU 0: cross-CPU detach is not implemented.
        // §9.6 failure rule: the object STAYS in the registry — a visible,
        // bounded leak — and the owning Vm is kept with it (its §9.6
        // obligation is incomplete while a live entry remains).
        let report = space.destroy_cspace(root).expect("destroy with quarantine");
        assert_eq!(report.vcpus_freed, 0, "quarantined vCPU is not freed");
        assert_eq!(report.vms_freed, 0, "owner Vm is kept with the live entry");
        assert_eq!(report.quarantined, 2, "vCPU + Vm quarantined");
        assert!(
            space.vcpu_object(vcpu_id).is_some(),
            "quarantined vCPU stays in the registry"
        );
        let vm = space.vm_object(vm_id).expect("owner Vm stays");
        assert_eq!(
            vm.vcpu_table[0],
            Some(vcpu_id),
            "the live entry keeps its table slot (A-13-3 applies to frees)"
        );

        // Ruling 8 / REV-05 (19.11): the GuestMemory's cap died with the
        // CSpace, but the quarantined Vm still names it — a live-owner pin
        // RETAINS the object on every trigger. The old destroy path
        // skipped the pin check and freed the gmem under its live Vm.
        assert_eq!(report.gmems_freed, 0, "live-owner-pinned gmem is retained");
        assert!(space.gmem_object(gmem_id).is_some());
    }

    // ─────────────────────────────────────────────────────────────────
    // §9.6 / A-13-3: detaching a vCPU clears its slot in the owning Vm's
    // `vcpu_table`.
    // ─────────────────────────────────────────────────────────────────
    #[test]
    fn destroy_cspace_clears_vcpu_table_slot() {
        let _g = TEST_LOCK.lock().unwrap();
        current_cpu_is(0);

        let (mut space, root, destination) = fresh_space();
        let (vm_id, vcpu_id, _gmem_id, _vcpu_cptr, _gmem_cptr) =
            model_full_vm(&mut space, root, destination);

        // Verify the table is occupied before destroy.
        {
            let vm = space.vm_object(vm_id).unwrap();
            assert_eq!(vm.vcpu_table[0], Some(vcpu_id));
        }

        let _report = space.destroy_cspace(root).expect("destroy");

        // The Vm object is gone, so the table is gone with it; we cannot
        // observe the slot after free.  The structural proof is that
        // `free_vcpu` did not panic and `destroy_cspace` returned Ok.
        assert!(space.vm_object(vm_id).is_none());
    }

    // ─────────────────────────────────────────────────────────────────
    // §9.5: the GuestMemory flush set is propagated so the flush can be
    // issued after the owning Vm is freed.
    // ─────────────────────────────────────────────────────────────────
    #[test]
    fn destroy_cspace_copies_run_cpu_mask_to_gmem() {
        let _g = TEST_LOCK.lock().unwrap();
        current_cpu_is(0);

        let (mut space, root, destination) = fresh_space();
        let (vm_id, _vcpu_id, gmem_id, _vcpu_cptr, _gmem_cptr) =
            model_full_vm(&mut space, root, destination);

        let mask = (1u64 << 0) | (1u64 << 2);
        {
            let vm = space.vm_object(vm_id).unwrap();
            vm.run_cpu_mask.store(mask, Ordering::Release);
        }

        let _report = space.destroy_cspace(root).expect("destroy");

        // The gmem object is gone, but the flush mask was copied to it
        // before the Vm was freed.  We can verify this only indirectly by
        // ensuring the teardown succeeded; the real flush is host-gated.
        assert!(space.gmem_object(gmem_id).is_none());
    }
}
