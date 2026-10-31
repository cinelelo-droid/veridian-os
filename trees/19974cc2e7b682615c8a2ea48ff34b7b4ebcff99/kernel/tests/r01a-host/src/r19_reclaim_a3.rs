//! FASE 19.10 / REV-06 — generation-authoritative reclaim.
//!
//! A reclaim candidate is an `(type, ObjectHandle{id, generation})` — the
//! generation is authoritative on EVERY step: preflights, pin
//! enumeration, reference predicates, and free helpers all gate on
//! `slot_matches_handle`. A stale candidate naming a slot that has since
//! been recycled must be a complete no-op — it can neither refuse a
//! destroy on the recycled occupant's account, nor touch/park/free the
//! occupant.
//!
//! These tests inject exactly that shape: a cap (or swept corpse) naming
//! `(T, i, g)` while slot `i` holds generation `g+1`. Without
//! `slot_matches_handle` the pass/drain/preflight would act on `id = i`
//! and mutate or free the *new* object — these assertions fail under that
//! regression.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::cap::untyped::UntypedMemory;
    use crate::dma_domain::DmaDomainLifecycle;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn setup_usable_ram() {
        unsafe {
            crate::BOOT_INFO = None;
        }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xA0_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        (space, root)
    }

    /// Build a stale cap shape at `root[2]`: create a domain, install its
    /// cap (generation g), free the object out from under it, and realloc —
    /// first-fit reuses the same slot at generation g+1. The cap still
    /// names `(DmaDomain, i, g)` with a live CDT edge; the registry slot
    /// now holds a different instance.
    fn stale_domain_cap(space: &mut CapabilitySpace, root: u64) -> ObjectHandle {
        let (domain_id, generation) = space
            .test_create_dma_domain(root, 2)
            .expect("create domain");
        space.test_free_dma_domain(domain_id);
        let recycled = space.test_alloc_dma_domain().expect("recycled slot");
        assert_eq!(
            recycled.id, domain_id,
            "first-fit must reuse the freed slot for this test"
        );
        assert_eq!(
            recycled.generation,
            generation.wrapping_add(1),
            "recycled slot carries g+1"
        );
        ObjectHandle {
            id: domain_id,
            generation,
        }
    }

    /// REV-06 (free/enqueue side): a stale revoke candidate is a complete
    /// no-op — not retained, not queued, and the drain it might have fed
    /// can never quiesce or free the recycled occupant.
    #[test]
    fn stale_candidate_cannot_preflight_or_free_recycled_slot() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let stale = stale_domain_cap(&mut space, root);

        // The stale handle is generation-dead: not a reference, no pin.
        assert!(!space.object_referenced(CapType::DmaDomain, stale));
        assert_eq!(
            space.reclaim_pins(CapType::DmaDomain, stale),
            None,
            "a stale handle answers no pin question"
        );

        // Phase A still removes the authority unconditionally — but Phase B
        // must treat the candidate as a no-op: zero retained, zero queued.
        let (_, retained) = space
            .revoke_cap_in_slot(root, 2)
            .expect("Phase A is unconditional");
        assert_eq!(retained, 0, "a stale candidate is not a retention");
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 0);

        // The drain must not quiesce or free the new instance.
        assert_eq!(space.drain_pending_reclaim_for(), 0);
        let domain = space
            .dma_domain_object(stale.id)
            .expect("the g+1 instance survives");
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Created);
    }

    /// REV-06 (preflight side): a stale domain candidate inside a
    /// destroyed tree must not refuse the destroy on the recycled
    /// occupant's account, and the free path must not touch the occupant.
    #[test]
    fn stale_destroy_candidate_neither_refuses_nor_frees_recycled_slot() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let stale = stale_domain_cap(&mut space, root);

        // Without the generation gate the destroy preflight would see the
        // g+1 `Created` domain through the stale candidate's bare id and
        // refuse the whole destroy (A-16-5). With it, the destroy succeeds
        // and the occupant is untouched.
        space
            .destroy_cspace(root)
            .expect("a stale candidate must not refuse the destroy");
        let domain = space
            .dma_domain_object(stale.id)
            .expect("the g+1 instance survives destroy");
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Created);
    }

    /// REV-06 (orphan sweep): the sweep captures the slot's live
    /// generation — a second sweep pass over a slot whose object was
    /// freed and recycled mid-sequence never acts on a ghost.
    #[test]
    fn orphan_sweep_uses_the_live_generation() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, _root) = fresh_space();

        // An orphan Created domain (never capped): the sweep pins it and
        // enqueues a *live* handle — drain then quiesces and frees it.
        let handle = space.test_alloc_dma_domain().expect("alloc domain");
        let report = space.orphan_sweep(usize::MAX);
        assert!(report.pinned >= 1);
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 1);

        // Recycle the slot before the drain: free the object directly and
        // realloc. The queued handle is now stale — the drain must drop
        // it without touching the new occupant.
        space.test_free_dma_domain(handle.id);
        let recycled = space.test_alloc_dma_domain().expect("recycled slot");
        assert_eq!(recycled.id, handle.id);
        assert_eq!(recycled.generation, handle.generation + 1);

        assert_eq!(space.drain_pending_reclaim_for(), 0);
        let domain = space
            .dma_domain_object(handle.id)
            .expect("the g+1 instance survives");
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Created);
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 0);
    }
}
