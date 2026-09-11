//! FASE 19.12 — REV-01: generation-exact identity at every use point.
//!
//! Retained/stored capabilities (TCB fault_handler, TCB cspace_root,
//! IRQ bindings, IPC snapshot caps) resolve only the exact live instance:
//! `cap_usable` requires the `(type, id, generation)` match AND a live
//! CDT edge inside the use-side `CAP_SPACE` hold. A stale or revoked cap
//! is inert — it resolves nothing, never the recycled occupant of the
//! slot.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::sched::scheduler::{self, ThreadEntry, TestTcb, THREADS};

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn install_threads() {
        for idx in 0..scheduler::MAX_THREADS {
            *THREADS[idx].lock() = Some(ThreadEntry { tcb: TestTcb::new() });
        }
    }

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let foreign = space.test_create_cnode(5).expect("foreign CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        space
            .test_insert_cap(
                foreign,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, foreign),
            )
            .expect("foreign self capability");
        (space, root, foreign)
    }

    /// Mirror of `syscall::helpers::current_cspace_root`'s REV-01
    /// contract against a space instance (the production helper locks
    /// the global CAP_SPACE; the primitive it calls is `cap_usable`).
    fn current_cspace_root(
        space: &CapabilitySpace,
        idx: usize,
    ) -> Result<Capability, &'static str> {
        let root = scheduler::with_tcb_mut(idx, |tcb| tcb.cspace_root.clone())
            .flatten()
            .ok_or("thread has no CSpace root")?;
        if root.cap_type != CapType::CNode {
            return Err("thread CSpace root is not a CNode capability");
        }
        if !space.cap_usable(&root) {
            return Err("thread CSpace root is dead or recycled");
        }
        Ok(root)
    }

    /// REV-01 §4.2: a TCB-retained fault_handler cap must be inert after
    /// its endpoint's slot is freed and recycled. Mutation criterion:
    /// without the use-side generation check the stale cap resolves the
    /// recycled endpoint (delivers to E2).
    #[test]
    fn fault_handler_cap_is_inert_after_endpoint_slot_reuse() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, _foreign) = fresh_space();

        // Endpoint E at registry id 7; a thread retains the cap as its
        // fault handler (the TCB clones the cap — interrupts.rs:520).
        space
            .test_insert_cap(root, 1, Capability::new(CapType::Endpoint, CapRights::ALL, 7))
            .expect("install endpoint E");
        let fault_handler = space.test_slot_cap(root, 1).unwrap();
        let ep_id = fault_handler.object_ref;
        assert_eq!(ep_id, 7);
        assert!(space.cap_usable(&fault_handler), "live handler resolves");

        // Revoke E's last cap — reclaim frees the endpoint.
        let _ = space
            .revoke_cap_in_slot(root, 1)
            .expect("revoke E")
            .0;
        assert!(
            !space.test_endpoint_exists(ep_id),
            "E freed when its last cap dies"
        );

        // A new endpoint recycles the same slot (first-fit, gen bumped).
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::Endpoint, CapRights::ALL, ep_id),
            )
            .expect("install E2 into the recycled slot");
        assert!(
            space.test_endpoint_exists(ep_id),
            "the recycled occupant E2 is live"
        );

        // REV-01: the retained cap names the OLD generation — the fault
        // path resolves NOTHING, never E2.
        assert!(
            !space.cap_usable(&fault_handler),
            "recycled slot: the retained handler cap must be inert"
        );
        // The edge is dead too (revoke killed it) — both halves of the
        // use-side check fire.
        assert!(!CapabilitySpace::test_cap_edge_valid(&fault_handler));

        // A fresh cap naming the new generation resolves normally.
        let e2_cap = space.test_slot_cap(root, 2).unwrap();
        assert!(space.cap_usable(&e2_cap));
        assert_eq!(e2_cap.object_ref, ep_id);
        assert_ne!(e2_cap.object_gen, fault_handler.object_gen);
    }

    /// REV-01: an IPC-resolved frame snapshot (SYS_FRAME_MAP split-lock)
    /// cannot map a recycled slot's replacement frame — the recycled
    /// frame's phys never leaks through the stale cap.
    #[test]
    fn resolved_frame_snapshot_cannot_map_recycled_slot() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, _foreign) = fresh_space();

        let frame_id = space
            .test_create_frame(root, 2)
            .expect("create frame F");
        let snapshot = space.test_slot_cap(root, 2).unwrap();
        let old_phys = space.frame_object(frame_id).unwrap().phys_base();
        assert!(space.cap_usable(&snapshot));

        // The snapshot is detached (SYS_FRAME_MAP holds it across the
        // split-lock window); meanwhile the cap is revoked and F freed.
        let _ = space.revoke_cap_in_slot(root, 2).expect("revoke F").0;
        assert!(space.frame_object(frame_id).is_none(), "F freed");

        // A different frame reuses the slot (first-fit) — a different
        // physical page under the same registry id.
        let new_id = space
            .test_create_frame(root, 3)
            .expect("replacement frame F'");
        assert_eq!(new_id, frame_id, "replacement reuses the freed slot");
        let new_phys = space.frame_object(frame_id).unwrap().phys_base();
        assert_ne!(new_phys, old_phys, "F' maps a different page");

        // Use-side check: the snapshot resolves NOTHING — SYS_FRAME_MAP
        // can never install a mapping for F' through the stale cap.
        assert!(
            !space.cap_usable(&snapshot),
            "stale snapshot must not resolve the recycled frame"
        );

        // The recycled occupant is reachable only through its own live cap.
        let live_cap = space.test_slot_cap(root, 3).unwrap();
        assert!(space.cap_usable(&live_cap));
        assert_eq!(
            space.frame_object(live_cap.object_ref).unwrap().phys_base(),
            new_phys
        );
    }

    /// REV-01: a thread's retained cspace_root must reject a recycled
    /// root — `current_cspace_root` revalidates `object_gen` (+ edge)
    /// inside the CAP_SPACE hold; a recycled root is never walked.
    #[test]
    fn current_cspace_root_rejects_recycled_cnode() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, _foreign) = fresh_space();
        install_threads();

        // Thread 0 carries the root's self-cap as its CSpace root —
        // exactly what TCB.cspace_root stores on the production path.
        let root_cap = space.test_slot_cap(root, 0).unwrap();
        let root_id = root_cap.object_ref;
        scheduler::with_tcb_mut(0, |tcb| tcb.cspace_root = Some(root_cap));
        assert!(
            current_cspace_root(&space, 0).is_ok(),
            "live root resolves"
        );

        // Destroy the space — the stored TCB cap is not a CNode-slot
        // reference, so reclaim frees the root; the slot then recycles.
        let _ = space.destroy_cspace(root).expect("destroy root");
        let recycled = space.test_create_cnode(6).expect("recycled root");
        assert_eq!(recycled, root_id, "the new CNode reuses the root slot");

        // The stored root cap is stale (old generation, dead edge) —
        // the walk can never start.
        let stored = scheduler::with_tcb_mut(0, |tcb| tcb.cspace_root.clone())
            .flatten()
            .unwrap();
        assert!(
            !space.cap_usable(&stored),
            "the retained root names a dead generation"
        );
        assert!(
            matches!(
                current_cspace_root(&space, 0),
                Err("thread CSpace root is dead or recycled")
            ),
            "a recycled root is rejected, never walked"
        );

        // Cleanup: clear the dead stored root.
        scheduler::with_tcb_mut(0, |tcb| tcb.cspace_root = None);
    }
}
