//! Phase 36.1 (p36/1-kick): A-36-1 `SYS_VCPU_KICK` (ABI row 76) and the
//! new exit class `VCPU_RUN_EXIT_KICK` (16) — host pins.
//!
//! Behavioral half exercises the production door chain on the ModelOnly
//! seams: `CapabilitySpace::vcpu_kick` latches `kick_pending`; the next
//! `VcpuObject::run` entry consumes it as `VmExit::Kick` — the same
//! consume-at-entry chain the TCG leg observes verbatim (the SVM
//! `nrips` refusal sits inside `svm_vcpu_run`, PAST the generic entry
//! consume). An entry-consumed kick writes NO §9.5 currency records
//! (nothing ran — the same rule a refused arm follows). The
//! resident-mirror leg pins the door's never-spins shape: a kick on a
//! latch-held `Entered` vcpu still lands the flag (the door
//! `try_lock`s only for the dying refusal); the IPI leg itself is
//! `hypervisor-svm`-gated and stays K-parked (`kernel/logs/r36-k/`).
//! Structural half pins the ABI rows (shared + kernel twin), the
//! `VmExit::Kick` encode arm, the fold-consume ordering (kick consume
//! BEFORE `svm_exitcode_to_vmexit`), IDT vector 254 wiring
//! (`VCPU_KICK_IPI_VECTOR`), the dispatch arm, the libveridian shim,
//! and the r36-1 runner chain.

#[cfg(test)]
mod tests {
    use core::sync::atomic::Ordering;

    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::sched::scheduler::{self, ThreadEntry, TestTcb};
    use crate::source_pins::read_anchor;
    use crate::vm::{
        self, GmemBackendState, VcpuRunState, VmBackendState, VmExit, VmmBackend, VmmError,
        VCPU_RESIDENT_NONE,
    };

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    use crate::platform::device_tree::AuthorityGrantClass;

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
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

    /// Vm + vCPU + derived GuestMemory through the production cap path
    /// (r30_6 slot layout: 4 = authority, 5 = vm cap, 7 = vcpu cap,
    /// 8 = gmem cap) plus the running runner thread 0 the run path
    /// requires. Returns `(vm_id, vcpu_id, gmem_id, vm_cptr, vcpu_cptr,
    /// gmem_cptr)`.
    fn model_vm_family(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
    ) -> (u64, u64, u64, u64, u64, u64) {
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        let _ = space
            .vm_create(
                crate::cnode_h(&*space, root),
                dest_cptr(4),
                2,
                5,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("model vm create");
        assert_eq!(
            space.vcpu_create(crate::cnode_h(&*space, root), dest_cptr(5), 2, 7),
            Ok(0)
        );
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");
        let vm_id = space.test_slot_cap(destination, 5).unwrap().object_ref;
        let vcpu_id = space.test_slot_cap(destination, 7).unwrap().object_ref;
        let gmem_id = space.test_slot_cap(destination, 8).unwrap().object_ref;

        *scheduler::CURRENT_THREAD_IDX.lock() = Some(0);
        *scheduler::THREADS[0].lock() = Some(ThreadEntry { tcb: TestTcb::new() });

        (vm_id, vcpu_id, gmem_id, dest_cptr(5), dest_cptr(7), dest_cptr(8))
    }

    fn run_vcpu(space: &mut CapabilitySpace, root: u64, vcpu_cptr: u64) -> Result<VmExit, VmmError> {
        let mut guard = scheduler::enter_vcpu_run(0).expect("runner TCB exists");
        let ctx = space
            .vcpu_run_prepare(crate::cnode_h(&*space, root), vcpu_cptr, &mut guard)
            .expect("prepare run");
        let exit = unsafe { vm::VcpuObject::run(ctx.vcpu, ctx.vm, ctx.gmem, 0, 0) };
        drop(guard);
        exit
    }

    /// A-36-1: kick a parked vCPU through the production door — the flag
    /// latches and the next `run` entry consumes it as `VmExit::Kick`,
    /// encoded as exit class 16 (`VCPU_RUN_EXIT_KICK`).
    #[test]
    fn kick_on_parked_vcpu_latches_flag_and_next_run_reports_kick() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, vcpu_id, _gmem_id, _vm_cptr, vcpu_cptr, _gmem_cptr) =
            model_vm_family(&mut space, root, destination);

