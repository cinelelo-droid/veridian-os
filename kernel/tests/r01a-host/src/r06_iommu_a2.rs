//! R0.6 Phase 18 / A2 — host tests for `SYS_DMA_MAP` and `SYS_DMA_UNMAP`.
//!
//! Covered here:
//!   - perms-aware Frame right amplification prevention (A16-D-5).
//!   - IOVA alignment, overflow, overlap, and frame-bounds validation.
//!   - map/unmap round-trip and exact unmap semantics.
//!   - Frame retention via `dma_ref_count` while a mapping is live.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::{
        DmaDomainError, DmaDomainLifecycle, DMA_PERM_READ, DMA_PERM_WRITE,
    };
    use crate::vm;

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        crate::cap::cdt::CDT.lock().init(2048);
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

    fn create_dma_domain(
        space: &mut CapabilitySpace,
        root: u64,
        auth_cptr: u64,
        dma_slot: usize,
    ) -> Result<u64, DmaDomainError> {
        space.dma_domain_create(crate::cnode_h(&*space, root), auth_cptr, 2, dma_slot)
    }

    fn create_frame(space: &mut CapabilitySpace, dest: u64, slot: usize) -> u64 {
        space.test_create_frame(dest, slot).expect("frame creation")
    }

    fn new_mapped_domain() -> (
        Box<CapabilitySpace>,
        u64,
        u64,
        u64,
        u64,
        u64,
        u64,
    ) {
        let (mut space, root, dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let dma_cptr = dest_cptr(5);

        let frame_id = create_frame(&mut space, dest, 6);
        let frame_cptr = dest_cptr(6);

        (space, root, dest, domain_id, dma_cptr, frame_id, frame_cptr)
    }

    #[test]
    fn dma_domain_map_and_unmap_round_trip() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest, _domain_id, dma_cptr, frame_id, frame_cptr) =
            new_mapped_domain();

        space
            .dma_domain_map(crate::cnode_h(&*space, root), dma_cptr, frame_cptr, 0x10000, 0x1000, DMA_PERM_READ)
            .expect("map");

        let domain = space.dma_domain_object(1).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Active);
        assert_eq!(domain.mappings.len(), 1);
        let mapping = &domain.mappings[0];
        assert_eq!(mapping.iova, 0x10000);
        assert_eq!(mapping.len, 0x1000);
        assert_eq!(mapping.frame_ref, frame_id);
        assert_eq!(mapping.perms, DMA_PERM_READ);

        let frame = space.frame_object(frame_id).unwrap();
        assert_eq!(frame.dma_ref_count(), 1);

        space
            .dma_domain_unmap(crate::cnode_h(&*space, root), dma_cptr, 0x10000, 0x1000)
            .expect("unmap");
        let domain = space.dma_domain_object(1).unwrap();
        assert!(domain.mappings.is_empty());
        let frame = space.frame_object(frame_id).unwrap();
        assert_eq!(frame.dma_ref_count(), 0);
    }

    #[test]
    fn dma_domain_map_rejects_unaligned() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest, _domain_id, dma_cptr, _frame_id, frame_cptr) =
            new_mapped_domain();

        let err = space
            .dma_domain_map(crate::cnode_h(&*space, root), dma_cptr, frame_cptr, 0x10001, 0x1000, DMA_PERM_READ)
            .expect_err("unaligned iova");
        assert!(matches!(err, DmaDomainError::InvalidArgument(_)));

        let err = space
            .dma_domain_map(crate::cnode_h(&*space, root), dma_cptr, frame_cptr, 0x10000, 0x0800, DMA_PERM_READ)
            .expect_err("unaligned len");
        assert!(matches!(err, DmaDomainError::InvalidArgument(_)));
    }

    #[test]
    fn dma_domain_map_rejects_zero_and_unknown_perms() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest, _domain_id, dma_cptr, _frame_id, frame_cptr) =
            new_mapped_domain();

        let err = space
            .dma_domain_map(crate::cnode_h(&*space, root), dma_cptr, frame_cptr, 0x10000, 0, DMA_PERM_READ)
            .expect_err("zero len");
        assert!(matches!(err, DmaDomainError::InvalidArgument(_)));

        let err = space
            .dma_domain_map(crate::cnode_h(&*space, root), dma_cptr, frame_cptr, 0x10000, 0x1000, 0)
            .expect_err("zero perms");
        assert!(matches!(err, DmaDomainError::InvalidArgument(_)));

        let err = space
            .dma_domain_map(crate::cnode_h(&*space, root), dma_cptr, frame_cptr, 0x10000, 0x1000, 0xff)
            .expect_err("unknown permission bits");
        assert!(matches!(err, DmaDomainError::InvalidArgument(_)));
    }

    #[test]
    fn dma_domain_map_rejects_overflow() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest, domain_id, dma_cptr, frame_id, frame_cptr) =
            new_mapped_domain();

        // F-12 #5: a page-ALIGNED iova whose checked_add overflows — the
        // alignment gate cannot fire first. `len = 0x1000` also passes the
        // frame-bounds check, so if the overflow gate were deleted this map
        // would SUCCEED: the error assertion is mutation-sensitive.
        let err = space
            .dma_domain_map(
                crate::cnode_h(&*space, root),
                dma_cptr,
                frame_cptr,
                0xFFFF_FFFF_FFFF_F000,
                0x1000,
                DMA_PERM_READ,
            )
            .expect_err("iova+len overflow must be refused");
        assert!(matches!(err, DmaDomainError::InvalidArgument(_)));
        let domain = space.dma_domain_object(domain_id).unwrap();
        assert!(
            domain.mappings.is_empty(),
            "a refused map must not record a mapping"
        );
        assert_eq!(
            space.frame_object(frame_id).unwrap().dma_ref_count(),
            0,
            "a refused map must not retain the frame"
        );
    }

    #[test]
    fn dma_domain_map_rejects_exceeds_frame() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest, _domain_id, dma_cptr, _frame_id, frame_cptr) =
            new_mapped_domain();

        let err = space
            .dma_domain_map(crate::cnode_h(&*space, root), dma_cptr, frame_cptr, 0x10000, 0x2000, DMA_PERM_READ)
            .expect_err("mapping larger than frame");
        assert!(matches!(err, DmaDomainError::InvalidArgument(_)));
    }

    #[test]
    fn dma_domain_map_rejects_overlap() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest, _domain_id, dma_cptr, _frame_id, frame_cptr) =
            new_mapped_domain();

        space
            .dma_domain_map(crate::cnode_h(&*space, root), dma_cptr, frame_cptr, 0x10000, 0x1000, DMA_PERM_READ)
            .unwrap();

        let err = space
            .dma_domain_map(crate::cnode_h(&*space, root), dma_cptr, frame_cptr, 0x10000, 0x1000, DMA_PERM_READ)
            .expect_err("identical mapping overlap");
        assert!(matches!(err, DmaDomainError::InvalidArgument(_)));

        let err = space
            .dma_domain_map(crate::cnode_h(&*space, root), dma_cptr, frame_cptr, 0x10800, 0x1000, DMA_PERM_READ)
            .expect_err("partial overlap");
        assert!(matches!(err, DmaDomainError::InvalidArgument(_)));

        // Non-overlapping is allowed.
        space
            .dma_domain_map(crate::cnode_h(&*space, root), dma_cptr, frame_cptr, 0x20000, 0x1000, DMA_PERM_READ)
            .expect("non-overlapping map");
    }

    #[test]
    fn dma_domain_map_rejects_domain_without_write() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let dma_cptr = dest_cptr(5);

        // Downgrade the DmaDomain cap to READ-only.
        let cap = space.test_remove_cap(dest, 5).unwrap();
        let read_only = Capability::new(CapType::DmaDomain, CapRights::READ, domain_id);
        space.test_insert_cap(dest, 5, read_only).unwrap();

        let frame_id = create_frame(&mut space, dest, 6);
        let frame_cptr = dest_cptr(6);

        let err = space
            .dma_domain_map(crate::cnode_h(&*space, root), dma_cptr, frame_cptr, 0x10000, 0x1000, DMA_PERM_READ)
            .expect_err("domain without WRITE");
        assert_eq!(err, DmaDomainError::NoAuthority);

        // Restore write cap so the final drop does not leak a stray object.
        let _ = space.test_remove_cap(dest, 5);
        space.test_insert_cap(dest, 5, cap).unwrap();
        let _frame = space.frame_object(frame_id);
    }

    #[test]
    fn dma_domain_map_rejects_frame_without_required_rights() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, dest, _domain_id, dma_cptr, _frame_id, _frame_cptr) =
            new_mapped_domain();

        // Replace the all-rights Frame cap with a READ-only one.
        let _ = space.test_remove_cap(dest, 6).unwrap();
        let frame_id2 = create_frame(&mut space, dest, 6);
        let _ = space.test_remove_cap(dest, 6).unwrap();
        let read_only = Capability::new(CapType::Frame, CapRights::READ, frame_id2);
        space.test_insert_cap(dest, 6, read_only).unwrap();
        let frame_cptr = dest_cptr(6);

        let err = space
            .dma_domain_map(crate::cnode_h(&*space, root), dma_cptr, frame_cptr, 0x10000, 0x1000, DMA_PERM_WRITE)
            .expect_err("frame without WRITE for device-writable");
        assert_eq!(err, DmaDomainError::NoAuthority);

        // GRANT alone is never sufficient.
        let _ = space.test_remove_cap(dest, 6).unwrap();
        let grant_only = Capability::new(CapType::Frame, CapRights::GRANT, frame_id2);
        space.test_insert_cap(dest, 6, grant_only).unwrap();
        let err = space
            .dma_domain_map(crate::cnode_h(&*space, root), dma_cptr, frame_cptr, 0x10000, 0x1000, DMA_PERM_READ)
            .expect_err("GRANT alone");
        assert_eq!(err, DmaDomainError::NoAuthority);
    }

    #[test]
    fn dma_domain_unmap_rejects_nonexistent() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest, _domain_id, dma_cptr, _frame_id, _frame_cptr) =
            new_mapped_domain();

        let err = space
            .dma_domain_unmap(crate::cnode_h(&*space, root), dma_cptr, 0x10000, 0x1000)
            .expect_err("unmap without mapping");
        assert!(matches!(err, DmaDomainError::InvalidArgument(_)));
    }

    /// F-12 #4: exact-unmap-only — the removal predicate is
    /// `m.iova == iova && m.len == len`; a sub-range, an offset start, or a
    /// wrong length must be refused with the mapping and the frame's
    /// dma_ref left untouched. The exact-range positive control proves the
    /// test is not passing by refusing everything.
    #[test]
    fn dma_domain_unmap_requires_exact_range() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest, domain_id, dma_cptr, frame_id, frame_cptr) =
            new_mapped_domain();

        space
            .dma_domain_map(crate::cnode_h(&*space, root), dma_cptr, frame_cptr, 0x10000, 0x1000, DMA_PERM_READ)
            .unwrap();

        for (iova, len) in [
            (0x10000u64, 0x0800u64), // same start, partial range
            (0x10000, 0x2000),       // same start, wrong length
            (0x10800, 0x0800),       // offset start inside the mapping
            (0x0F000, 0x1000),       // overlapping start, wrong iova
        ] {
            let err = space
                .dma_domain_unmap(crate::cnode_h(&*space, root), dma_cptr, iova, len)
                .expect_err("non-exact unmap must be refused");
            assert!(
                matches!(err, DmaDomainError::InvalidArgument(_)),
                "iova={iova:#x} len={len:#x}"
            );
            assert_eq!(
                space.dma_domain_object(domain_id).unwrap().mappings.len(),
                1,
                "a refused unmap must not drop the mapping"
            );
            assert_eq!(
                space.frame_object(frame_id).unwrap().dma_ref_count(),
                1,
                "a refused unmap must not release the frame ref"
            );
        }

        // Positive control: the exact range still unmaps.
        space
            .dma_domain_unmap(crate::cnode_h(&*space, root), dma_cptr, 0x10000, 0x1000)
            .expect("exact unmap");
        assert!(
            space
                .dma_domain_object(domain_id)
                .unwrap()
                .mappings
                .is_empty()
        );
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
    }

    #[test]
    fn dma_domain_map_retains_frame_during_destroy() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let dma_cptr = dest_cptr(5);

        let frame_id = create_frame(&mut space, dest, 6);
        let frame_cptr = dest_cptr(6);

        space
            .dma_domain_map(crate::cnode_h(&*space, root), dma_cptr, frame_cptr, 0x10000, 0x1000, DMA_PERM_READ)
            .unwrap();

        // An active (unquiesced) `DmaDomain` blocks CSpace teardown
        // (R0.6 §3.2 / A-16-5), so the frame stays retained.
        assert!(space.destroy_cspace(root).is_err(),
                "destroy must refuse an unquiesced mapped domain");

        let frame = space.frame_object(frame_id).expect("frame retained");
        assert_eq!(frame.dma_ref_count(), 1);

        let domain = space.dma_domain_object(domain_id).expect("domain retained");
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Active);
        assert_eq!(domain.mappings.len(), 1);
    }
}
