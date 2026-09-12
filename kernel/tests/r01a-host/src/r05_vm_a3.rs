//! R0.5 Phase 14 / A3 — host tests for vCPU `run`/`pause`, runner
//! tracking (`active_vcpu`), the §9.4 entry sequence, and the ModelOnly
//! `VmExit` decode path.
//!
//! These tests exercise the PRODUCTION `vm.rs` and `cap/space.rs` A3 code
//! through the `*BackendState::ModelOnly` seam.  Real VMX/SVM `vmlaunch` /
//! `vmrun` is feature-gated and reported as host-gated in A3; the host
//! suite proves the capability/CDT/run-latch state machine.

#[cfg(test)]
mod tests {
    use core::sync::atomic::Ordering;

    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::sched::scheduler::{self, ThreadEntry, TestTcb};
    use crate::vm::{
        self, GmemBackendState, VcpuRunState, VmBackendState, VmExit, VmmBackend, VmmError,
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

    /// Helper: set up a running thread 0, a Vm, and a vCPU.  Returns
    /// `(vm_id, vcpu_id, vcpu_cptr)`.
    fn model_vm_with_vcpu(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
    ) -> (u64, u64, u64) {
        // slot layout in destination cnode:
        // 4 = authority, 5 = vm cap, 7 = vcpu cap.
        install_authority(space, root, 4);
        let _ = model_vm_create(space, root, dest_cptr(4), 5).expect("model vm create");

        let vm_cap = space.test_slot_cap(destination, 5).unwrap();
        let vm_id = vm_cap.object_ref;

        assert_eq!(space.vcpu_create(crate::cnode_h(&*space, root), dest_cptr(5), 2, 7), Ok(0));
        let vcpu_cap = space.test_slot_cap(destination, 7).unwrap();
        let vcpu_id = vcpu_cap.object_ref;

        // Install a "running" runner thread 0.
        *scheduler::CURRENT_THREAD_IDX.lock() = Some(0);
        *scheduler::THREADS[0].lock() = Some(ThreadEntry { tcb: TestTcb::new() });

        (vm_id, vcpu_id, dest_cptr(7))
    }

    fn prepare_runner_guard(runner: usize) -> vm::ActiveVcpuGuard {
        scheduler::enter_vcpu_run(runner).expect("runner TCB exists")
    }

    #[test]
    fn vcpu_run_sets_active_vcpu_then_clears_it() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, vcpu_id, vcpu_cptr) = model_vm_with_vcpu(&mut space, root, destination);

        let mut guard = prepare_runner_guard(0);
        let ctx = space
            .vcpu_run_prepare(crate::cnode_h(&*space, root), vcpu_cptr, &mut guard)
            .expect("prepare run");

        // The runner marker is now set to the vCPU id (the sentinel was
        // upgraded by `prepare`).
        assert_eq!(guard.get(), vcpu_id);

        let cpu = 0u8;
        let runner = 0usize;
        let exit = unsafe { vm::VcpuObject::run(ctx.vcpu, ctx.vm, ctx.gmem, cpu, runner) };
        assert!(exit.is_ok());

        // Dropping the guard clears `active_vcpu` on every return path.
        drop(guard);

        let active = scheduler::THREADS[0]
            .lock()
            .as_ref()
            .unwrap()
            .tcb
            .active_vcpu
            .load(Ordering::Acquire);
        assert_eq!(active, 0);

        // The vCPU is back to Parked.
        let vcpu = space.vcpu_object(vcpu_id).unwrap();
        assert!(matches!(vcpu.latch.lock().run_state, VcpuRunState::Parked));

