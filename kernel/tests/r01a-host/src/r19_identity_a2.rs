//! FASE 19.4 / R-19-1 — CDT edge identity enforcement.
//!
//! Tests that a revoked cap stays invalid when its node id is reused, that
//! `derive` refuses a recycled parent, and that `destroy_cspace` performs a
//! total foreign-CSpace sweep.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    fn fresh_two_roots() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root_a = space.test_create_cnode(6).expect("root A CNode");
        let root_b = space.test_create_cnode(6).expect("root B CNode");
        space
            .test_insert_cap(
                root_a,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root_a),
            )
            .expect("root A self cap");
        space
            .test_insert_cap(
                root_b,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root_b),
            )
            .expect("root B self cap");
        (space, root_a, root_b)
    }

    /// Derive a cap, install it in `cnode_id`/`slot`, and return the cloned
    /// value as seen in the slot.
    fn install_derived_cap(
        space: &mut CapabilitySpace,
        source: Capability,
        cnode_id: u64,
        slot: usize,
    ) -> Capability {
        let mut child = source
            .mint(CapRights::ALL, 0)
            .expect("mint derived cap");
        let (node, edge_gen) =
            CapabilitySpace::test_derive_cdt_node(source.cdt_node, source.cdt_gen)
                .expect("derive child edge");
        child.cdt_node = node;
        child.cdt_gen = edge_gen;
        space.test_insert_cap(cnode_id, slot, child).expect("insert derived cap");
        space.test_slot_cap(cnode_id, slot).unwrap()
    }

    /// A revoked CDT node id is immediately reused on the next `derive` (LIFO
    /// free list), but the stale generation does not become valid again.
    #[test]
    fn revoked_cap_stays_invalid_after_node_id_is_reused() {
        let _g = TEST_LOCK.lock().unwrap();
        let mut cdt = CDT.lock();

        let (root, _root_gen) = cdt.create_root().expect("create root");
        let (child, child_gen) = cdt.derive(root).expect("derive child");

        cdt.revoke(child);

        let (child2, child2_gen) = cdt.derive(root).expect("derive after revoke");
        assert_eq!(
            child, child2,
            "LIFO free list must reuse the same node id immediately"
        );
        assert_ne!(
            child_gen, child2_gen,
            "reused node id must have a new generation"
        );

        // The stale edge is gone; the fresh edge is valid.
        assert!(!cdt.is_valid_at(child, child_gen));
        assert!(cdt.is_valid_at(child2, child2_gen));
    }

    /// A `derive` from a parent node id that has been freed and then recycled
    /// with a new generation must be refused by the generation-exact parent
    /// check.
    #[test]
    fn derive_from_a_recycled_parent_id_is_refused() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root_a, _root_b) = fresh_two_roots();

        let root_cap = space.test_slot_cap(root_a, 0).unwrap();
        let (child, child_gen) =
            CapabilitySpace::test_derive_cdt_node(root_cap.cdt_node, root_cap.cdt_gen)
                .expect("derive child of root");

        CDT.lock().revoke(child);

        // Recycle the freed parent id as a new node (LIFO).
        let (child2, child2_gen) =
            CapabilitySpace::test_derive_cdt_node(root_cap.cdt_node, root_cap.cdt_gen)
                .expect("re-derive using same node id");
        assert_eq!(child, child2, "node id must be reused");

        // Deriving from the stale (old) parent generation must fail.
        assert!(
            CapabilitySpace::test_derive_cdt_node(child, child_gen).is_err(),
            "derive from a stale parent edge must be refused"
        );

        // Deriving from the fresh parent generation must succeed.
        assert!(
            CapabilitySpace::test_derive_cdt_node(child2, child2_gen).is_ok(),
            "derive from the fresh parent edge must succeed"
        );
    }

    /// F-1 at the edge level: a DmaDomain is delegated into a foreign CSpace,
    /// the source CSpace is destroyed, the delegated cap is swept, and a
    /// freshly created domain in the reused slot is not reachable through the
    /// stale cap.
    #[test]
    fn foreign_cspace_cap_is_inert_after_destroy_cspace() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root_a, root_b) = fresh_two_roots();

        let (domain_id, _domain_gen) = space
            .test_create_dma_domain(root_a, 10)
            .expect("create DmaDomain in A");

        // Make the domain teardown-eligible for the test fixture.
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .lifecycle = crate::dma_domain::DmaDomainLifecycle::Quiesced;

        let source_cap = space.test_slot_cap(root_a, 10).unwrap();

        // Delegate into root B manually (no CNode cap from A -> B, so
        // destroy_cspace(A) does not recurse into B).
        let _delegated = install_derived_cap(&mut space, source_cap, root_b, 5);

        // The delegated cap resolves before the source is destroyed.
        assert!(space.lookup_slot_cap(root_b, 5).is_some());

        let stale_delegated = space.test_slot_cap(root_b, 5).unwrap();

        // Destroy the source CSpace.  The parent DmaDomain edge is revoked,
        // which invalidates the delegated cap in B; the foreign sweep removes
        // it; the object is freed; the report notes an IoPort-style signal.
        let _report = space.destroy_cspace(root_a).expect("destroy CSpace A");

        // B's slot must now be empty.
        assert!(
            space.test_slot_cap(root_b, 5).is_none(),
            "foreign slot must be swept"
        );
        assert!(
            space.dma_domain_object(domain_id).is_none(),
            "DmaDomain must be freed after its last valid cap is gone"
        );

        // Create a new DmaDomain.  The old slot is reused.
        let (new_id, new_gen) = space
            .test_create_dma_domain(root_b, 5)
            .expect("create new DmaDomain in B");
        assert_eq!(
            new_id, domain_id,
            "new domain must reuse the same registry slot"
        );
        assert_ne!(
            new_gen, stale_delegated.object_gen,
            "reused slot must carry a new generation"
        );

        // The stale cap must not name the new instance and its edge is dead.
        assert!(
            !space.test_cap_names_live_object(&stale_delegated),
            "stale cap must not name the new object instance"
        );
        assert!(
            !CapabilitySpace::test_cap_edge_valid(&stale_delegated),
            "stale cap must have a dead edge after source destroy"
        );

        // The new cap resolves normally.
        assert!(space.lookup_slot_cap(root_b, 5).is_some());
    }

    /// The foreign sweep leaves the slot empty and ready for reuse by
    /// `insert_cap_slot`.
    #[test]
    fn destroy_cspace_sweeps_foreign_slots() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root_a, root_b) = fresh_two_roots();

        let notif_id = space
            .test_create_notification(root_a, 10)
            .expect("create Notification in A");
        let source_cap = space.test_slot_cap(root_a, 10).unwrap();
        let _delegated = install_derived_cap(&mut space, source_cap, root_b, 5);

        assert!(space.test_slot_cap(root_b, 5).is_some());
        space.destroy_cspace(root_a).expect("destroy CSpace A");
        assert!(
            space.test_slot_cap(root_b, 5).is_none(),
            "foreign slot must be empty after sweep"
        );

        // Reuse the slot for an unrelated cap.
        space
            .test_insert_cap(
                root_b,
                5,
                Capability::new(CapType::IoPort, CapRights::ALL, 0x1000_0000),
            )
            .expect("insert a new cap into the swept slot");
        assert!(space.test_slot_cap(root_b, 5).is_some());
    }

    /// The foreign sweep removes `IoPort` caps and sets the report flag so
    /// the dispatcher can trigger `recompute_ioport_ranges`.
    #[test]
    fn sweep_removes_ioport_caps_and_signals_recompute() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root_a, root_b) = fresh_two_roots();

        // An IoPort cap covering ports 0..0xFFFF in A, delegated to B.
        space
            .test_insert_cap(
                root_a,
                10,
                Capability::new(CapType::IoPort, CapRights::ALL, 0xFFFF_0000),
            )
            .expect("insert IoPort in A");
        let source_cap = space.test_slot_cap(root_a, 10).unwrap();
        let _delegated = install_derived_cap(&mut space, source_cap, root_b, 5);

        let before = space.ioport_ranges_for_root(root_b);
        // Re-aim (a-sys-corr): ranges are Option<(u16,u16)> — a (0,0)
        // port-0-only grant is a value, not the vacancy sentinel.
        assert!(
            before.iter().any(|&r| r == Some((0, 0xFFFF))),
            "foreign IoPort cap must appear in B's ranges before destroy"
        );

        let report = space.destroy_cspace(root_a).expect("destroy CSpace A");
        assert!(report.removed_ioport, "sweep must signal an IoPort removal");

        let after = space.ioport_ranges_for_root(root_b);
        assert_eq!(
            after,
            [None; 4],
            "foreign IoPort cap must be removed from B's ranges"
        );
    }

    /// Lane 8 (wave1) behavioral regression for F-CL-1
    /// (fix/w25-cap-lifecycle, eb38b88a8): a dead-edge zombie IoPort
    /// cap must grant nothing from `ioport_ranges_for_root` even
    /// while its slot stays occupied. The fix pin
    /// (`r_fix_w25_cap_lifecycle::fix_cl1_ioport_zombie_gate`) asserts
    /// the gate as source literals; this leg drives the real door:
    /// revoke ONLY the source CDT edge (no cspace destroy, no sweep),
    /// so B's delegated slot remains occupied by a zombie whose edge
    /// is dead. Pre-heal, every recompute re-derived the grant from
    /// that slot verbatim.
    #[test]
    fn zombie_ioport_cap_grants_nothing_after_edge_death() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root_a, root_b) = fresh_two_roots();

        space
            .test_insert_cap(
                root_a,
                10,
                Capability::new(CapType::IoPort, CapRights::ALL, 0xFFFF_0000),
            )
            .expect("insert IoPort in A");
        let source_cap = space.test_slot_cap(root_a, 10).unwrap();
        let source_node = source_cap.cdt_node;
        let _delegated = install_derived_cap(&mut space, source_cap, root_b, 5);

        assert!(
            space
                .ioport_ranges_for_root(root_b)
                .iter()
                .any(|&r| r == Some((0, 0xFFFF))),
            "live delegated IoPort must grant its range in B"
        );

        // Kill only the source edge in the CDT. No destroy_cspace and
        // no revoke sweep runs, so B's slot stays occupied: a zombie.
        CDT.lock().revoke(source_node);
        assert!(
            space.test_slot_cap(root_b, 5).is_some(),
            "the zombie slot must remain occupied after edge death"
        );
        assert_eq!(
            space.ioport_ranges_for_root(root_b),
            [None; 4],
            "F-CL-1: a dead-edge zombie IoPort cap must grant nothing"
        );

        // Negative control: a fresh live delegation into B still
        // grants -- the refusal above is edge-scoped, not slot-scoped.
        space
            .test_insert_cap(
                root_a,
                11,
                Capability::new(CapType::IoPort, CapRights::ALL, 0xFFFF_0000),
            )
            .expect("insert second IoPort in A");
        let source2 = space.test_slot_cap(root_a, 11).unwrap();
        let _delegated2 = install_derived_cap(&mut space, source2, root_b, 6);
        assert!(
            space
                .ioport_ranges_for_root(root_b)
                .iter()
                .any(|&r| r == Some((0, 0xFFFF))),
            "a live delegated IoPort must still grant after the zombie leg"
        );
    }
}
