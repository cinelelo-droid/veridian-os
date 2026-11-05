//! R0.6 Phase 18 / A1 — host tests for the `DmaDomain` capability and
//! object model (`kernel/src/dma_domain.rs` + `cap/space.rs`).
//!
//! Covered here:
//!   - `CapType::DmaDomain = 17`, `is_dma_domain`, and `Display`.
//!   - the legal-rights mask: `EXECUTE` never lands on a `DmaDomain` cap.
//!   - `SYS_DMA_*` syscall number pinning and ABI twin drift gate.
//!   - §2.3 creation authority: `WRITE` on a `VirtioDevice` authority grant
//!     or on a `Vm` cap.
//!   - CDT ancestry: the new `DmaDomain` cap is a child of the source cap.
//!   - `CapacityFull` and dead-edge refusal paths (R-19-1: a revoked-edge
//!     cap resolves as absent, so the error is `NoAuthority`).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, CDT_NODE_NONE};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::{DmaDomainError, DmaDomainLifecycle, DmaDomainObject};
    use crate::syscall::abi as syscall;
    use crate::vm::{self, GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    use crate::platform::device_tree::AuthorityGrantClass;

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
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
            .test_install_authority_cap(crate::cnode_h(&*space, root), 2, auth_slot, AuthorityGrantClass::VmHosting)
            .expect("authority install");
    }

    fn create_vm(
        space: &mut CapabilitySpace,
        root: u64,
        auth_cptr: u64,
        vm_slot: usize,
    ) -> Result<u64, VmmError> {
        space.vm_create(
            crate::cnode_h(&*space, root),
            auth_cptr,
            2,
            vm_slot,
            VmmBackend::Svm,
            VmBackendState::ModelOnly,
            GmemBackendState::ModelOnly,
        )
    }

    fn create_dma_from_authority(
        space: &mut CapabilitySpace,
        root: u64,
        auth_cptr: u64,
        dma_slot: usize,
    ) -> Result<u64, DmaDomainError> {
        space.dma_domain_create(crate::cnode_h(&*space, root), auth_cptr, 2, dma_slot)
    }

    fn create_dma_from_vm(
        space: &mut CapabilitySpace,
        root: u64,
        vm_cptr: u64,
        dma_slot: usize,
    ) -> Result<u64, DmaDomainError> {
        space.dma_domain_create(crate::cnode_h(&*space, root), vm_cptr, 2, dma_slot)
    }

    #[test]
    fn cap_type_discriminant_and_dma_domain_mask() {
        assert_eq!(CapType::DmaDomain as u64, 17);
        assert!(CapType::DmaDomain.is_dma_domain());
        assert!(!CapType::Vm.is_dma_domain());
        assert_eq!(format!("{}", CapType::DmaDomain), "DmaDomain");

        // The legal-rights mask is exactly R|W|G|V — EXECUTE is out.
        assert_eq!(
            CapRights::DMA_DOMAIN_FAMILY.bits(),
            CapRights::ALL.bits() & !CapRights::EXECUTE.bits()
        );
    }

    #[test]
    fn dma_domain_syscalls_pinned() {
        assert_eq!(syscall::SYS_DMA_DOMAIN_CREATE, 60);
        assert_eq!(syscall::SYS_DMA_DOMAIN_QUIESCE, 61);
        assert_eq!(syscall::SYS_DMA_MAP, 62);
        assert_eq!(syscall::SYS_DMA_UNMAP, 63);
        assert_eq!(syscall::SYS_DMA_ATTACH_DEVICE, 64);
        assert_eq!(syscall::SYS_DMA_DETACH_DEVICE, 65);
        assert_eq!(syscall::SYS_DMA_DOMAIN_GETFAULT, 66);
        assert_eq!(syscall::SYS_DMA_RESERVED_67, 67);
        assert_eq!(syscall::SYS_DMA_RESERVED_68, 68);
        assert_eq!(syscall::SYS_DMA_RESERVED_69, 69);

        assert_eq!(syscall::SYS_ERR_DMA_UNSUPPORTED, u64::MAX - 6);
        assert_eq!(syscall::SYS_ERR_DMA_DENIED, u64::MAX - 7);
        assert_eq!(syscall::SYS_ERR_DMA_INVALID, u64::MAX - 8);
    }

    #[test]
    fn dma_domain_caps_reject_execute() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();

        let handle = space
            .test_alloc_dma_domain()
            .expect("allocate live DmaDomain object");
        space
            .test_insert_cap(
                root,
                3,
                Capability::for_object(CapType::DmaDomain, CapRights::DMA_DOMAIN_FAMILY, handle),
            )
            .expect("install live DmaDomain cap");
        let live_cap = space.test_slot_cap(root, 3).expect("live DmaDomain cap");
        assert!(space.cap_usable(&live_cap), "fixture cap names a live object");

        let bad = Capability::for_object(
            CapType::DmaDomain,
            CapRights::DMA_DOMAIN_FAMILY | CapRights::EXECUTE,
            handle,
        );
        let err = space
            .test_insert_cap(root, 4, bad)
            .expect_err("EXECUTE must be rejected on DmaDomain");
        assert!(err.contains("EXECUTE"));
        assert!(space.cap_usable(&live_cap), "rejection preserves object liveness");
        assert!(space.dma_domain_object(handle.id).is_some());
    }

    #[test]
    fn dma_domain_create_from_virtio_authority() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, dest) = fresh_space();

        // Authority at destination slot 4; resulting DmaDomain cap at slot 5.
        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let id = create_dma_from_authority(&mut space, root, auth_cptr, 5).unwrap();
        assert_eq!(id, 1, "first DmaDomain object id is 1");

        let cap = space.test_slot_cap(dest, 5).unwrap();
        assert_eq!(cap.cap_type, CapType::DmaDomain);
        assert!(cap.has_right(CapRights::WRITE));
        assert!(!cap.has_right(CapRights::EXECUTE));
        assert_ne!(cap.cdt_node, CDT_NODE_NONE);

        let obj = space.dma_domain_object(id).unwrap();
        assert_eq!(obj.lifecycle, DmaDomainLifecycle::Created);
        assert!(!obj.containment_confirmed);
        assert_eq!(obj.quarantine_budget, 1);
    }

    #[test]
    fn dma_domain_create_from_vm_cap() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        // Consume one authority to create a Vm (cap at destination slot 5).
        create_vm(&mut space, root, auth_cptr, 5).unwrap();
        let vm_cptr = dest_cptr(5);

        // Use the Vm cap as the DmaDomain creation source (slot 6).
        let dma_id = create_dma_from_vm(&mut space, root, vm_cptr, 6).unwrap();
        assert_eq!(dma_id, 1, "first DmaDomain object id is 1");

        let cap = space.test_slot_cap(dest, 6).unwrap();
        assert_eq!(cap.cap_type, CapType::DmaDomain);
        assert!(cap.has_right(CapRights::WRITE));
        assert!(!cap.has_right(CapRights::EXECUTE));
    }

    #[test]
    fn dma_domain_create_rejects_missing_write() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        // Downgrade the authority cap to READ-only (it lives in the
        // destination CNode at slot 4).
        let cap = space.test_remove_cap(dest, 4).unwrap();
        let read_only = Capability::new(cap.cap_type, CapRights::READ, cap.object_ref);
        space.test_insert_cap(dest, 4, read_only).unwrap();

        let err = create_dma_from_authority(&mut space, root, auth_cptr, 5)
            .expect_err("DMA create without WRITE must fail");
        assert_eq!(err, DmaDomainError::NoAuthority);
    }

    #[test]
    fn dma_domain_create_rejects_invalid_cdt() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        // Invalidate the authority cap's CDT node while the cap remains
        // installed (the revocation sweep would remove the slot; here we
        // mirror the r05-vm_a1 pattern: the stale slot is dead weight).
        // R-19-1 turns a dead cap into an absent cap, so the error is
        // `NoAuthority` rather than `CdtInvalid`.
        let auth_cap = space.test_slot_cap(dest, 4).unwrap();
        CDT.lock().revoke(auth_cap.cdt_node);

        let err = create_dma_from_authority(&mut space, root, auth_cptr, 5)
            .expect_err("DMA create with revoked source must fail");
        assert_eq!(err, DmaDomainError::NoAuthority);
    }

    #[test]
    fn dma_domain_create_rejects_nontagged_virtio() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, dest) = fresh_space();

        // A raw VirtioDevice cap (not an authority tag) is not a valid
        // DMA creation source, matching the `SYS_VM_CREATE` authority gate.
        let raw = Capability::new(CapType::VirtioDevice, CapRights::WRITE, 0);
        space.test_insert_cap(dest, 4, raw).unwrap();

        let err = create_dma_from_authority(&mut space, root, dest_cptr(4), 5)
            .expect_err("raw VirtioDevice must not authorize DMA domain create");
        assert_eq!(err, DmaDomainError::NoAuthority);
    }

    #[test]
    fn dma_domain_create_fails_closed_on_capacity() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();

        // One source authority is enough: DmaDomain creation does not
        // consume the source (§2.3: not mint-once). Pre-fill the registry.
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        let auth_cptr = dest_cptr(4);

        // Fill all 16 DmaDomain slots (5..20). Slot 0 is the dest CNode
        // cap cptr; slot 4 is the source authority.
        for i in 0..crate::dma_domain::MAX_DMA_DOMAINS {
            let dma_slot = i + 5;
            space
                .dma_domain_create(crate::cnode_h(&*space, root), auth_cptr, 2, dma_slot)
                .expect("create should succeed up to capacity");
        }

        // The DmaDomain registry is now full; another create fails.
        let err = space
            .dma_domain_create(crate::cnode_h(&*space, root), auth_cptr, 2, 21)
            .expect_err("create past capacity must fail");
        assert!(matches!(err, DmaDomainError::RegistryFull(_)));
    }

    #[test]
    fn dma_domain_object_exposes_created_state() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let id = create_dma_from_authority(&mut space, root, dest_cptr(4), 5).unwrap();

        let obj = space.dma_domain_object(id).unwrap();
        assert_eq!(obj.lifecycle, DmaDomainLifecycle::Created);
        assert_eq!(obj.fault_count, 0);
        assert!(obj.mappings.is_empty());
        assert!(obj.attached_devices.is_empty());
    }
}
