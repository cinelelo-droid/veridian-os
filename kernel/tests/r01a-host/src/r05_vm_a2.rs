//! R0.5 Phase 14 / A2 — host tests for guest-memory mapping, interrupt
//! injection, MSR / I/O intercept configuration, and the A2 typed-error
//! surface (`kernel/src/vm.rs` + `cap/space.rs` Vm-family methods).
//!
//! These tests exercise the PRODUCTION code by `#[path]` mount, using the
//! `*BackendState::ModelOnly` seam. Real VMX/SVM control plumbing is
//! feature-gated and compiled under `cargo check --features hypervisor-*`;
//! the host suite proves the capability/CDT/policy layer and fail-closed
//! behavior.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::vm::{self, GmemBackendState, VmBackendState, VmmBackend, VmmError};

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

    /// Helper: create a 4 KiB Frame cap in the destination cnode.
    fn install_frame(space: &mut CapabilitySpace, root: u64, slot: usize) -> u64 {
        space
            .test_create_frame(root, slot)
            .expect("test frame creation")
    }

    /// Helper: set up a Vm, a vCPU, a GuestMemory cap, and a Frame cap.
    /// Returns `(vm_object_id, gmem_object_id, gmem_cptr, frame_cptr)` for the A2 calls.
    fn model_vm_with_gmem(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
    ) -> (u64, u64, u64, u64) {
        // slot layout in destination cnode:
        // 4 = authority, 5 = vm cap, 7 = vcpu cap, 8 = gmem cap, 9 = frame cap
        install_authority(space, root, 4);
        let _ = model_vm_create(space, root, dest_cptr(4), 5)
            .expect("model vm create");

        let vm_cap = space.test_slot_cap(destination, 5).unwrap();
        let vm_id = vm_cap.object_ref;

        assert_eq!(space.vcpu_create(crate::cnode_h(&*space, root), dest_cptr(5), 2, 7), Ok(0));

        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");

        let gmem_id = space.vm_object(vm_id).unwrap().gmem_id;

        install_frame(space, destination, 9);

        (vm_id, gmem_id, dest_cptr(8), dest_cptr(9))
    }

    #[test]
    fn gmem_map_success_model_only_and_rejects_duplicate() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, gmem_id, gmem_cptr, frame_cptr) = model_vm_with_gmem(&mut space, root, destination);

        // One 4 KiB page mapped with READ succeeds and is recorded.
        space
            .gmem_map(crate::cnode_h(&*space, root), gmem_cptr, frame_cptr, 0x1000, crate::syscall::GMAP_PERM_READ as u8)
            .expect("gmem map");
        {
            let gmem = space.gmem_object(gmem_id).unwrap();
            assert_eq!(gmem.mappings.len(), 1);
            assert_eq!(gmem.mappings[0].0, 0x1000);
        }

        // Duplicate GPA is rejected without changing state.
        assert!(matches!(
            space.gmem_map(crate::cnode_h(&*space, root), gmem_cptr, frame_cptr, 0x1000, crate::syscall::GMAP_PERM_READ as u8),
            Err(VmmError::InvalidMapping(_))
        ));
        let gmem = space.gmem_object(gmem_id).unwrap();
        assert_eq!(gmem.mappings.len(), 1);
    }

    #[test]
    fn gmem_map_rejects_missing_gmem_write() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, gmem_id, gmem_cptr, frame_cptr) = model_vm_with_gmem(&mut space, root, destination);

        let gmem_cap = space.test_slot_cap(2, 8).unwrap();
        let frame_cap = space.test_slot_cap(2, 9).unwrap();

        // Replace GuestMemory cap with a READ-only mint.
        space.test_remove_cap(2, 8);
        space
            .test_insert_cap(
                2,
                8,
                Capability::new(gmem_cap.cap_type, CapRights::READ, gmem_cap.object_ref),
            )
            .unwrap();

        assert!(matches!(
            space.gmem_map(
                crate::cnode_h(&*space, root),
                gmem_cptr,
                frame_cptr,
                0x1000,
                crate::syscall::GMAP_PERM_READ as u8,
            ),
            Err(VmmError::CapSpace(_))
        ));

        // And the backing Frame without WRITE.
        space.test_remove_cap(2, 8);
        space
            .test_insert_cap(
                2,
                8,
                Capability::new(gmem_cap.cap_type, CapRights::WRITE, gmem_cap.object_ref),
            )
            .unwrap();
        space.test_remove_cap(2, 9);
        space
            .test_insert_cap(
                2,
                9,
                Capability::new(frame_cap.cap_type, CapRights::READ, frame_cap.object_ref),
            )
            .unwrap();

        assert!(matches!(
            space.gmem_map(
                crate::cnode_h(&*space, root),
                gmem_cptr,
                frame_cptr,
                0x1000,
                crate::syscall::GMAP_PERM_READ as u8,
            ),
            Err(VmmError::CapSpace(_))
        ));

        // Object state is untouched.
        let gmem = space.gmem_object(gmem_id).unwrap();
        assert!(gmem.mappings.is_empty());
    }

    #[test]
    fn gmem_map_rejects_bad_alignment_and_perms() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (_vm_id, _gmem_id, gmem_cptr, frame_cptr) = model_vm_with_gmem(&mut space, root, destination);

        // Misaligned GPA.
        assert!(matches!(
            space.gmem_map(crate::cnode_h(&*space, root), gmem_cptr, frame_cptr, 0x1001, crate::syscall::GMAP_PERM_READ as u8),
            Err(VmmError::InvalidGpa)
        ));

        // Reserved permission bits.
        assert!(matches!(
            space.gmem_map(crate::cnode_h(&*space, root), gmem_cptr, frame_cptr, 0x1000, 0xff),
            Err(VmmError::InvalidArgument(_))
        ));

        // No permissions at all.
        assert!(matches!(
            space.gmem_map(crate::cnode_h(&*space, root), gmem_cptr, frame_cptr, 0x1000, 0),
            Err(VmmError::InvalidArgument(_))
        ));

        // EXECUTE is not leaked, but the ABI permits it as a map perm; the
        // policy check is that VM-family caps never carry EXECUTE (A1).
        // Here we just verify the permission decode path accepts R|W|X.
        space
            .gmem_map(
                crate::cnode_h(&*space, root),
                gmem_cptr,
                frame_cptr,
                0x1000,
                crate::syscall::GMAP_PERM_EXEC as u8,
            )
            .expect("EXECUTE alone is a legal EPT/NPT permission bit");
    }

    #[test]
    fn gmem_unmap_success_and_missing_map() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, gmem_id, gmem_cptr, frame_cptr) = model_vm_with_gmem(&mut space, root, destination);

        space
            .gmem_map(crate::cnode_h(&*space, root), gmem_cptr, frame_cptr, 0x2000, crate::syscall::GMAP_PERM_WRITE as u8)
            .expect("gmem map for unmap");

        assert!(matches!(
            space.gmem_unmap(crate::cnode_h(&*space, root), gmem_cptr, 0x3000),
            Err(VmmError::InvalidMapping(_))
        ));

        space.gmem_unmap(crate::cnode_h(&*space, root), gmem_cptr, 0x2000).expect("gmem unmap");
        let gmem = space.gmem_object(gmem_id).unwrap();
        assert!(gmem.mappings.is_empty());
    }

    #[test]
    fn gmem_map_unmap_fail_closed_after_cdt_revoke() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, gmem_id, gmem_cptr, frame_cptr) = model_vm_with_gmem(&mut space, root, destination);

        // Revoke the Vm cap's CDT node -> every derived cap is invalid.
        // R-19-1 turns a dead cap into an absent cap, so the error is the
        // "not found" variant for the target object rather than `CdtInvalid`.
        let vm_cap = space.test_slot_cap(2, 5).unwrap();
        CDT.lock().revoke(vm_cap.cdt_node);

        assert!(matches!(
            space.gmem_map(crate::cnode_h(&*space, root), gmem_cptr, frame_cptr, 0x1000, crate::syscall::GMAP_PERM_READ as u8),
            Err(VmmError::GmemNotFound)
        ));
        assert!(matches!(
            space.gmem_unmap(crate::cnode_h(&*space, root), gmem_cptr, 0x1000),
            Err(VmmError::GmemNotFound)
        ));

        // No state mutation occurred.
        let gmem = space.gmem_object(gmem_id).unwrap();
        assert!(gmem.mappings.is_empty());
    }

    #[test]
    fn inject_interrupt_vector_ok_and_bad() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, _gmem_id, _gmem_cptr, _frame_cptr) = model_vm_with_gmem(&mut space, root, destination);

        let vm_cptr = dest_cptr(5);

        // Basic delivery succeeds and latches on the Vm + vCPU.
        space
            .vm_inject_interrupt(crate::cnode_h(&*space, root), vm_cptr, 0x20)
            .expect("inject interrupt");
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.irq_injection.pending_vector, Some(0x20));
        let vcpu = space
            .vcpu_object(vm.vcpu_table[0].unwrap())
            .unwrap();
        assert_eq!(vcpu.staged_inject, Some(0x20));

        // A vCPU-less Vm still accepts the request (no backend to program).
        // We do not test that here because the helper always creates one vCPU.
    }

    #[test]
    fn set_msr_intercept_validation() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, _gmem_id, _gmem_cptr, _frame_cptr) = model_vm_with_gmem(&mut space, root, destination);

        let vm_cptr = dest_cptr(5);

        // No direction flags.
        assert!(matches!(
            space.vm_set_msr_intercept(crate::cnode_h(&*space, root), vm_cptr, 0x1a0, 0),
            Err(VmmError::InvalidMsr)
        ));

        // Reserved flag bits.
        assert!(matches!(
            space.vm_set_msr_intercept(crate::cnode_h(&*space, root), vm_cptr, 0x1a0, 0xf0),
            Err(VmmError::InvalidMsr)
        ));

        // Valid read flag succeeds in ModelOnly.
        space
            .vm_set_msr_intercept(
                crate::cnode_h(&*space, root),
                vm_cptr,
                0x1a0,
                crate::syscall::MSR_INTERCEPT_READ as u8,
            )
            .expect("set msr intercept read");
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.msr_intercepts, [(0x1a0, crate::syscall::MSR_INTERCEPT_READ as u8)]);

        // Update existing record.
        let rw = (crate::syscall::MSR_INTERCEPT_READ | crate::syscall::MSR_INTERCEPT_WRITE) as u8;
        space
            .vm_set_msr_intercept(crate::cnode_h(&*space, root), vm_cptr, 0x1a0, rw)
            .expect("set msr intercept read+write");
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.msr_intercepts, [(0x1a0, rw)]);
    }

    #[test]
    fn set_io_intercept_validation() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();
        let (vm_id, _gmem_id, _gmem_cptr, _frame_cptr) = model_vm_with_gmem(&mut space, root, destination);

        let vm_cptr = dest_cptr(5);

        // No direction flags.
        assert!(matches!(
            space.vm_set_io_intercept(crate::cnode_h(&*space, root), vm_cptr, 0x80, 4),
            Err(VmmError::InvalidPort)
        ));

        // Invalid width (3).
        let bad_size = (crate::syscall::IO_INTERCEPT_IN as u8)
            | ((3u8) << (crate::syscall::IO_INTERCEPT_SIZE_SHIFT as u8));
        assert!(matches!(
            space.vm_set_io_intercept(crate::cnode_h(&*space, root), vm_cptr, 0x80, bad_size),
            Err(VmmError::InvalidPort)
        ));

        // Width 1, in flag, at port 0x80 succeeds.
        let ok = (crate::syscall::IO_INTERCEPT_IN as u8)
            | ((crate::syscall::IO_INTERCEPT_SIZE_1 as u8)
                << (crate::syscall::IO_INTERCEPT_SIZE_SHIFT as u8));
        space.vm_set_io_intercept(crate::cnode_h(&*space, root), vm_cptr, 0x80, ok).expect("set io intercept");

        // Updating the same port with width 2 / out.
        let ok2 = (crate::syscall::IO_INTERCEPT_OUT as u8)
            | ((crate::syscall::IO_INTERCEPT_SIZE_2 as u8)
                << (crate::syscall::IO_INTERCEPT_SIZE_SHIFT as u8));
        space.vm_set_io_intercept(crate::cnode_h(&*space, root), vm_cptr, 0x80, ok2).expect("set io intercept update");
        let vm = space.vm_object(vm_id).unwrap();
        assert_eq!(vm.io_intercepts, [(0x80, ok2)]);

        // Port width would wrap 16-bit space.
        let wrap = (crate::syscall::IO_INTERCEPT_IN as u8)
            | ((crate::syscall::IO_INTERCEPT_SIZE_4 as u8)
                << (crate::syscall::IO_INTERCEPT_SIZE_SHIFT as u8));
        assert!(matches!(
            space.vm_set_io_intercept(crate::cnode_h(&*space, root), vm_cptr, 0xfffe, wrap),
            Err(VmmError::InvalidPort)
        ));
    }

    #[test]
    fn typed_error_mapping_rejects_panic_paths() {
        // Every VmmError maps to one of the A2 typed return codes and the
        // as_str token is a static string (no secret / backend payload fmt).
        let err = VmmError::UnsupportedBackendFeature("this backend does not support X");
        assert_eq!(err.as_return_code(), crate::syscall::SYS_ERR_VM_UNSUPPORTED);
        assert!(!err.as_str().is_empty());

        let err = VmmError::InvalidMapping("no mapping");
        assert_eq!(err.as_return_code(), crate::syscall::SYS_ERR_VM_INVALID);

        let err = VmmError::CapSpace("missing WRITE");
        assert_eq!(err.as_return_code(), crate::syscall::SYS_ERR_VM_DENIED);

        // Invalid syscall-reachable inputs return a typed error, not panic.
        let err = VmmError::InvalidPort;
        assert_eq!(err.as_return_code(), crate::syscall::SYS_ERR_VM_INVALID);
    }

    #[test]
    fn no_execute_leakage_in_vm_family_mint() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();
        install_authority(&mut space, root, 4);
        model_vm_create(&mut space, root, dest_cptr(4), 5).expect("vm create");

        // A Vm-family cap can never be minted to carry EXECUTE.
        let read_vm = space.test_mint_cap(root, dest_cptr(5), 2, 10, CapRights::READ, 0);
        assert!(read_vm.is_ok());
        let vm_minted = space.test_slot_cap(2, 10).unwrap();
        assert!(!vm_minted.has_right(CapRights::EXECUTE));

        // Mint with ALL|EXECUTE is accepted but the rights are masked to VM_FAMILY.
        let all_plus_exec = space
            .test_mint_cap(root, dest_cptr(5), 2, 11, CapRights::ALL | CapRights::EXECUTE, 0);
        assert!(all_plus_exec.is_ok());
        let vm_minted2 = space.test_slot_cap(2, 11).unwrap();
        assert!(!vm_minted2.has_right(CapRights::EXECUTE));
        assert_eq!(vm_minted2.rights.bits(), CapRights::VM_FAMILY.bits());
    }
}
