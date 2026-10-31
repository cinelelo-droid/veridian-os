//! R0.6 Phase 18 / A4 — host tests for DMA-domain fault processing,
//! `SYS_DMA_DOMAIN_GETFAULT`, and owner notification.
//!
//! Covered here:
//!   - a single fault transitions the domain to `Quarantined` (default budget).
//!   - `Quiescing` + fault → `Quarantined` (R-16-3).
//!   - the first fault is recorded; subsequent faults increment `fault_count`.
//!   - `get_fault` requires `READ` and returns the first recorded record.
//!   - an optional `Notification` object receives a `word0` (reason) + label
//!     signal and no capability authority.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::{
        DmaDomainError, DmaDomainLifecycle,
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
            .bind_vm_authority_to_cnode_slot(root, 2, auth_slot, authority_ref)
            .expect("authority mint");
        authority_ref
    }

    fn create_dma_domain(
        space: &mut CapabilitySpace,
        root: u64,
        auth_cptr: u64,
        dma_slot: usize,
    ) -> Result<u64, DmaDomainError> {
        space.dma_domain_create(root, auth_cptr, 2, dma_slot)
    }

    #[test]
    fn dma_domain_fault_from_active_quarantines() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();

        space.dma_domain_process_fault(domain_id, 0x1234, 0xabcd0000, 0x56);

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert!(!domain.containment_confirmed);
        assert_eq!(domain.fault_count, 1);
        assert_eq!(domain.fault_log.len(), 1);
        assert_eq!(domain.fault_log[0].reason, 0x1234);
        assert_eq!(domain.fault_log[0].iova, 0xabcd0000);
        assert_eq!(domain.fault_log[0].device_attachment_id, 0x56);
    }

    #[test]
    fn dma_domain_fault_during_quiescing_quarantines() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let dma_cptr = dest_cptr(5);

        // Start quiesce on an empty domain to set Quiescing, then inject a
        // fault before it can complete (R-16-3).
        let domain = space.dma_domain_object_mut(domain_id).unwrap();
        domain.lifecycle = DmaDomainLifecycle::Quiescing;

        space.dma_domain_process_fault(domain_id, 0x9999, 0x11110000, 0x77);

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert!(!domain.containment_confirmed);
        assert_eq!(domain.fault_count, 1);
        assert_eq!(domain.fault_log[0].reason, 0x9999);
    }

    #[test]
    fn dma_domain_fault_count_exceeds_budget_then_quarantines() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();

        // Raise the budget so the domain enters the transient Faulted state
        // on the first fault and is quarantined only on the second.
        let domain = space.dma_domain_object_mut(domain_id).unwrap();
        domain.quarantine_budget = 2;

        space.dma_domain_process_fault(domain_id, 0x0001, 0x1000, 0x1);

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Faulted);
        assert_eq!(domain.fault_count, 1);

        space.dma_domain_process_fault(domain_id, 0x0002, 0x2000, 0x2);

        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert!(!domain.containment_confirmed);
        assert_eq!(domain.fault_count, 2);
        // The log still contains only the first fault.
        assert_eq!(domain.fault_log.len(), 1);
        assert_eq!(domain.fault_log[0].reason, 0x0001);
    }

    #[test]
    fn dma_domain_get_fault_returns_record() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let dma_cptr = dest_cptr(5);

        space.dma_domain_process_fault(domain_id, 0xbeef, 0xcafe0000, 0x42);

        let fault = space
            .dma_domain_get_fault(root, dma_cptr)
            .expect("get_fault succeeds")
            .expect("fault recorded");
        assert_eq!(fault.reason, 0xbeef);
        assert_eq!(fault.iova, 0xcafe0000);
        assert_eq!(fault.device_attachment_id, 0x42);
    }

    #[test]
    fn dma_domain_get_fault_no_fault_returns_none() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let dma_cptr = dest_cptr(5);

        let result = space.dma_domain_get_fault(root, dma_cptr).expect("get_fault ok");
        assert!(result.is_none());
    }

    #[test]
    fn dma_domain_get_fault_requires_read() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let _dma_cptr = dest_cptr(5);

        // Replace the all-rights cap with a WRITE-only one.
        let _ = space.test_remove_cap(dest, 5).unwrap();
        let write_only = Capability::new(CapType::DmaDomain, CapRights::WRITE, domain_id);
        space.test_insert_cap(dest, 5, write_only).unwrap();
        let dma_cptr = dest_cptr(5);

        let err = space
            .dma_domain_get_fault(root, dma_cptr)
            .expect_err("get_fault without READ");
        assert_eq!(err, DmaDomainError::NoAuthority);
    }

    #[test]
    fn dma_domain_fault_notifies_owner() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, dest) = fresh_space();

        install_authority(&mut space, root, 4);
        let auth_cptr = dest_cptr(4);

        let domain_id = create_dma_domain(&mut space, root, auth_cptr, 5).unwrap();
        let notif_id = space.test_create_notification(dest, 6).unwrap();

        // Register the notification object on the domain — R-16-D: the
        // binding is a generation-exact handle minted for this instance.
        space.dma_domain_object_mut(domain_id).unwrap().notification =
            space.test_handle_for(CapType::Notification, notif_id);

        space.dma_domain_process_fault(domain_id, 0xdead, 0xbaad0000, 0x99);

        // The notification word carries word0 = reason (low 32) and a
        // domain/source hint (high 32), with no capability slots.
        let notif = space.notification_mut(notif_id).unwrap();
        let expected = (0xdead & 0xffff_ffff) | ((domain_id & 0xffff_ffff) << 32);
        assert_eq!(notif.word, expected);
    }
}
