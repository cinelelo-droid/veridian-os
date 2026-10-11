//! r_f_vl2_2_inject_dest_gate — F-VL2-2 heal witnesses (fix lane
//! f-vl2-2-inject-dest-gate): `Vm::inject_interrupt` now consumes the
//! designate-kick hint ONLY on a deliverable-class commit
//! (`vector >= 32`). A <32 commit stages `pending_dest = None` and
//! leaves `inject_dest` latched, so the next >=32 commit still stages
//! on the designated slot instead of broadcasting.
//!
//! Evidence class (honest): the fixtures execute the REAL
//! `cap/space.rs` door bodies `vcpu_kick` + `vm_inject_interrupt` and
//! the real `VmObject`/`VcpuObject` latch cells on ModelOnly host
//! fixtures. What is NOT executed: full syscall dispatch, the run
//! arm's consume, VMX/SVM/SMP/hardware delivery. Between commits the
//! run arm's consume is MODELED by `modeled_consume` (documented
//! preconditions asserted before it clears the same cells the
//! ModelOnly arm clears: `staged_inject`, `staged_inject_tail`,
//! `pending_vector`, `pending_dest`).
//!
//! The 31/32 boundary below is the gate's API classification
//! (`vector < 32` vs `vector >= 32` in `inject_interrupt`), not a
//! claim about architecturally reserved vectors.
//!
//! Pins assert CURRENT truth, never claimed-truth.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::source_pins::read_anchor;
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    use crate::platform::device_tree::AuthorityGrantClass;

    const VM_RS: &str = "kernel/src/vm.rs";

    fn flat(src: &str) -> String {
        src.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
    }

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

    fn install_authority(space: &mut CapabilitySpace, root: u64, auth_slot: usize) {
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                auth_slot,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
    }

    /// Model Vm + TWO vCPUs + one derived GuestMemory + one Frame in the
    /// destination CNode. Slot layout: 4 = authority, 5 = vm cap,
    /// 7 = vcpu-0 cap, 10 = vcpu-1 cap, 8 = gmem cap, 9 = frame cap.
    /// Returns (vm_id, vcpu0_cptr, vcpu1_cptr).
    fn model_vm_2vcpu(space: &mut CapabilitySpace, root: u64, destination: u64) -> (u64, u64, u64) {
        install_authority(space, root, 4);
        space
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
        let vm_id = space.test_slot_cap(destination, 5).unwrap().object_ref;
        assert_eq!(
            space.vcpu_create(crate::cnode_h(&*space, root), dest_cptr(5), 2, 7),
            Ok(0)
        );
        assert_eq!(
            space.vcpu_create(crate::cnode_h(&*space, root), dest_cptr(5), 2, 10),
            Ok(1)
        );
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");
        space.test_create_frame(destination, 9).expect("frame");
        (vm_id, dest_cptr(7), dest_cptr(10))
    }

    fn vcpu_staged(space: &mut CapabilitySpace, vm_id: u64, slot: usize) -> (Option<u8>, usize) {
        let vm = space.vm_object(vm_id).expect("vm");
        let vcpu_id = vm.vcpu_table[slot].expect("populated vcpu");
        let vcpu = space.vcpu_object(vcpu_id).expect("vcpu");
        (vcpu.staged_inject, vcpu.staged_inject_tail.len())
    }

    /// MODELED between-commit seam: the run arm's consume is replayed
    /// on the same cells the ModelOnly arm clears -- every populated
    /// vCPU's `staged_inject`/`staged_inject_tail` and the Vm latch's
    /// `pending_vector`/`pending_dest`. This is NOT a run execution;
    /// it models one completed delivery epoch so the next commit sees
    /// post-delivery latch state. Every precondition is asserted before
    /// any mutation -- literally: Vm latch cells first (same vector
    /// pending, NO latched destination, `hint` naming the surviving
    /// `inject_dest` the caller expects -- the preserve/threshold
    /// callers pass the kicked slot the <32 commit must not have
    /// eaten), then a FIRST pass asserting every populated slot's
    /// staged head carries the delivered vector with an empty tail
    /// (single known vector, no extra FIFO), and only then a SECOND
    /// pass clearing them all. Nothing is cleared until every
    /// precondition on every cell has been checked.
    fn modeled_consume(space: &mut CapabilitySpace, vm_id: u64, expected: u8, hint: Option<usize>) {
        let vcpu_ids: Vec<u64> = {
            let vm = space.vm_object(vm_id).expect("vm");
            assert_eq!(
                vm.irq_injection.pending_vector,
                Some(expected),
                "modeled consume precondition: pending_vector must be the delivered vector"
            );
            assert_eq!(
                vm.irq_injection.pending_dest, None,
                "modeled consume precondition: <32 commit latches no destination"
            );
            assert_eq!(
                vm.inject_dest(),
                hint,
                "modeled consume precondition: surviving designation"
            );
            vm.vcpu_table.iter().flatten().copied().collect()
        };
        assert!(
            !vcpu_ids.is_empty(),
            "modeled consume needs populated vcpus"
        );
        // Assert pass: every populated slot's staged head must carry
        // the delivered vector and its tail must be empty BEFORE any
        // cell is cleared.
        for vcpu_id in &vcpu_ids {
            let vcpu = space.vcpu_object(*vcpu_id).expect("vcpu");
            assert_eq!(
                vcpu.staged_inject,
                Some(expected),
                "modeled consume precondition: staged head must be the delivered vector"
            );
            assert!(
                vcpu.staged_inject_tail.is_empty(),
                "modeled consume precondition: no tail elements (single known vector)"
            );
        }
        // Mutation pass: clear the cells the ModelOnly run arm clears
        // (staged head + tail on the delivering vcpu -- here every
        // slot delivered -- plus the Vm pending cells).
        for vcpu_id in &vcpu_ids {
            let vcpu = space.vcpu_object_mut(*vcpu_id).expect("vcpu");
            vcpu.staged_inject = None;
            vcpu.staged_inject_tail.clear();
        }
        let vm = space.vm_object_mut(vm_id).expect("vm");
        vm.irq_injection.pending_vector = None;
        vm.irq_injection.pending_dest = None;
    }

    // ── F-VL2-2: exception-class commit preserves the designation ───

    /// The defect chain on real door bodies: designate-kick slot 1,
    /// a legal exception-class commit (6) on an empty latch must NOT
    /// eat it, and the next >=32 commit stages ONLY slot 1.
    /// Pre-fix, the <32 commit's unconditional `take_inject_dest()`
    /// cleared the designation and the >=32 commit broadcast instead.
    #[test]
    fn f_vl2_2_exception_commit_preserves_designation_then_delivers() {
        let _g = TEST_LOCK.lock().expect("HARNESS_TEST_LOCK poisoned");
        let (mut space, root, destination) = fresh_space();
        let (vm_id, vcpu0_cptr, vcpu1_cptr) = model_vm_2vcpu(&mut space, root, destination);
        let vm_cptr = dest_cptr(5);
        let _ = vcpu0_cptr;

        // Designate slot 1 (nonzero) via the real kick door.
        space
            .vcpu_kick(crate::cnode_h(&*space, root), vcpu1_cptr)
            .expect("kick designates slot 1");
        assert_eq!(space.vm_object(vm_id).unwrap().inject_dest(), Some(1));

        // A legal exception-class commit (vector 6, #UD) on an empty
        // latch: stages on BOTH vcpus (no reporter), must not consume
        // the designation.
        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 6)
            .expect("exception commit");
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.irq_injection.pending_vector, Some(6));
        assert_eq!(
            vm.irq_injection.pending_dest, None,
            "<32 commit must stage no destination"
        );
        assert_eq!(
            vm.inject_dest(),
            Some(1),
            "designation must survive the <32 commit"
        );
        assert_eq!(vcpu_staged(&mut space, vm_id, 0).0, Some(6));
        assert_eq!(vcpu_staged(&mut space, vm_id, 1).0, Some(6));

        // Modeled consume of the delivered exception epoch: asserts the
        // latch carries 6 with no destination and the designation still
        // lives, then clears the same cells the run arm clears.
        modeled_consume(&mut space, vm_id, 6, Some(1));
        assert_eq!(space.vm_object(vm_id).unwrap().inject_dest(), Some(1));

        // The next >=32 commit stages ONLY the designated slot and
        // consumes the hint -- the F-IRQ-7 contract.
        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 32)
            .expect("deliverable commit");
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.irq_injection.pending_dest, Some(1));
        assert_eq!(
            vm.inject_dest(),
            None,
            "deliverable commit consumed the designation"
        );
        assert_eq!(
            vcpu_staged(&mut space, vm_id, 1).0,
            Some(32),
            "designated slot staged"
        );
        assert_eq!(
            vcpu_staged(&mut space, vm_id, 0).0,
            None,
            "undesignated sibling must not stage"
        );
    }

    // ── F-VL2-2: directed >=32 commit consumes the hint ─────────────

    #[test]
    fn f_vl2_2_directed_commit_consumes_designation() {
        let _g = TEST_LOCK.lock().expect("HARNESS_TEST_LOCK poisoned");
        let (mut space, root, destination) = fresh_space();
        let (vm_id, _vcpu0_cptr, vcpu1_cptr) = model_vm_2vcpu(&mut space, root, destination);
        let vm_cptr = dest_cptr(5);

        space
            .vcpu_kick(crate::cnode_h(&*space, root), vcpu1_cptr)
            .expect("kick designates slot 1");
        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 32)
            .expect("directed commit");
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.irq_injection.pending_dest, Some(1));
        assert_eq!(vm.inject_dest(), None);
        assert_eq!(vcpu_staged(&mut space, vm_id, 1).0, Some(32));
        assert_eq!(
            vcpu_staged(&mut space, vm_id, 0).0,
            None,
            "sibling must not stage"
        );
    }

    // ── F-VL2-2: undesignated >=32 commit stays a broadcast ─────────

    #[test]
    fn f_vl2_2_undesignated_commit_stays_broadcast() {
        let _g = TEST_LOCK.lock().expect("HARNESS_TEST_LOCK poisoned");
        let (mut space, root, destination) = fresh_space();
        let (vm_id, _vcpu0_cptr, _vcpu1_cptr) = model_vm_2vcpu(&mut space, root, destination);
        let vm_cptr = dest_cptr(5);

        assert_eq!(space.vm_object(vm_id).unwrap().inject_dest(), None);
        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 32)
            .expect("undesignated commit");
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.irq_injection.pending_dest, None);
        // Broadcast stages on EVERY populated vCPU.
        assert_eq!(vcpu_staged(&mut space, vm_id, 0).0, Some(32));
        assert_eq!(vcpu_staged(&mut space, vm_id, 1).0, Some(32));
    }

    // ── F-VL2-2: occupied refusal leaves the surviving hint intact ──

    #[test]
    fn f_vl2_2_occupied_refusal_preserves_surviving_hint() {
        let _g = TEST_LOCK.lock().expect("HARNESS_TEST_LOCK poisoned");
        let (mut space, root, destination) = fresh_space();
        let (vm_id, _vcpu0_cptr, vcpu1_cptr) = model_vm_2vcpu(&mut space, root, destination);
        let vm_cptr = dest_cptr(5);

        space
            .vcpu_kick(crate::cnode_h(&*space, root), vcpu1_cptr)
            .expect("kick designates slot 1");
        // First <32 commit occupies the latch and preserves the hint.
        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 6)
            .expect("first exception commit");
        assert_eq!(space.vm_object(vm_id).unwrap().inject_dest(), Some(1));
        // Second commit refuses on occupancy (pv=6 is not demotable
        // for a <32 commit -- the W17 demote arm needs pv>=32).
        assert_eq!(
            space.vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 31),
            Err(VmmError::InjectOccupied)
        );
        // The refusal touched nothing: hint and latch survive.
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.irq_injection.pending_vector, Some(6));
        assert_eq!(vm.inject_dest(), Some(1), "refusal must not eat the hint");
    }

    // ── F-VL2-2: threshold boundary per the gate's API classification
    //    (vector < 32 vs vector >= 32 in inject_interrupt) ───────────

    #[test]
    fn f_vl2_2_threshold_31_preserves_32_consumes() {
        let _g = TEST_LOCK.lock().expect("HARNESS_TEST_LOCK poisoned");
        let (mut space, root, destination) = fresh_space();
        let (vm_id, _vcpu0_cptr, vcpu1_cptr) = model_vm_2vcpu(&mut space, root, destination);
        let vm_cptr = dest_cptr(5);

        // Vector 31 -- the largest <32 class value per the gate
        // predicate -- preserves the designation.
        space
            .vcpu_kick(crate::cnode_h(&*space, root), vcpu1_cptr)
            .expect("kick designates");
        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 31)
            .expect("vector-31 commit");
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.irq_injection.pending_dest, None);
        assert_eq!(vm.inject_dest(), Some(1), "31 must preserve the hint");
        modeled_consume(&mut space, vm_id, 31, Some(1));

        // Vector 32 -- the smallest >=32 class value -- consumes it
        // and stages only the designated slot.
        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 32)
            .expect("vector-32 commit");
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.irq_injection.pending_dest, Some(1));
        assert_eq!(vm.inject_dest(), None, "32 must consume the hint");
        assert_eq!(vcpu_staged(&mut space, vm_id, 1).0, Some(32));
        assert_eq!(vcpu_staged(&mut space, vm_id, 0).0, None);
    }

    // ── F-VL2-2 + W17 neighbor: demoted exception keeps the latched
    //    ext-int designation (actual vCPU staging + tail checks) ────

    /// W17 neighbor: a pending >=32 commit already consumed its hint
    /// into `pending_dest`; a demotable <32 commit (exception priority
    /// over a latched ext-int) is admitted on the vCPU path and must
    /// NOT clear the still-latched `pending_dest`. Verified on the
    /// real staging surface: the ext-int head demotes to the tail on
    /// the designated slot, the sibling stages the exception head.
    #[test]
    fn f_vl2_2_demotable_exception_keeps_latched_dest() {
        let _g = TEST_LOCK.lock().expect("HARNESS_TEST_LOCK poisoned");
        let (mut space, root, destination) = fresh_space();
        let (vm_id, _vcpu0_cptr, vcpu1_cptr) = model_vm_2vcpu(&mut space, root, destination);
        let vm_cptr = dest_cptr(5);

        space
            .vcpu_kick(crate::cnode_h(&*space, root), vcpu1_cptr)
            .expect("kick designates slot 1");
        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 32)
            .expect("ext-int commit");
        {
            let vm = space.vm_object(vm_id).unwrap();
            assert_eq!(vm.irq_injection.pending_vector, Some(32));
            assert_eq!(vm.irq_injection.pending_dest, Some(1));
            assert_eq!(vcpu_staged(&mut space, vm_id, 1).0, Some(32));
            assert_eq!(vcpu_staged(&mut space, vm_id, 0).0, None);
        }
        // Demotable <32 commit (exception over pending ext-int): the
        // door admits it on the vCPU path -- the latch write is
        // skipped, so the latched pending_dest survives untouched.
        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 6)
            .expect("demotable exception commit");
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(
            vm.irq_injection.pending_vector,
            Some(32),
            "ext-int keeps its latch"
        );
        assert_eq!(
            vm.irq_injection.pending_dest,
            Some(1),
            "designation survives the demotable exception commit"
        );
        // Real staging surface: the designated slot's ext-int head
        // demoted to the tail behind the exception; the sibling
        // staged the exception head.
        let (head1, tail1) = vcpu_staged(&mut space, vm_id, 1);
        assert_eq!(head1, Some(6), "exception takes the head");
        assert_eq!(tail1, 1, "demoted ext-int queued in the tail");
        assert_eq!(vcpu_staged(&mut space, vm_id, 0).0, Some(6));
    }

    // ── Source site pin: the consume is gated on the deliverable
    //    class (records the healed shape; behavioral pins above carry
    //    the real evidence). ─────────────────────────────────────────

    #[test]
    fn f_vl2_2_consume_gated_on_deliverable_class() {
        let flat_vm = flat(&read_anchor(VM_RS));
        assert!(
            flat_vm.contains(
                "self.irq_injection.pending_dest=ifvector>=32{self.take_inject_dest()}else{None};"
            ),
            "inject_interrupt no longer gates the take on vector >= 32"
        );
    }
}
