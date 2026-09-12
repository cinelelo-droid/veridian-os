//! R0.6 Phase 18 / A3 — host tests for `SYS_DMA_DOMAIN_QUIESCE` and the
//! §9-composed teardown rank.
//!
//! Covered here:
//!   - quiesce state transitions (Created/Active -> Quiesced).
//!   - quiesce fails closed when devices are attached (no `iommu-program`).
//!   - quiesce requires `WRITE` on the domain cap.
//!   - `destroy_cspace` preflight refuses unquiesced domains with zero
//!     mutation and accepts `Quiesced` or `Quarantined` with containment.
//!   - teardown frees the `DmaDomain` and releases each mapped `Frame` ref.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::space::CapabilitySpace;
    use crate::cap::untyped::UntypedMemory;
    use crate::dma_domain::{
        DmaDomainError, DmaDomainLifecycle, DMA_PERM_READ,
    };
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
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

    #[test]
    fn dma_domain_quiesce_created_empty_succeeds() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let dma_cptr = dest_cptr(5);

        space.dma_domain_quiesce(crate::cnode_h(&*space, root), dma_cptr).expect("quiesce empty domain");

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quiesced);
        assert!(domain.containment_confirmed);
    }

    #[test]
    fn dma_domain_quiesce_active_with_mapping_succeeds() {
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

        space.dma_domain_quiesce(crate::cnode_h(&*space, root), dma_cptr).expect("quiesce mapped domain");

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quiesced);
        assert!(domain.containment_confirmed);

        // Mappings survive quiesce; teardown unmaps them.
        assert_eq!(domain.mappings.len(), 1);

        // Frame is retained while mapping is live.
        let frame = space.frame_object(frame_id).unwrap();
        assert_eq!(frame.dma_ref_count(), 1);
    }

    #[test]
    fn dma_domain_quiesce_requires_write() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let _dma_cptr = dest_cptr(5);

        // Replace the all-rights DmaDomain cap with a READ-only one.
        let _ = space.test_remove_cap(dest, 5).unwrap();
        let read_only = Capability::new(CapType::DmaDomain, CapRights::READ, domain_id);
        space.test_insert_cap(dest, 5, read_only).unwrap();
        let dma_cptr = dest_cptr(5);

        let err = space
            .dma_domain_quiesce(crate::cnode_h(&*space, root), dma_cptr)
            .expect_err("quiesce without WRITE");
        assert_eq!(err, DmaDomainError::NoAuthority);

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Created);
    }

    #[test]
    fn dma_domain_quiesce_idempotent_when_quiesced() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let dma_cptr = dest_cptr(5);

        space.dma_domain_quiesce(crate::cnode_h(&*space, root), dma_cptr).unwrap();
        space.dma_domain_quiesce(crate::cnode_h(&*space, root), dma_cptr).unwrap();

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quiesced);
    }

    #[test]
    fn dma_domain_quiesce_fails_closed_with_attached_device() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let dma_cptr = dest_cptr(5);

        // Inject a synthetic attached device record.  In 18.5 the attach
        // surface will produce these through the broker/IOMMU policy path;
        // here we just exercise the quiesce fail-closed rule.
        let domain_token = space.dma_domain_object(domain_id).unwrap().broker_token();
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .attached_devices
            .push(crate::platform::broker::authority::DeviceAttachmentToken::new(
                crate::platform::broker::authority::DeviceAttachmentId::new(0x1234).unwrap(),
                crate::platform::broker::authority::DeviceAttachmentGeneration::new(
                    domain_token.generation().get(),
                )
                .unwrap(),
                crate::platform::broker::authority::DeviceAttachmentGeneration::initial(),
                domain_token,
                crate::platform::broker::authority::DeviceIdentity::new(0, 1).unwrap(),
            ))
            .unwrap();

        let err = space
            .dma_domain_quiesce(crate::cnode_h(&*space, root), dma_cptr)
            .expect_err("quiesce with attached device");
        assert!(matches!(err, DmaDomainError::UnsupportedBackend(_)));

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert!(!domain.containment_confirmed);
    }

    #[test]
    fn dma_domain_destroy_preflight_refuses_unquiesced() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let dma_cptr = dest_cptr(5);

        let frame_id = create_frame(&mut space, dest, 6);
        let frame_cptr = dest_cptr(6);

        // An untyped candidate too, so "no object freed" covers more than
        // the domain/frame pair.
        let ut = UntypedMemory::new_owned(PhysAddr::new(0x40_0000), 16, 4);
        let ut_handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle),
            )
            .expect("untyped cap");

        space
            .dma_domain_map(crate::cnode_h(&*space, root), dma_cptr, frame_cptr, 0x10000, 0x1000, DMA_PERM_READ)
            .unwrap();

        // Snapshot the installed caps before the refusal (Capability is
        // not PartialEq — compare the identity fields).
        let cap_id = |c: &Capability| (c.cap_type, c.object_ref, c.object_gen, c.cdt_node);
        let domain_cap_before = space.test_slot_cap(dest, 5).unwrap();
        let frame_cap_before = space.test_slot_cap(dest, 6).unwrap();
        assert!(PMM.lock().take_free_log().is_empty());

        // Active mapped domain refuses CSpace destroy — F-12 #8: with
        // ZERO mutation, not just an error.
        assert!(space.destroy_cspace(root).is_err());

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Active);
        assert_eq!(domain.mappings.len(), 1, "mapping record intact");

        // No CNode slot was cleared: every cap still resolves to the same
        // object, and the still-resolving domain cap proves its CDT edge
        // was not revoked (a dead edge resolves as absent).
        assert_eq!(
            space.test_slot_cap(dest, 5).as_ref().map(&cap_id),
            Some(cap_id(&domain_cap_before)),
            "domain cap slot must be untouched"
        );
        assert_eq!(
            space.test_slot_cap(dest, 6).as_ref().map(&cap_id),
            Some(cap_id(&frame_cap_before)),
            "frame cap slot must be untouched"
        );
        assert!(
            space.lookup_slot_cap(root, dma_cptr).is_some(),
            "refused destroy must not revoke the domain cap's CDT edge"
        );
        assert!(space.test_slot_cap(root, 0).is_some());
        assert!(space.test_slot_cap(root, 2).is_some());

        // No frame or untyped was freed — and nothing reached the PMM.
        assert_eq!(
            space.frame_object(frame_id).unwrap().dma_ref_count(),
            1,
            "frame still pinned by the live mapping"
        );
        assert!(
            space.untyped_object(ut_handle.id).is_some(),
            "untyped slot must not be freed by a refused destroy"
        );
        assert!(
            PMM.lock().take_free_log().is_empty(),
            "a refused destroy must not free anything to the PMM"
        );

        // Repeatable: nothing was drained underneath, so the second
        // attempt refuses identically.
        assert!(space.destroy_cspace(root).is_err());
        assert_eq!(
            space.dma_domain_object(domain_id).unwrap().lifecycle,
            DmaDomainLifecycle::Active
        );
    }

    #[test]
    fn dma_domain_destroy_frees_quiesced_and_releases_frame() {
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
        space.dma_domain_quiesce(crate::cnode_h(&*space, root), dma_cptr).unwrap();

        let report = space.destroy_cspace(root).expect("destroy after quiesce");
        assert!(report.dma_domains_freed == 1);
        assert!(report.frames == 1);

        assert!(space.dma_domain_object(domain_id).is_none());
        assert!(space.frame_object(frame_id).is_none());
    }

    #[test]
    fn dma_domain_destroy_preflight_accepts_quarantined_with_containment() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let _dma_cptr = dest_cptr(5);

        // Directly set the teardown-eligible quarantined state.  This is the
        // A-16-5 path: containment was confirmed before quarantine.
        let domain = space.dma_domain_object_mut(domain_id).unwrap();
        domain.lifecycle = DmaDomainLifecycle::Quarantined;
        domain.containment_confirmed = true;

        let report = space.destroy_cspace(root).expect("destroy quarantined");
        assert!(report.dma_domains_freed == 1);
        assert!(space.dma_domain_object(domain_id).is_none());
    }

    #[test]
    fn dma_domain_destroy_preflight_refuses_quarantined_without_containment() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();

        let domain = space.dma_domain_object_mut(domain_id).unwrap();
        domain.lifecycle = DmaDomainLifecycle::Quarantined;
        domain.containment_confirmed = false;

        // The destroy must fail because containment is not confirmed.
        assert!(space.destroy_cspace(root).is_err());

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
    }

    #[test]
    fn dma_domain_map_rejects_quiesced_domain() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let dma_cptr = dest_cptr(5);

        space.dma_domain_quiesce(crate::cnode_h(&*space, root), dma_cptr).unwrap();

        let frame_id = create_frame(&mut space, dest, 6);
        let frame_cptr = dest_cptr(6);

        let err = space
            .dma_domain_map(crate::cnode_h(&*space, root), dma_cptr, frame_cptr, 0x10000, 0x1000, DMA_PERM_READ)
            .expect_err("map on quiesced domain");
        assert!(matches!(err, DmaDomainError::InvalidState(_)));

        let frame = space.frame_object(frame_id).unwrap();
        assert_eq!(frame.dma_ref_count(), 0);
    }

    #[test]
    fn dma_domain_unmap_rejects_quarantined_domain() {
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

        // Manually place the domain in a terminal quarantined state.
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .lifecycle = DmaDomainLifecycle::Quarantined;

        let err = space
            .dma_domain_unmap(crate::cnode_h(&*space, root), dma_cptr, 0x10000, 0x1000)
            .expect_err("unmap on quarantined domain");
        assert!(matches!(err, DmaDomainError::InvalidState(_)));

        let frame = space.frame_object(frame_id).unwrap();
        assert_eq!(frame.dma_ref_count(), 1);
    }

    /// F-12 #7 (F-2 variant B): the `has_dma_ref` retain branch must fire
    /// when the frame's pinning domain is referenced by a cap OUTSIDE the
    /// destroyed tree — the domain survives, so the mapped frame's object
    /// must be retained, not freed.
    #[test]
    fn dma_pinned_frame_retained_when_domain_survives_destroy() {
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

        // A CNode outside root's tree holds a live cap to the domain —
        // the delegated-holding shape of F-2 variant B. Preflight skips
        // the domain (it survives); the frame's dma_ref must retain it.
        let foreign = space.test_create_cnode(6).expect("foreign cnode");
        let domain_cap = space.test_slot_cap(dest, 5).unwrap();
        space
            .test_insert_cap(foreign, 0, domain_cap)
            .expect("foreign domain cap");

        let report = space.destroy_cspace(root).expect("destroy with surviving domain");
        assert_eq!(
            report.dma_domains_freed, 0,
            "a domain referenced outside the tree must survive"
        );
        assert_eq!(
            report.frames, 0,
            "the dma-pinned frame must take the retain branch"
        );
        let domain = space.dma_domain_object(domain_id).expect("domain retained");
        assert_eq!(domain.mappings.len(), 1, "mapping record survives");
        let frame = space.frame_object(frame_id).expect("frame object retained");
        assert_eq!(
            frame.dma_ref_count(),
            1,
            "the surviving mapping still pins the frame"
        );
    }

    /// F-12 #10 — the test that would have caught F-1: after the domain
    /// cap's CDT edge is revoked, `dma_domain_map`/`dma_domain_unmap` must
    /// refuse the stale cap (it resolves as absent — `CapSpace`, the
    /// `CdtInvalid` equivalent through `lookup_slot_cap`).
    #[test]
    fn dma_domain_map_and_unmap_reject_revoked_domain_cap() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        // Install the domain cap in a root slot so the real revoke path
        // (`test_revoke_cap` takes a raw root slot) applies.
        let domain_id = space
            .dma_domain_create(crate::cnode_h(&*space, root), auth_cptr, 0, 9)
            .unwrap();
        let domain_cptr_in_root = 9u64 << 6;

        let frame_id = create_frame(&mut space, dest, 6);
        let frame_cptr = dest_cptr(6);

        // Sanity: map works through the root-resident cap before revoke.
        space
            .dma_domain_map(
                crate::cnode_h(&*space, root),
                domain_cptr_in_root,
                frame_cptr,
                0x10000,
                0x1000,
                DMA_PERM_READ,
            )
            .expect("map before revoke");

        space
            .test_revoke_cap(root, 9)
            .expect("revoke domain cap");

        let err = space
            .dma_domain_map(
                crate::cnode_h(&*space, root),
                domain_cptr_in_root,
                frame_cptr,
                0x20000,
                0x1000,
                DMA_PERM_READ,
            )
            .expect_err("map through a revoked domain cap");
        assert!(
            matches!(
                err,
                DmaDomainError::CapSpace(_) | DmaDomainError::CdtInvalid
            ),
            "revoked cap must be refused, got {err:?}"
        );
        let err = space
            .dma_domain_unmap(crate::cnode_h(&*space, root), domain_cptr_in_root, 0x10000, 0x1000)
            .expect_err("unmap through a revoked domain cap");
        assert!(
            matches!(
                err,
                DmaDomainError::CapSpace(_) | DmaDomainError::CdtInvalid
            ),
            "revoked cap must be refused, got {err:?}"
        );

        // The object and its mapping are untouched by the refused calls.
        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.mappings.len(), 1);
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
    }
}
