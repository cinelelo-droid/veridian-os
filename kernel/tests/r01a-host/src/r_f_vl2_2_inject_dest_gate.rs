//! r_f_vl2_2_inject_dest_gate — F-VL2-2 heal witnesses (fix lane
//! f-vl2-2-inject-dest-gate): `Vm::inject_interrupt` now consumes the
//! designate-kick hint ONLY on a deliverable-class commit
//! (`vector >= 32`). A <32 (exception-class) commit stages
//! `pending_dest = None` and leaves `inject_dest` latched, so the next
//! >=32 commit still stages on the designated slot instead of
//! broadcasting.
//!
//! Behavioral pins exercise the REAL `cap/space.rs` door bodies
//! (`vcpu_kick` designation + `vm_inject_interrupt` commit) through
//! `ModelOnly` fixtures — the `inject_dest`/`pending_dest`/
//! `pending_vector` cells are real kernel state, so the preservation
//! chain is host-exercisable end to end. The run-arm consume is
//! replayed on the same cells the ModelOnly arm clears
//! (`vm.rs` own-consume); runtime door/SMP/hardware delivery is NOT
//! claimed here.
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

    /// Model Vm + one vCPU + one derived GuestMemory + one Frame in the
    /// destination CNode. Slot layout: 4 = authority, 5 = vm cap,
    /// 7 = vcpu cap, 8 = gmem cap, 9 = frame cap.
    fn model_vm_with_gmem(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
    ) -> (u64, u64, u64, u64) {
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
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");
        let gmem_id = space.vm_object(vm_id).unwrap().gmem_id;
        space.test_create_frame(destination, 9).expect("frame");
        (vm_id, gmem_id, dest_cptr(8), dest_cptr(9))
    }

    /// Replay the run arm's consume on the same cells the ModelOnly
    /// arm clears: `staged.or(pending)` takes the delivering vCPU's
    /// staged channel, and the `pending_own` arm then clears
    /// `pending_vector` + `pending_dest` (vm.rs own-consume sites).
    /// NOT a runtime door/run execution -- the latch mutations are
    /// replayed verbatim so the next commit sees post-delivery state.
    fn consume_pending(space: &mut CapabilitySpace, vm_id: u64) {
        let vcpu_id = {
            let vm = space.vm_object(vm_id).expect("vm");
            vm.vcpu_table[0].expect("designated vcpu slot 0")
        };
        let vcpu = space.vcpu_object_mut(vcpu_id).expect("vcpu");
        vcpu.staged_inject = None;
        vcpu.staged_inject_tail.clear();
        let vm = space.vm_object_mut(vm_id).expect("vm");
        vm.irq_injection.pending_vector = None;
        vm.irq_injection.pending_dest = None;
    }

    // ── F-VL2-2: exception-class commit preserves the designation ───

    /// The defect chain end to end on real doors: designate-kick latches
    /// `inject_dest`, a legal <32 commit on an empty latch must NOT eat
    /// it, and the next >=32 commit consumes it for the designated slot.
    /// Pre-fix, the <32 commit's unconditional `take_inject_dest()`
    /// cleared the designation and the >=32 commit broadcast instead.
    #[test]
    fn f_vl2_2_exception_commit_preserves_designation_then_delivers() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, _gmem_id, _gmem_cptr, _frame_cptr) =
            model_vm_with_gmem(&mut space, root, destination);
        let vm_cptr = dest_cptr(5);
        let vcpu_cptr = dest_cptr(7);

        // Designate slot 0 via the real kick door.
        space
            .vcpu_kick(crate::cnode_h(&*space, root), vcpu_cptr)
            .expect("kick designates slot 0");
        assert_eq!(space.vm_object(vm_id).unwrap().inject_dest(), Some(0));

        // A legal <32 (exception-class, #GP) commit on an empty latch.
        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 13)
            .expect("exception commit");
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.irq_injection.pending_vector, Some(13));
        assert_eq!(
            vm.irq_injection.pending_dest, None,
            "<32 commit must stage no destination"
        );
        assert_eq!(
            vm.inject_dest(),
            Some(0),
            "designation must survive the <32 commit"
        );

        // Replay the run arm's own-consume of the <32 latch.
        consume_pending(&mut space, vm_id);
        assert_eq!(space.vm_object(vm_id).unwrap().inject_dest(), Some(0));

        // The next >=32 commit stages on the designated slot and
        // consumes the hint -- exactly the F-IRQ-7 contract.
        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 32)
            .expect("deliverable commit");
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.irq_injection.pending_dest, Some(0));
        assert_eq!(
            vm.inject_dest(),
            None,
            "deliverable commit consumed the designation"
        );
        let vcpu = space.vcpu_object(vm.vcpu_table[0].unwrap()).unwrap();
        assert_eq!(vcpu.staged_inject, Some(32));
    }

    // ── F-VL2-2: directed >=32 commit consumes the hint ─────────────

    #[test]
    fn f_vl2_2_directed_commit_consumes_designation() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, _gmem_id, _gmem_cptr, _frame_cptr) =
            model_vm_with_gmem(&mut space, root, destination);
        let vm_cptr = dest_cptr(5);
        let vcpu_cptr = dest_cptr(7);

        space
            .vcpu_kick(crate::cnode_h(&*space, root), vcpu_cptr)
            .expect("kick designates slot 0");
        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 32)
            .expect("directed commit");
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.irq_injection.pending_dest, Some(0));
        assert_eq!(vm.inject_dest(), None);
        let vcpu = space.vcpu_object(vm.vcpu_table[0].unwrap()).unwrap();
        assert_eq!(vcpu.staged_inject, Some(32));
    }

    // ── F-VL2-2: undesignated >=32 commit stays a broadcast ─────────

    #[test]
    fn f_vl2_2_undesignated_commit_stays_broadcast() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, _gmem_id, _gmem_cptr, _frame_cptr) =
            model_vm_with_gmem(&mut space, root, destination);
        let vm_cptr = dest_cptr(5);

        // No designation in flight.
        assert_eq!(space.vm_object(vm_id).unwrap().inject_dest(), None);
        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 32)
            .expect("undesignated commit");
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.irq_injection.pending_dest, None);
        // Broadcast still stages on every populated vCPU (one here).
        let vcpu = space.vcpu_object(vm.vcpu_table[0].unwrap()).unwrap();
        assert_eq!(vcpu.staged_inject, Some(32));
    }

    // ── F-VL2-2: occupied refusal leaves the surviving hint intact ──

    #[test]
    fn f_vl2_2_occupied_refusal_preserves_surviving_hint() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, _gmem_id, _gmem_cptr, _frame_cptr) =
            model_vm_with_gmem(&mut space, root, destination);
        let vm_cptr = dest_cptr(5);
        let vcpu_cptr = dest_cptr(7);

        space
            .vcpu_kick(crate::cnode_h(&*space, root), vcpu_cptr)
            .expect("kick designates slot 0");
        // First <32 commit occupies the latch and preserves the hint.
        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 13)
            .expect("first exception commit");
        assert_eq!(space.vm_object(vm_id).unwrap().inject_dest(), Some(0));
        // Second commit refuses on occupancy (pv=13 is not demotable
        // for a <32 commit -- the W17 demote arm needs pv>=32).
        assert_eq!(
            space.vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 31),
            Err(VmmError::InjectOccupied)
        );
        // The refusal touched nothing: hint and latch survive.
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.irq_injection.pending_vector, Some(13));
        assert_eq!(vm.inject_dest(), Some(0), "refusal must not eat the hint");
    }

    // ── F-VL2-2: threshold boundary 31 preserves, 32 consumes ───────

    #[test]
    fn f_vl2_2_threshold_31_preserves_32_consumes() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, _gmem_id, _gmem_cptr, _frame_cptr) =
            model_vm_with_gmem(&mut space, root, destination);
        let vm_cptr = dest_cptr(5);
        let vcpu_cptr = dest_cptr(7);

        // Vector 31 -- the highest exception-class commit -- preserves.
        space
            .vcpu_kick(crate::cnode_h(&*space, root), vcpu_cptr)
            .expect("kick designates");
        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 31)
            .expect("vector-31 commit");
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.irq_injection.pending_dest, None);
        assert_eq!(vm.inject_dest(), Some(0), "31 must preserve the hint");
        consume_pending(&mut space, vm_id);

        // Vector 32 -- the lowest deliverable class -- consumes.
        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 32)
            .expect("vector-32 commit");
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.irq_injection.pending_dest, Some(0));
        assert_eq!(vm.inject_dest(), None, "32 must consume the hint");
    }

    // ── F-VL2-2 + W17 neighbor: demoted exception keeps the latched
    //    ext-int designation ─────────────────────────────────────────

    /// W17 neighbor: a pending >=32 commit already consumed its hint
    /// into `pending_dest`; a demotable <32 commit (exception priority
    /// over a latched ext-int) is admitted on the vCPU path and must
    /// NOT clear the still-latched `pending_dest` -- the demoted
    /// ext-int keeps its designation through the consume.
    #[test]
    fn f_vl2_2_demotable_exception_keeps_latched_dest() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, _gmem_id, _gmem_cptr, _frame_cptr) =
            model_vm_with_gmem(&mut space, root, destination);
        let vm_cptr = dest_cptr(5);
        let vcpu_cptr = dest_cptr(7);

        space
            .vcpu_kick(crate::cnode_h(&*space, root), vcpu_cptr)
            .expect("kick designates slot 0");
        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 32)
            .expect("ext-int commit");
        {
            let vm = space.vm_object(vm_id).unwrap();
            assert_eq!(vm.irq_injection.pending_vector, Some(32));
            assert_eq!(vm.irq_injection.pending_dest, Some(0));
        }
        // Demotable <32 commit (exception over pending ext-int): the
        // door admits it on the vCPU path -- inject_interrupt's latch
        // path is skipped, so the latched pending_dest survives.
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
            Some(0),
            "designation survives the demotable exception commit"
        );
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
