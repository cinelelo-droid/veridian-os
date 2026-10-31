//! FASE 19.2 / B-4 — host tests for the shared CSpace root UAF fix.
//!
//! The R-19-1/2/3 foundation repair landed the immediate B-4 gate in
//! `SYS_PROCESS_EXIT` and moved the `active_vcpu` consultation into
//! `park_preflight`.  These tests pin both fixes.
//!
//! 1. `process_exit_refuses_cross_vspace_cspace_sharer` — a sibling on a
//!    different VSpace that shares the same CSpace root must still be caught
//!    by the exit scan; the vCPU runner marker makes `delete_thread` refuse.
//! 2. `destroy_cspace_refuses_parked_vcpu_with_active_vcpu_runner` —
//!    `park_preflight` must consult `active_vcpu`, not only `run_state`,
//!    because the `prepare → run` window leaves `run_state == Parked` while
//!    the runner already holds raw object pointers.
//! 3. `destroy_cspace_releases_preflight_latches_on_root_reference_error` —
//!    B-3: `destroy_cspace` must release the `dying` latches taken by
//!    `park_preflight` on *any* post-preflight error path.

#[cfg(test)]
mod tests {
    use core::sync::atomic::Ordering;

    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, process_exit_shared_sibling_gate};
    use crate::mm::address::PhysAddr;
    use crate::sched::scheduler::{
        self, CURRENT_THREAD_IDX, ThreadEntry, TestTcb, THREADS,
    };
    use crate::vm::{self, GmemBackendState, VcpuRunState, VmBackendState, VmmBackend};

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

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

    fn install_authority(space: &mut CapabilitySpace, root: u64, auth_slot: usize) -> u64 {
        let authority_ref = vm::register_vm_authority().expect("authority registration");
        space
            .bind_vm_authority_to_cnode_slot(root, 2, auth_slot, authority_ref)
            .expect("authority mint");
        authority_ref
    }

    /// Create a model-only Vm + one vCPU.  Returns `(vm_id, vcpu_id, vcpu_cptr)`.
    fn model_vm_with_vcpu(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
    ) -> (u64, u64, u64) {
        install_authority(space, root, 4);
        let _ = space
            .vm_create(
                root,
                dest_cptr(4),
                2,
                5,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("model vm create");

        let vm_cap = space.test_slot_cap(destination, 5).unwrap();
        let vm_id = vm_cap.object_ref;

        assert_eq!(space.vcpu_create(root, dest_cptr(5), 2, 7), Ok(0));
        let vcpu_cap = space.test_slot_cap(destination, 7).unwrap();
        let vcpu_id = vcpu_cap.object_ref;

        (vm_id, vcpu_id, dest_cptr(7))
    }

    /// Install a deterministic thread table for the sibling-gate tests.
    fn install_threads() {
        for idx in 0..scheduler::MAX_THREADS {
            *THREADS[idx].lock() = Some(ThreadEntry { tcb: TestTcb::new() });
        }
    }

    fn set_thread_vspace_cspace(idx: usize, vspace: u64, cspace: u64) {
        scheduler::with_tcb_mut(idx, |tcb| {
            tcb.vspace_root = PhysAddr::new(vspace);
            tcb.cspace_root = Some(Capability::new(CapType::CNode, CapRights::ALL, cspace));
        })
        .expect("valid thread index");
    }

    fn set_thread_active_vcpu(idx: usize, vcpu_id: u64) {
        scheduler::with_tcb_mut(idx, |tcb| {
            tcb.active_vcpu.store(vcpu_id, Ordering::Release);
        })
        .expect("valid thread index");
    }

    fn clear_thread_active_vcpu(idx: usize) {
        scheduler::with_tcb_mut(idx, |tcb| {
            tcb.active_vcpu.store(0, Ordering::Release);
        })
        .expect("valid thread index");
    }

    fn set_current_thread(idx: usize) {
        *CURRENT_THREAD_IDX.lock() = Some(idx);
    }

    #[test]
    fn process_exit_refuses_cross_vspace_cspace_sharer_with_active_vcpu() {
        let _g = TEST_LOCK.lock().unwrap();
        install_threads();
        set_current_thread(0);
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, vcpu_id, _vcpu_cptr) = model_vm_with_vcpu(&mut space, root, destination);

        // Thread 0 calls SYS_PROCESS_EXIT; it owns the CSpace being destroyed.
        set_thread_vspace_cspace(0, 0x1000, root);
        // Thread 1 is a sibling on a DIFFERENT VSpace but the SAME CSpace
        // root, and it is inside a vCPU run (the B-4 interleaving).
        set_thread_vspace_cspace(1, 0x2000, root);
        set_thread_active_vcpu(1, vcpu_id);

        let result = process_exit_shared_sibling_gate(0, root, PhysAddr::new(0x1000));
        assert!(
            result.is_err(),
            "cross-VSpace CSpace sharer with active_vcpu must refuse the exit"
        );
        assert_eq!(result, Err("sibling still running"));

        // The refusing sibling is left alive (delete_thread refused it).
        assert!(scheduler::with_tcb_mut(1, |tcb| !tcb.dying).unwrap());

        clear_thread_active_vcpu(1);
    }

    #[test]
    fn destroy_cspace_refuses_parked_vcpu_with_active_vcpu_runner() {
        let _g = TEST_LOCK.lock().unwrap();
        install_threads();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, vcpu_id, _vcpu_cptr) = model_vm_with_vcpu(&mut space, root, destination);

        // The vCPU is Parked (no run_state in flight), but a runner thread
        // has already bound its active_vcpu marker — the prepare→run window.
        {
            let vcpu = space.vcpu_object_mut(vcpu_id).unwrap();
            vcpu.latch.lock().run_state = VcpuRunState::Parked;
        }
        set_thread_active_vcpu(0, vcpu_id);

        let result = space.destroy_cspace(root);
        assert_eq!(
            result,
            Err("Vm-family teardown refused: vCPU runner in flight (prepare window)"),
            "park_preflight must consult active_vcpu, not only run_state"
        );

        // The refused preflight must not leave the dying latch stuck.
        {
            let vcpu = space.vcpu_object_mut(vcpu_id).unwrap();
            assert!(!vcpu.latch.lock().dying);
        }
        clear_thread_active_vcpu(0);
    }

    #[test]
    fn destroy_cspace_retains_referenced_root_and_releases_latches() {
        // B-3 + LANE-11: a root CNode still referenced by a foreign cap
        // after the tree teardown is *retained* — not a post-commit
        // error — and the `park_preflight` latches are still released.
        // (The former Err was the last post-commit failure mode: phases
        // 1-2b already gutted the tree, so a supervised process whose
        // parent holds a cap to its root could never self-exit and
        // stranded as a zombie on an empty CSpace.) The retained root
        // converges through the orphan sweep once the reference drops.
        // To observe the latch release, the vCPU must not be freed
        // before the phase-4 retain: force a cross-CPU quarantine on it
        // (A4 path) so the object stays in the registry with
        // `dying = true` until the phase-4 path runs.
        let _g = TEST_LOCK.lock().unwrap();
        install_threads();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, vcpu_id, _vcpu_cptr) = model_vm_with_vcpu(&mut space, root, destination);

        // Quarantine the vCPU by pretending it last ran on CPU 1 while the
        // teardown runs on CPU 0.  Lane04: the cross-CPU detach issues a
        // `vm_doorbell` request — withholding CPU 1's acknowledgment
        // times the request out, which is the §9.6 quarantine input.
        // `park_preflight` will set `dying = true` and succeed.
        crate::mm::tlb::set_current_cpu_index(0);
        crate::vm_doorbell::test_seams::reset();
        crate::vm_doorbell::test_seams::withhold_cpu(1);
        {
            let vcpu = space.vcpu_object_mut(vcpu_id).unwrap();
            vcpu.latch.lock().run_state = VcpuRunState::Parked;
            vcpu.ever_entered = true;
            vcpu.last_cpu = Some(1);
        }

        // A foreign CNode outside the destroyed tree still holds a CNode cap
        // to the root — the supervisor-retained reference of an exec child.
        // The self-cap at slot 1 keeps `foreign` itself referenced: an
        // orphan CNode would be freed by destroy's tail sweep (taking the
        // cap with it) — the supervisor's root stays alive the same way.
        let foreign = space.test_create_cnode(5).expect("foreign CNode");
        space
            .test_insert_cap(
                foreign,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("foreign cap to root");
        space
            .test_insert_cap(
                foreign,
                1,
                Capability::new(CapType::CNode, CapRights::ALL, foreign),
            )
            .expect("foreign self cap");

        let report = space
            .destroy_cspace(root)
            .expect("referenced root is retained, not an error");
        assert!(
            report.retained >= 1,
            "the foreign-referenced root is counted retained"
        );

        // The vCPU is still in the registry (quarantined).  B-3: the dying
        // latch must not be left stuck by the phase-4 retain path.
        {
            let vcpu = space.vcpu_object_mut(vcpu_id).unwrap();
            assert!(!vcpu.latch.lock().dying);
        }

        // The retained root object survives in the registry, gutted.
        assert!(
            space.cnode(root).is_some(),
            "referenced root retained under the foreign cap"
        );

        // Convergence: once the supervisor's reference drops, the orphan
        // sweep frees the empty root object.
        space
            .test_remove_cap(foreign, 0)
            .expect("foreign cap present");
        let sweep = space.orphan_sweep(usize::MAX);
        assert!(sweep.freed >= 1, "unreferenced retained root is swept");
        assert!(space.cnode(root).is_none());
    }

    #[test]
    fn destroy_cspace_refuses_same_vspace_sibling_with_active_vcpu() {
        // Existing protection is preserved: a same-VSpace sibling that is
        // running a vCPU still refuses the exit.
        let _g = TEST_LOCK.lock().unwrap();
        install_threads();
        set_current_thread(0);
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, vcpu_id, _vcpu_cptr) = model_vm_with_vcpu(&mut space, root, destination);

        set_thread_vspace_cspace(0, 0x1000, root);
        set_thread_vspace_cspace(1, 0x1000, root);
        set_thread_active_vcpu(1, vcpu_id);

        let result = process_exit_shared_sibling_gate(0, root, PhysAddr::new(0x1000));
        assert_eq!(result, Err("sibling still running"));

        clear_thread_active_vcpu(1);
    }

    /// REV-05 / ruling 8-amended (19.11): destroying B's CSpace — which
    /// holds the only GuestMemory cap for A's LIVE Vm — must SUCCEED with
    /// the gmem object RETAINED. A foreign-ownership pin never refuses
    /// the destroy (B cannot repair a pin it does not own), and the
    /// object is never freed under a live Vm owner. Before the uniform
    /// pin check, the destroy path skipped `reclaim_pins` entirely and
    /// freed the gmem under its live Vm — the REV-05 hole.
    #[test]
    fn destroy_of_foreign_gmem_cap_retains_live_vm_gmem() {
        let _g = TEST_LOCK.lock().unwrap();
        install_threads();
        let (mut space, root_a, root_b) = fresh_space();

        // A owns the Vm; the only GuestMemory cap lands in B's space.
        let authority_ref = vm::register_vm_authority().expect("authority registration");
        space
            .bind_vm_authority_to_cnode_slot(root_a, 0, 4, authority_ref)
            .expect("authority mint into A");
        space
            .vm_create(
                root_a,
                4,
                0,
                5,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("vm create in A");
        let vm_id = space.test_slot_cap(root_a, 5).unwrap().object_ref;
        let gmem_id = space.vm_object(vm_id).unwrap().gmem_id;
        // root_a[2] names root_b: derive the gmem cap into B's space.
        space
            .vm_derive_gmem(root_a, 5, 2, 1)
            .expect("gmem cap into B");

        // Root B out of A's namespace so the destroy is not refused by the
        // post-commit "root still referenced" check.
        space.cnode_mut(root_a).unwrap().remove(2);

        // Destroy B: the gmem cap dies, the object is retained — the live
        // Vm pins it (GmemOwnedByLiveVm). The destroy SUCCEEDS; a
        // foreign-ownership pin is retain semantics, never a refusal.
        let report = space.destroy_cspace(root_b).expect("destroy B");
        assert!(space.vm_object(vm_id).is_some(), "A's Vm is untouched");
        assert!(
            space.gmem_object(gmem_id).is_some(),
            "REV-05: the gmem must be retained, not freed under a live Vm"
        );
        assert!(report.retained >= 1, "the pinned gmem is counted retained");

        // Sanity: when A's Vm is also destroyed, the pin drops and the
        // orphan sweep reclaims the gmem.
        let _ = space.destroy_cspace(root_a).expect("destroy A");
        let report = space.orphan_sweep(usize::MAX);
        assert!(report.freed >= 1);
        assert!(space.gmem_object(gmem_id).is_none());
    }

    #[test]
    fn process_exit_succeeds_when_sibling_can_be_stopped() {
        // A cross-VSpace sibling that shares the CSpace but is NOT running a
        // vCPU can be stopped by delete_thread; the exit proceeds.
        let _g = TEST_LOCK.lock().unwrap();
        install_threads();
        set_current_thread(0);
        let (mut space, root, _destination) = fresh_space();

        set_thread_vspace_cspace(0, 0x1000, root);
        set_thread_vspace_cspace(1, 0x2000, root);

        let result = process_exit_shared_sibling_gate(0, root, PhysAddr::new(0x1000));
        assert_eq!(result, Ok(()));

        // The host facade marks stopped siblings dying=false after the
        // refusal path; the important part is the gate returned Ok.
        let _ = space;
    }
}
