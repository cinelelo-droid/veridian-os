//! FASE 19.4 / R-19-1 — propagation and rejection.
//!
//! Tests that mint/copy/move propagate both generations correctly, that IPC
//! deposit rejects a snapshot that became stale, and that
//! `object_referenced[_valid]` ignore dead caps.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, CDT_NODE_NONE};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile};
    use crate::pci::device::Bdf;
    use crate::virtio::handoff::{register_device, reset_devices};
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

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

    /// A copied cap keeps the same `object_ref`/`object_gen` but takes a
    /// fresh, distinct CDT edge.
    #[test]
    fn mint_and_copy_preserve_object_generation_and_take_a_fresh_edge() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();

        space
            .test_create_notification(root, 10)
            .expect("create notification");
        space
            .test_copy_cap(root, 10, 2, 5)
            .expect("copy notification cap to destination");

        let source = space.test_slot_cap(root, 10).unwrap();
        let copy = space.test_slot_cap(destination, 5).unwrap();

        // Same object identity.
        assert_eq!(source.object_ref, copy.object_ref);
        assert_eq!(source.object_gen, copy.object_gen);

        // Fresh edge: the (cdt_node, cdt_gen) pair differs.  The node id
        // must differ; the generation value may coincide (both new nodes
        // start at generation 1), so the pair — not each field — is the
        // identity.
        assert_ne!(
            (source.cdt_node, source.cdt_gen),
            (copy.cdt_node, copy.cdt_gen)
        );
        assert!(CapabilitySpace::test_cap_edge_valid(&source));
        assert!(CapabilitySpace::test_cap_edge_valid(&copy));

        // Both resolve.
        assert!(space.lookup_slot_cap(root, 10).is_some());
        assert!(space.lookup_slot_cap(destination, 5).is_some());
    }

    /// A moved cap keeps every generation field intact.
    #[test]
    fn move_preserves_both_generations() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _destination) = fresh_space();

        space
            .test_create_notification(root, 10)
            .expect("create notification");
        let before = space.test_slot_cap(root, 10).unwrap();

        space
            .test_move_cap(root, 10, 0, 11)
            .expect("move cap within root CSpace");

        let after = space.test_slot_cap(root, 11).unwrap();
        assert_eq!(before.object_ref, after.object_ref);
        assert_eq!(before.object_gen, after.object_gen);
        assert_eq!(before.cdt_node, after.cdt_node);
        assert_eq!(before.cdt_gen, after.cdt_gen);
        assert!(CapabilitySpace::test_cap_edge_valid(&after));
    }

    /// IPC deposit must reject a snapshot whose underlying object was freed
    /// and the slot reallocated between `resolve_ipc_send_caps` and commit.
    #[test]
    fn ipc_deposit_rejects_a_snapshot_whose_object_was_reallocated() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _destination) = fresh_space();

        let root_cap = space.test_slot_cap(root, 0).expect("root self cap");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        let notif_id = space
            .test_create_notification(root, 10)
            .expect("create notification");

        let caps = space
            .resolve_ipc_send_caps(&root_cap, &[10])
            .expect("resolve IPC send");
        assert!(caps[0].is_some(), "snapshot must contain a cap");
        let snapshot_gen = caps[0].as_ref().unwrap().object_gen;

        // Free the object and reallocate a new one in the same slot, so the
        // snapshot's `object_ref` still matches but its `object_gen` does not.
        space.test_free_notification(notif_id);
        let new_id = space
            .test_create_notification(root, 11)
            .expect("reallocate notification");
        assert_eq!(new_id, notif_id, "reallocation must reuse the same slot");
        let new_gen = space
            .test_slot_cap(root, 11)
            .unwrap()
            .object_gen;
        assert_ne!(
            new_gen, snapshot_gen,
            "reallocated slot must have a new generation"
        );

        // Deposit must fail closed: the source no longer names a live object.
        let result = space.deposit_ipc_caps_transactional(root_handle, &caps, 1, false);
        assert!(result.is_err(), "IPC deposit must reject a freed source object");
    }

    /// IPC deposit must reject a snapshot whose CDT edge was revoked and the
    /// node id was recycled before commit.
    #[test]
    fn ipc_deposit_rejects_a_snapshot_whose_edge_was_revoked_and_recycled() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _destination) = fresh_space();

        let root_cap = space.test_slot_cap(root, 0).expect("root self cap");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        space
            .test_create_notification(root, 10)
            .expect("create notification");

        let caps = space
            .resolve_ipc_send_caps(&root_cap, &[10])
            .expect("resolve IPC send");
        let cap = caps[0].as_ref().unwrap();

        {
            let mut cdt = CDT.lock();
            cdt.revoke(cap.cdt_node);
            // The freed node id is at the head of the LIFO free list.
            // Creating a new root pops it and reuses the same id.
            let _ = cdt.create_root().expect("recycle freed node id");
        }

        // The snapshot now carries a stale (revoked + recycled) edge.
        let result = space.deposit_ipc_caps_transactional(root_handle, &caps, 1, false);
        assert!(
            result.is_err(),
            "IPC deposit must reject a revoked+recycled source edge"
        );
    }

    /// A revoked-but-unswept cap does not count as a reference, for both the
    /// plain and validity-aware predicates.
    #[test]
    fn object_referenced_ignores_dead_caps() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _destination) = fresh_space();

        let (domain_id, _gen) = space
            .test_create_dma_domain(root, 10)
            .expect("create DmaDomain");

        let cap = space.test_slot_cap(root, 10).unwrap();
        let domain_handle = space
            .test_handle_for(CapType::DmaDomain, domain_id)
            .expect("live domain handle");
        assert!(space.object_referenced_valid(CapType::DmaDomain, domain_handle));

        // Revoke the edge, but leave the cap in the slot (no sweep).
        CDT.lock().revoke(cap.cdt_node);

        // Both predicates must ignore the dead cap.
        assert!(
            !space.object_referenced(CapType::DmaDomain, domain_handle),
            "object_referenced must ignore a dead cap"
        );
        assert!(
            !space.object_referenced_valid(CapType::DmaDomain, domain_handle),
            "object_referenced_valid must ignore a dead cap"
        );
    }

    /// REV-10 (19.12): the broker handoff installs the VirtioDevice cap
    /// through the `insert_cap_slot` funnel — a live CDT root edge — so
    /// the installed cap participates in Phase-A revoke. The old edge-
    /// less `cnode.insert` produced a cap that resolved but was immune
    /// to revocation.
    #[test]
    fn virtio_handoff_cap_has_live_cdt_edge_and_is_revocable() {
        let _g = TEST_LOCK.lock().unwrap();
        reset_devices();
        // R0.8 §1.3: the bind is now claim-equivalent — it records
        // ownership + a cap binding in the global claim tables; reset
        // them so the residue cannot leak into other tests.
        crate::platform::ownership::reset_ownership();
        let (mut space, root, _destination) = fresh_space();
        // 24.8a F-6: the bind carries the §2.4 SystemManager gate.
        space
            .register_root_profile(
                crate::cnode_h(&*space, root),
                RootCspaceProfile::SystemManager,
            )
            .expect("caller root registers SystemManager");

        let handle = register_device(
            create_mock_device(),
            create_mock_authority(),
            create_broker_mmio_grant(),
            Bdf {
                segment: 0,
                bus: 0,
                device: 4,
                function: 0,
            },
        )
        .expect("device registration");

        // The production bind path (compiled for tests): mint through the
        // handoff table, install through insert_cap_slot.
        space
            .bind_virtio_to_cnode_slot(
                crate::cnode_h(&*space, root),
                0,
                4,
                handle,
                CapRights::RW | CapRights::REVOKE,
            )
            .expect("bind virtio cap");

        let cap = space.test_slot_cap(root, 4).expect("installed cap");
        assert_eq!(cap.cap_type, CapType::VirtioDevice);
        assert_eq!(cap.object_ref, handle);
        assert_ne!(
            cap.cdt_node, CDT_NODE_NONE,
            "REV-10: the installed cap carries a real CDT root edge"
        );
        assert!(
            CDT.lock().is_valid_at(cap.cdt_node, cap.cdt_gen),
            "the stamped edge is live"
        );

        // Phase-A revoke can remove it — the edge exists to be revoked.
        let _ = space
            .revoke_cap_in_slot(root, 4)
            .expect("revoke virtio cap")
            .0;
        assert!(
            space.test_slot_cap(root, 4).is_none(),
            "the handoff cap is revocable through the CDT"
        );
        reset_devices();
        crate::platform::ownership::reset_ownership();
    }
}
