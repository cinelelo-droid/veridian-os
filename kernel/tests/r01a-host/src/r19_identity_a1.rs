//! FASE 19.4 / R-19-1 — registry-slot identity enforcement.
//!
//! Tests that `(table, object_ref, object_gen)` is the registry identity,
//! that a stale cap does not resolve after its slot is reused, and that
//! non-registry types carry `GEN_NONE`.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, GEN_NONE};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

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

    /// F-1 at the object level: a DmaDomain slot is reused after the first
    /// object is freed.  The stale cap and its delegated copy must fail to
    /// resolve; the new object with the same `object_ref` but a different
    /// `object_gen` must resolve normally.
    #[test]
    fn stale_cap_does_not_resolve_after_slot_reuse() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, destination) = fresh_space();

        let (domain_id, _domain_gen) = space
            .test_create_dma_domain(root, 10)
            .expect("create first DmaDomain");

        // Delegate a copy into the foreign CNode.
        space
            .test_copy_cap(root, 10, 2, 5)
            .expect("delegate DmaDomain cap");

        let stale_root_cap = space.test_slot_cap(root, 10).unwrap();
        let stale_foreign_cap = space.test_slot_cap(destination, 5).unwrap();
        assert_eq!(stale_root_cap.object_ref, domain_id);

        // Free the object while leaving the caps in place. The slot is now
        // empty but the generation in the slot header is the old one.
        space.test_free_dma_domain(domain_id);

        // Allocate a new DmaDomain.  The first-fit allocator must land on
        // the same `object_ref` so the test proves slot reuse happened.
        let new_handle = space
            .test_alloc_dma_domain()
            .expect("allocate second DmaDomain");
        assert_eq!(
            new_handle.id, domain_id,
            "first-fit reuse must return the same object_ref"
        );
        assert_ne!(
            new_handle.generation, stale_root_cap.object_gen,
            "reused slot must have a different generation"
        );

        // Install the new cap at a *different* slot so the stale slot stays
        // occupied by the corpse.
        space
            .test_insert_cap(
                root,
                11,
                Capability::for_object(
                    CapType::DmaDomain,
                    CapRights::DMA_DOMAIN_FAMILY,
                    new_handle,
                ),
            )
            .expect("insert new DmaDomain cap");

        // The stale caps must resolve as absent (fail-closed).
        assert!(
            space.lookup_slot_cap(root, 10).is_none(),
            "stale root cap must not resolve after slot reuse"
        );
        assert!(
            space.lookup_slot_cap(destination, 5).is_none(),
            "stale delegated cap must not resolve after slot reuse"
        );

        // The fresh cap must resolve.
        assert!(
            space.lookup_slot_cap(root, 11).is_some(),
            "new DmaDomain cap must resolve"
        );

        // The stale capability object itself must not name the live new
        // instance, even though the `object_ref` matches.
        assert!(
            !space.test_cap_names_live_object(&stale_root_cap),
            "stale cap must not name the new object instance"
        );
    }

    #[test]
    fn generation_is_stable_while_the_object_lives() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _destination) = fresh_space();

        let (domain_id, _gen) = space
            .test_create_dma_domain(root, 10)
            .expect("create DmaDomain");

        let cap1 = space.lookup_slot_cap(root, 10).unwrap();
        let cap2 = space.lookup_slot_cap(root, 10).unwrap();

        assert_eq!(cap1.object_ref, domain_id);
        assert_eq!(cap1.object_ref, cap2.object_ref);
        assert_eq!(cap1.object_gen, cap2.object_gen);
    }

    #[test]
    fn generation_advances_on_every_allocation_of_a_slot() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, _root, _destination) = fresh_space();

        let h1 = space.test_alloc_dma_domain().expect("first alloc");
        space.test_free_dma_domain(h1.id);
        let h2 = space.test_alloc_dma_domain().expect("second alloc");

        assert_eq!(h1.id, h2.id, "first-fit must reuse the same slot");
        assert!(
            h2.generation > h1.generation,
            "generation must advance on slot reuse"
        );
    }

    /// A slot whose generation is `u32::MAX - 1` reaches the retire boundary
    /// on the next allocation and is skipped by subsequent allocations.
    #[test]
    fn slot_retires_instead_of_wrapping() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, _root, _destination) = fresh_space();

        space.test_set_dma_domain_generation(1, u32::MAX - 1);

        let h1 = space.test_alloc_dma_domain().expect("alloc at boundary");
        assert_eq!(h1.id, 1);
        assert_eq!(h1.generation, u32::MAX, "slot must land on u32::MAX");

        space.test_free_dma_domain(1);

        let h2 = space
            .test_alloc_dma_domain()
            .expect("next alloc must skip retired slot");
        assert_eq!(h2.id, 2, "retired slot must not be reused");
    }

    /// Non-registry cap types must carry `object_gen == GEN_NONE`. A forged
    /// non-zero `object_gen` on an `IoPort` cap must fail to resolve.
    #[test]
    fn non_registry_cap_types_carry_gen_none() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root, _destination) = fresh_space();

        // IoPort, Interrupt, Policy and VirtioDevice are non-registry.
        space
            .test_insert_cap(
                root,
                10,
                Capability::new(CapType::IoPort, CapRights::ALL, 0xFFFF_0000),
            )
            .expect("insert IoPort");
        space
            .test_insert_cap(
                root,
                11,
                Capability::new(CapType::Interrupt, CapRights::ALL, 0),
            )
            .expect("insert Interrupt");
        space
            .test_insert_cap(
                root,
                12,
                Capability::new(CapType::Policy, CapRights::ALL, 0x42),
            )
            .expect("insert Policy");
        space
            .test_insert_cap(
                root,
                13,
                Capability::new(CapType::VirtioDevice, CapRights::ALL, 0xC0DE),
            )
            .expect("insert VirtioDevice");

        for slot in 10..=13 {
            let cap = space.lookup_slot_cap(root, slot).expect("non-registry cap resolves");
            assert_eq!(cap.object_gen, GEN_NONE, "non-registry cap must carry GEN_NONE");
        }

        // Forge a non-zero object_gen on an IoPort cap and prove it is
        // rejected by the resolution predicate.
        let mut forged = Capability::new(CapType::IoPort, CapRights::ALL, 0xA000_0000);
        forged.object_gen = 1;
        space.test_insert_cap(root, 15, forged).expect("insert forged IoPort");
        assert!(
            space.lookup_slot_cap(root, 15).is_none(),
            "non-registry cap with forged object_gen must not resolve"
        );
    }
}