        // CPU history and `last_cpu` were recorded on the VM/vCPU.
        assert_eq!(
            space
                .vm_object(vm_id)
                .unwrap()
                .run_cpu_mask
                .load(Ordering::Relaxed),
            1 << cpu
        );
        assert_eq!(vcpu.last_cpu, Some(cpu));
    }

    #[test]
    fn vcpu_run_active_vcpu_covers_refused_entry() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, vcpu_id, vcpu_cptr) = model_vm_with_vcpu(&mut space, root, destination);

        // Make the vCPU non-Parked by manually latching it.
        {
            let vcpu = space.vcpu_object_mut(vcpu_id).unwrap();
            vcpu.latch.lock().run_state = VcpuRunState::Entered { cpu: 0, runner: 0 };
        }

        let mut guard = prepare_runner_guard(0);
        let ctx = space
            .vcpu_run_prepare(crate::cnode_h(&*space, root), vcpu_cptr, &mut guard)
            .expect("prepare run");

        // The runner marker is still set for the refused entry span.
        assert_eq!(guard.get(), vcpu_id);

        let result = unsafe { vm::VcpuObject::run(ctx.vcpu, ctx.vm, ctx.gmem, 0, 0) };
        assert_eq!(result, Err(VmmError::VcpuNotParked));

        // Dropping the guard clears `active_vcpu` on every return path.
        drop(guard);

        let active = scheduler::THREADS[0]
            .lock()
            .as_ref()
            .unwrap()
            .tcb
            .active_vcpu
            .load(Ordering::Acquire);
        assert_eq!(active, 0);

        // The vCPU latch is restored to Parked.
        let vcpu = space.vcpu_object(vcpu_id).unwrap();
        assert!(matches!(vcpu.latch.lock().run_state, VcpuRunState::Parked));
    }

    #[test]
    fn vcpu_run_refuses_dying_vcpu_and_clears_active() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, vcpu_id, vcpu_cptr) = model_vm_with_vcpu(&mut space, root, destination);

        {
            let vcpu = space.vcpu_object_mut(vcpu_id).unwrap();
            vcpu.latch.lock().dying = true;
        }

        let mut guard = prepare_runner_guard(0);
        let ctx = space
            .vcpu_run_prepare(crate::cnode_h(&*space, root), vcpu_cptr, &mut guard)
            .expect("prepare run");

        let result = unsafe { vm::VcpuObject::run(ctx.vcpu, ctx.vm, ctx.gmem, 0, 0) };
        assert_eq!(result, Err(VmmError::VcpuDying));

        // Dropping the guard clears `active_vcpu` on every return path.
        drop(guard);

        let active = scheduler::THREADS[0]
            .lock()
            .as_ref()
            .unwrap()
            .tcb
            .active_vcpu
            .load(Ordering::Acquire);
        assert_eq!(active, 0);

        let vcpu = space.vcpu_object(vcpu_id).unwrap();
        assert!(matches!(vcpu.latch.lock().run_state, VcpuRunState::Parked));
    }

    #[test]
    fn vcpu_run_records_cpu_history_and_last_cpu() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, vcpu_id, vcpu_cptr) = model_vm_with_vcpu(&mut space, root, destination);

        let mut guard = prepare_runner_guard(0);
        let ctx = space
            .vcpu_run_prepare(crate::cnode_h(&*space, root), vcpu_cptr, &mut guard)
            .expect("prepare run");

        let _ = unsafe { vm::VcpuObject::run(ctx.vcpu, ctx.vm, ctx.gmem, 3, 0) };

        // Dropping the guard clears `active_vcpu` on every return path.
        drop(guard);

        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(
            vm.run_cpu_mask.load(Ordering::Relaxed),
            1 << 3
        );

        let vcpu = space.vcpu_object(vcpu_id).unwrap();
        assert_eq!(vcpu.last_cpu, Some(3));
        assert!(vcpu.ever_entered);
    }

    #[test]
    fn vcpu_run_model_only_exit_encodes_as_halt() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, _vcpu_id, vcpu_cptr) = model_vm_with_vcpu(&mut space, root, destination);

        let mut guard = prepare_runner_guard(0);
        let ctx = space
            .vcpu_run_prepare(crate::cnode_h(&*space, root), vcpu_cptr, &mut guard)
            .expect("prepare run");

        let exit = unsafe { vm::VcpuObject::run(ctx.vcpu, ctx.vm, ctx.gmem, 0, 0) }.unwrap();

        // Dropping the guard clears `active_vcpu` on every return path.
        drop(guard);

        assert_eq!(exit, VmExit::Halt);
        let (rdx, _r8, _r9) = exit.encode();
        assert_eq!(rdx, crate::syscall::VCPU_RUN_EXIT_HALT);
    }

    #[test]
    fn vcpu_pause_sets_pending_and_next_run_returns_pause() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, vcpu_id, vcpu_cptr) = model_vm_with_vcpu(&mut space, root, destination);

        assert_eq!(space.vcpu_pause(crate::cnode_h(&*space, root), vcpu_cptr), Ok(()));

        let vcpu = space.vcpu_object(vcpu_id).unwrap();
        assert!(vcpu.pause_pending);

        let mut guard = prepare_runner_guard(0);
        let ctx = space
            .vcpu_run_prepare(crate::cnode_h(&*space, root), vcpu_cptr, &mut guard)
            .expect("prepare run");

        let exit = unsafe { vm::VcpuObject::run(ctx.vcpu, ctx.vm, ctx.gmem, 0, 0) }.unwrap();

        // Dropping the guard clears `active_vcpu` on every return path.
        drop(guard);

        assert_eq!(exit, VmExit::Pause);
        assert!(!space.vcpu_object(vcpu_id).unwrap().pause_pending);
    }

    #[test]
    fn vcpu_pause_requires_write_right() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, _vcpu_id, vcpu_cptr) = model_vm_with_vcpu(&mut space, root, destination);

        // Mint a READ-only copy of the vCPU cap at slot 9.
        let mut read_only = space.test_slot_cap(destination, 7).unwrap();
        read_only.rights = CapRights::READ;
        space
            .test_insert_cap(destination, 9, read_only)
            .expect("insert read-only cap");

        assert_eq!(
            space.vcpu_pause(crate::cnode_h(&*space, root), dest_cptr(9)),
            Err(VmmError::CapSpace("vcpu cap missing WRITE"))
        );
    }

    #[test]
    fn delete_thread_refuses_active_vcpu_and_leaves_dying_false() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, _vcpu_id, vcpu_cptr) = model_vm_with_vcpu(&mut space, root, destination);

        let mut guard = prepare_runner_guard(0);
        let _ctx = space
            .vcpu_run_prepare(crate::cnode_h(&*space, root), vcpu_cptr, &mut guard)
            .expect("prepare run");

        // While `active_vcpu` is still set, deletion must fail closed.
        assert_eq!(scheduler::delete_thread(0), Err("thread is running a vCPU"));

        // The TCB is still alive and `dying` is not left transiently true.
        {
            let threads_guard = scheduler::THREADS[0].lock();
            let tcb = &threads_guard.as_ref().unwrap().tcb;
            assert!(!tcb.dying);
            assert_ne!(tcb.active_vcpu.load(Ordering::Acquire), 0);
        }

        // Drop the guard and confirm the marker clears.
        drop(guard);
        {
            let threads_guard = scheduler::THREADS[0].lock();
            let tcb = &threads_guard.as_ref().unwrap().tcb;
            assert_eq!(tcb.active_vcpu.load(Ordering::Acquire), 0);
        }

        // Now deletion is allowed (the simple host harness clears dying
        // immediately; the kernel equivalent has further teardown).
        assert!(scheduler::delete_thread(0).is_ok());
    }
}
