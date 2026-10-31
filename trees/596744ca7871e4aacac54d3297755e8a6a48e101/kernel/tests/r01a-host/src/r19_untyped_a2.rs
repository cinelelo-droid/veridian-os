//! FASE 19.5 / R-19-2 slice 1 — UntypedProvenance and typed PMM::free.
//!
//! Tests that:
//! - PMM-owned untypeds are returned with the exact allocation order.
//! - Foreign (device/firmware) untypeds are never handed to the PMM.
//! - `PMM::free` reports `OrderOutOfRange` instead of silently no-oping.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile, create_root_cspace, destroy_cspace};
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::{PmmError, PMM};

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

    /// R-19-2 §2.1: a SystemManager root exposes MMIO/fallback and
    /// framebuffer untypeds. Destroying the root must not hand those
    /// Foreign ranges to the PMM; only the PMM-owned bootstrap/frame/agent
    /// untypeds are freed.
    #[test]
    fn device_range_untyped_never_returns_to_the_pmm() {
        let _g = TEST_LOCK.lock().unwrap();

        // Provide a framebuffer so `create_root_cspace(SystemManager)` creates
        // a Foreign framebuffer untyped in addition to the MMIO fallback.
        static FAKE_BOOT_INFO: crate::BootInfo = crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: Some(crate::FramebufferInfo {
                address: 0xE000_0000,
                size: 0x4_0000,
            }),
        };
        unsafe {
            crate::BOOT_INFO = Some(&FAKE_BOOT_INFO);
        }

        CDT.lock().init(2048);
        PMM.lock().reset();

        let root_cap = create_root_cspace(RootCspaceProfile::SystemManager)
            .expect("create SystemManager root");
        let root_id = root_cap.object_ref;

        // REV-01: destroy takes the retained root cap — generation-exact.
        destroy_cspace(&root_cap).expect("destroy SystemManager root");

        let log = PMM.lock().take_free_log();

        // No free call may target the IOAPIC fallback or the framebuffer.
        assert!(
            log.iter().all(|(addr, _order, _res)| {
                let a = addr.as_u64();
                a != 0xFEC0_0000 && a != 0xE000_0000
            }),
            "Foreign untyped ranges must not be passed to PMM::free, got log: {:?}",
            log
        );

<<<<<<< HEAD
        // The SystemManager root carries 9 order-10 PMM-owned untypeds:
        // 1 bootstrap + 1 frame + 5 agent-memory slots + 2 loader-image
        // slots (LANE-09, AGENT_IMAGE_UNTYPED_SLOTS = [29, 31]).
=======
        // Every PMM-owned block must be returned: bootstrap + frame +
        // every agent-memory slot. Foreign/MMIO ranges stay excluded.
        let expected_owned = 2 + crate::syscall_abi::AGENT_MEM_UNTYPED_SLOTS.len();
>>>>>>> a3bc514
        let owned_calls: Vec<_> = log
            .iter()
            .filter(|(_addr, order, res)| *order == 10 && res.is_ok())
            .collect();
        assert_eq!(
            owned_calls.len(),
<<<<<<< HEAD
            9,
            "expected 9 PMM-owned untyped frees, got {:?}",
=======
            expected_owned,
            "expected {expected_owned} PMM-owned untyped frees, got {:?}",
>>>>>>> a3bc514
            log
        );

        // The first PMM allocation should have been freed exactly once.
        assert!(
            owned_calls.iter().any(|(addr, order, _res)| {
                addr.as_u64() == 0x20_0000 && *order == 10
            }),
            "bootstrap untyped at 0x20_0000/order 10 should be freed, got {:?}",
            owned_calls
        );

        unsafe {
            crate::BOOT_INFO = None;
        }
    }

    /// R-19-2 §2.3/§2.7(a): `PMM::free` on a PMM-owned untyped must use the
    /// allocation order stored at construction, not a `size_bits - 12`
    /// reconstruction.
    #[test]
    fn pmm_owned_untyped_uses_recorded_order_not_size_bits_guess() {
        let _g = TEST_LOCK.lock().unwrap();

        CDT.lock().init(2048);
        PMM.lock().reset();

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

        // Size suggests order 10 (22 - 12), but provenance records order 5.
        let ut = UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 22, 5);
        let handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
            )
            .expect("untyped cap");

        let report = space.destroy_cspace(root).expect("destroy cspace");

        // The untyped was not pinned: it had no children and was PMM-owned.
        assert_eq!(report.untypeds, 1);
        assert_eq!(report.untypeds_pinned, 0);

        let log = PMM.lock().take_free_log();
        assert_eq!(
            log,
            vec![(PhysAddr::new(0xA0_0000), 5, Ok(()))],
            "PMM::free must receive the recorded order (5), not the size_bits guess (10)"
        );
    }

    /// R-19-2 §2.7(a): `PMM::free` with an order at or above `MAX_ORDER`
    /// must report `OrderOutOfRange` rather than silently ignoring the call.
    #[test]
    fn pmm_free_reports_order_out_of_range_instead_of_silently_ignoring() {
        let _g = TEST_LOCK.lock().unwrap();

        PMM.lock().reset();

        let result = PMM.lock().free(PhysAddr::new(0), 11);
        assert_eq!(
            result,
            Err(PmmError::OrderOutOfRange),
            "order 11 is out of the PMM's representable range"
        );

        // The call is still recorded for test observability.
        let log = PMM.lock().take_free_log();
        assert_eq!(log.len(), 1);
        assert_eq!(log[0].1, 11);
        assert_eq!(log[0].2, Err(PmmError::OrderOutOfRange));
    }
}