        assert_eq!(
            space.vcpu_kick(crate::cnode_h(&*space, root), vcpu_cptr),
            Ok(())
        );
        let vcpu = space.vcpu_object(vcpu_id).unwrap();
        assert!(vcpu.kick_pending.load(Ordering::Acquire));
        assert_eq!(vcpu.resident_cpu.load(Ordering::Acquire), VCPU_RESIDENT_NONE);

        let exit = run_vcpu(&mut space, root, vcpu_cptr).expect("run returns an exit");
        assert_eq!(exit, VmExit::Kick);
        let (rdx, r8, r9) = exit.encode();
        assert_eq!(rdx, crate::syscall::VCPU_RUN_EXIT_KICK);
        assert_eq!((r8, r9), (0, 0), "kick carries no payload");

        let vcpu = space.vcpu_object(vcpu_id).unwrap();
        assert!(!vcpu.kick_pending.load(Ordering::Acquire));
        assert!(matches!(vcpu.latch.lock().run_state, VcpuRunState::Parked));
        assert_eq!(vcpu.resident_cpu.load(Ordering::Acquire), VCPU_RESIDENT_NONE);
    }

    /// A-36-1 / P29-R5 extension: an entry-consumed kick ran no guest —
    /// the run reports `Kick` but writes NO §9.5 currency records
    /// (`last_cpu`/`ever_entered`/`run_cpu_mask`/`flush_cpu_mask`), the
    /// same cleanliness rule a refused arm follows.
    #[test]
    fn entry_consumed_kick_writes_no_currency_records() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, vcpu_id, gmem_id, _vm_cptr, vcpu_cptr, _gmem_cptr) =
            model_vm_family(&mut space, root, destination);

        space
            .vcpu_kick(crate::cnode_h(&*space, root), vcpu_cptr)
            .expect("kick accepted");
        let exit = run_vcpu(&mut space, root, vcpu_cptr).expect("run returns an exit");
        assert_eq!(exit, VmExit::Kick);

        let vcpu = space.vcpu_object(vcpu_id).unwrap();
        assert_eq!(vcpu.last_cpu, None);
        assert!(!vcpu.ever_entered);
        assert_eq!(
            space
                .vm_object(vm_id)
                .unwrap()
                .run_cpu_mask
                .load(Ordering::Relaxed),
            0
        );
        assert_eq!(
            space
                .gmem_object(gmem_id)
                .unwrap()
                .flush_cpu_mask
                .load(Ordering::Relaxed),
            0
        );
    }

    /// P36-R2: a second kick on a latched flag coalesces to `Ok` — the
    /// single flag consumes once, so the run after that is a plain
    /// ModelOnly `Halt`.
    #[test]
    fn double_kick_coalesces_and_consumes_once() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, _vcpu_id, _gmem_id, _vm_cptr, vcpu_cptr, _gmem_cptr) =
            model_vm_family(&mut space, root, destination);

        assert_eq!(
            space.vcpu_kick(crate::cnode_h(&*space, root), vcpu_cptr),
            Ok(())
        );
        assert_eq!(
            space.vcpu_kick(crate::cnode_h(&*space, root), vcpu_cptr),
            Ok(())
        );

        assert_eq!(
            run_vcpu(&mut space, root, vcpu_cptr),
            Ok(VmExit::Kick),
            "the latched kick consumes once"
        );
        assert_eq!(
            run_vcpu(&mut space, root, vcpu_cptr),
            Ok(VmExit::Halt),
            "a second run is a plain ModelOnly halt — nothing double-fired"
        );
    }

    /// The door's owner gate is `SYS_VCPU_PAUSE`-shaped: a `Vm` cap, a
    /// read-only `Vcpu` cap, and an empty slot all refuse typed.
    #[test]
    fn vcpu_kick_gate_refuses_wrong_type_missing_write_and_dead_slot() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, _vcpu_id, _gmem_id, vm_cptr, _vcpu_cptr, _gmem_cptr) =
            model_vm_family(&mut space, root, destination);

        // Wrong cap type: the Vm cap is not a Vcpu cap.
        assert!(matches!(
            space.vcpu_kick(crate::cnode_h(&*space, root), vm_cptr),
            Err(VmmError::CapSpace(_))
        ));

        // Missing WRITE: mint a READ-only copy of the vCPU cap at slot 9.
        let mut read_only = space.test_slot_cap(destination, 7).unwrap();
        read_only.rights = CapRights::READ;
        space
            .test_insert_cap(destination, 9, read_only)
            .expect("insert read-only cap");
        assert_eq!(
            space.vcpu_kick(crate::cnode_h(&*space, root), dest_cptr(9)),
            Err(VmmError::CapSpace("vcpu cap missing WRITE"))
        );

        // Dead cap: slot 10 was never populated.
        assert_eq!(
            space.vcpu_kick(crate::cnode_h(&*space, root), dest_cptr(10)),
            Err(VmmError::VcpuNotFound)
        );
    }

    /// DQ-36-1(a): the door never spins on the vCPU latch — `run` holds
    /// it for the whole in-flight `vmrun`, so the door `try_lock`s only
    /// for the dying refusal. Holding the latch here models a resident
    /// run: the kick still lands the flag (the resident mirror names the
    /// IPI target; the IPI leg is `hypervisor-svm`-gated and K-parked).
    #[test]
    fn kick_on_latch_held_entered_vcpu_lands_flag_without_spinning() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, vcpu_id, _gmem_id, _vm_cptr, vcpu_cptr, _gmem_cptr) =
            model_vm_family(&mut space, root, destination);

        let vcpu_ptr: *mut vm::VcpuObject = space.vcpu_object_mut(vcpu_id).unwrap();
        {
            let mut latch = unsafe { (*vcpu_ptr).latch.lock() };
            latch.run_state = VcpuRunState::Entered { cpu: 2, runner: 0 };
            unsafe {
                (*vcpu_ptr)
                    .resident_cpu
                    .store(2, Ordering::Release)
            };
            // The kick door must not take this latch — call it while the
            // guard is held; a spinning door would deadlock this test.
            assert_eq!(
                space.vcpu_kick(crate::cnode_h(&*space, root), vcpu_cptr),
                Ok(())
            );
            assert!(
                unsafe { (*vcpu_ptr).kick_pending.load(Ordering::Acquire) },
                "the flag lands while the latch is held"
            );
            // The run exits: back to Parked, mirror cleared.
            latch.run_state = VcpuRunState::Parked;
        }
        unsafe {
            (*vcpu_ptr)
                .resident_cpu
                .store(VCPU_RESIDENT_NONE, Ordering::Release)
        };

        // The latched kick is consumed at the next entry.
        assert_eq!(
            run_vcpu(&mut space, root, vcpu_cptr),
            Ok(VmExit::Kick)
        );
    }

    /// The door's dying refusal: a teardown-latched vCPU refuses the
    /// kick with `VcpuDying` whenever the latch is observable.
    #[test]
    fn vcpu_kick_refuses_dying_vcpu() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, vcpu_id, _gmem_id, _vm_cptr, vcpu_cptr, _gmem_cptr) =
            model_vm_family(&mut space, root, destination);

        space.vcpu_object_mut(vcpu_id).unwrap().latch.lock().dying = true;
        assert_eq!(
            space.vcpu_kick(crate::cnode_h(&*space, root), vcpu_cptr),
            Err(VmmError::VcpuDying)
        );
    }

    // ── structural: ABI row 76 + exit class 16 allocated ────────────
    #[test]
    fn abi_row_76_and_exit_class_16_allocated() {
        let shared = read_anchor("shared/src/syscall_abi.rs");
        for needle in [
            "pub const SYS_VCPU_KICK: u64 = 76;",
            "pub const VCPU_RUN_EXIT_KICK: u64 = 16;",
            // the RESERVED names stay pinned (30.6 precedent)
            "pub const SYS_DEVICE_RESERVED_76: u64 = 76;",
            "| `SYS_VCPU_KICK` | vcpu_cptr | — | — | — | — | — | — | 0 / MAX |",
        ] {
            assert!(
                shared.contains(needle),
                "shared syscall_abi.rs missing `{needle}`"
            );
        }
        let kernel_abi = read_anchor("kernel/src/syscall/abi.rs");
        for needle in [
            "pub const SYS_VCPU_KICK: u64 = 76;",
            "pub const VCPU_RUN_EXIT_KICK: u64 = 16;",
            "pub const SYS_DEVICE_RESERVED_76: u64 = 76;",
        ] {
            assert!(
                kernel_abi.contains(needle),
                "kernel syscall/abi.rs missing `{needle}`"
            );
        }
    }

    // ── structural: the vm.rs kick path shape ────────────────────────
    #[test]
    fn vm_kick_path_ordering_pins() {
        let vm = read_anchor("kernel/src/vm.rs");
        for needle in [
            "pub kick_pending: AtomicBool,",
            "pub resident_cpu: AtomicU8,",
            "VmExit::Kick => (a::VCPU_RUN_EXIT_KICK, 0, 0)",
            "pub unsafe fn kick(vcpu: *mut VcpuObject)",
            "v.latch.try_lock()",
        ] {
            assert!(vm.contains(needle), "vm.rs missing `{needle}`");
        }
        // Entry consume precedes the backend dispatch, and the SVM fold
        // consumes BEFORE `svm_exitcode_to_vmexit` — a forced exit never
        // surfaces as a host-vector `ExternalInterrupt` (DQ-36-2(a)).
        let entry = vm.find("resident_cpu.store(cpu, Ordering::Release)").unwrap();
        let entry_consume = vm.find("kick_pending.swap(false, Ordering::AcqRel)").unwrap();
        let dispatch = vm.find("match unsafe { &mut (*vcpu).backend_state }").unwrap();
        assert!(
            entry < entry_consume && entry_consume < dispatch,
            "resident mirror + kick consume must precede backend dispatch"
        );
        let fold_consume = vm.rfind("kick_pending.swap(false, Ordering::AcqRel)").unwrap();
        let fold = vm.find("Ok(svm_exitcode_to_vmexit(&record))").unwrap();
        assert!(
            fold_consume < fold,
            "the fold consume must precede the exit-code translation"
        );
    }

    // ── structural: vector 254 wired end to end ──────────────────────
    #[test]
    fn kick_ipi_vector_254_wired() {
        let smp = read_anchor("kernel/src/arch/x86_64/smp.rs");
        for needle in [
            "pub const VCPU_KICK_IPI_VECTOR: u8 = 254;",
            "pub unsafe fn send_vcpu_kick_ipi",
            "send_ipi_to_logical(logical, VCPU_KICK_IPI_VECTOR)",
        ] {
            assert!(smp.contains(needle), "smp.rs missing `{needle}`");
        }
        let idt = read_anchor("kernel/src/arch/x86_64/idt.rs");
        for needle in [
            "isr_no_error!(isr_254, 254);",
            "set(254, isr_254, 0);",
            "254 => {",
        ] {
            assert!(idt.contains(needle), "idt.rs missing `{needle}`");
        }
    }

    // ── structural: door + dispatch + shim + runner + K record ──────
    #[test]
    fn kick_door_dispatch_shim_and_runner_landed() {
        let space = read_anchor("kernel/src/cap/space.rs");
        assert!(
            space.contains("pub(crate) fn vcpu_kick("),
            "space.rs missing the vcpu_kick door"
        );
        let dispatch = read_anchor("kernel/src/syscall/mod.rs");
        assert!(
            dispatch.contains("crate::syscall::abi::SYS_VCPU_KICK =>"),
            "syscall/mod.rs missing the SYS_VCPU_KICK arm"
        );
        let shim = read_anchor("libveridian/src/syscalls.rs");
        for needle in [
            "pub fn vcpu_kick(vcpu_cptr: u64) -> Result<(), u64>",
            "syscall(SYS_VCPU_KICK, vcpu_cptr, 0, 0, 0, 0)",
        ] {
            assert!(shim.contains(needle), "libveridian missing `{needle}`");
        }
        let runner = read_anchor("tools/run-r36-1-tcg.sh");
        for needle in [
            "vcpu_kick accepted",
            "kicked run reports KICK (class 16)",
            "double vcpu_kick coalesced",
            "vcpu_kick refused on non-vcpu",
            "vcpu_kick refused on dead cap",
        ] {
            assert!(runner.contains(needle), "run-r36-1-tcg.sh missing `{needle}`");
        }
        let notes = read_anchor("kernel/logs/r36-k/NOTES.md");
        for needle in ["K-pending", "SYS_VCPU_KICK", "VCPU_KICK_IPI_VECTOR"] {
            assert!(notes.contains(needle), "r36-k/NOTES.md missing `{needle}`");
        }
    }
}
