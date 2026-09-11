//! FASE 19.9 / R-19-3 tail — `PENDING_RECLAIM` + the opportunistic drain
//! + `SYS_ERR_RECLAIM_RETAINED` (A-19-5).
//!
//! §3.12 honesty note: the deferred-quiesce and drain-point *behaviour* is
//! not host-testable in any meaningful sense — the §3.2 re-point/flush/
//! bounded-poll sequence is hardware and stays `iommu-program`-gated. What
//! these tests cover is the queue bookkeeping (enqueue-once, generation-
//! stale drop, capacity), the drain's software-model lifecycle transition,
//! the drain guard, and the retained→freed conversion on the host model.
//! No hardware claim is made.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        CapabilitySpace, PinReason, enqueue_pending_reclaim,
    };
    use crate::cap::untyped::UntypedMemory;
    use crate::dma_domain::DmaDomainLifecycle;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    const FULL_SWEEP: usize = usize::MAX;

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
        // The queue is kernel-global: flush it so a leftover entry from a
        // sibling test can never poison this one.
        CapabilitySpace::test_clear_pending_reclaim();
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 0);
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

    /// A revoked non-`Quiesced` domain is retained AND queued exactly once
    /// — a later sweep hit dedups by handle (§3.11/7).
    #[test]
    fn retained_domain_is_enqueued_exactly_once() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let (domain_id, _gen) = space
            .test_create_dma_domain(root, 2)
            .expect("create domain");
        // Created — not teardown-eligible.
        let (_, retained) = space
            .revoke_cap_in_slot(root, 2)
            .expect("Phase A always succeeds");
        assert!(retained >= 1, "non-quiesced domain is retained");
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 1);

        // The orphan sweep finds the same pinned domain and re-enqueues —
        // dedup by handle keeps the queue at one entry.
        let report = space.orphan_sweep(FULL_SWEEP);
        assert!(report.pinned >= 1);
        assert_eq!(
            CapabilitySpace::pending_reclaim_len(),
            1,
            "dedup by ObjectHandle — one slot per domain"
        );
        assert!(space.dma_domain_object(domain_id).is_some());
    }

    /// §3.11/7: a queued handle whose generation no longer matches the
    /// slot is dropped on drain — the live object it once named (or its
    /// recycled successor) is untouched.
    #[test]
    fn stale_generation_entry_is_dropped_on_drain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, _root) = fresh_space();

        let handle = space.test_alloc_dma_domain().expect("alloc domain");
        // Fabricate the stale entry: same slot id, wrong generation.
        enqueue_pending_reclaim(
            ObjectHandle {
                id: handle.id,
                generation: handle.generation.wrapping_add(1),
            },
            PinReason::DomainNotEligible,
        );
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 1);

        space.drain_pending_reclaim_for();
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 0);
        assert!(
            space.dma_domain_object(handle.id).is_some(),
            "stale entry dropped; the live domain is untouched"
        );
    }

    /// Capacity is `MAX_DMA_DOMAINS` by construction — one slot per
    /// domain; re-queueing a queued handle is a no-op.
    #[test]
    fn pending_reclaim_queue_is_bounded_and_dedups() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, _root) = fresh_space();

        let mut first: Option<ObjectHandle> = None;
        for _ in 0..crate::dma_domain::MAX_DMA_DOMAINS {
            let handle = space.test_alloc_dma_domain().expect("alloc domain");
            if first.is_none() {
                first = Some(handle);
            }
            enqueue_pending_reclaim(handle, PinReason::DomainNotEligible);
        }
        assert_eq!(
            CapabilitySpace::pending_reclaim_len(),
            crate::dma_domain::MAX_DMA_DOMAINS,
            "16 = MAX_DMA_DOMAINS, one slot per domain"
        );
        enqueue_pending_reclaim(first.expect("first"), PinReason::DomainNotEligible);
        assert_eq!(
            CapabilitySpace::pending_reclaim_len(),
            crate::dma_domain::MAX_DMA_DOMAINS
        );
    }

    /// The drain runs the §3.2 software-model sequence — lifecycle to
    /// `Quiesced` via the existing quiesce path — then frees under a fresh
    /// hold. A `Created`/`Active` domain with no attached devices resolves
    /// entirely on the software side.
    #[test]
    fn drain_converts_retained_into_freed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let (domain_id, _gen) = space
            .test_create_dma_domain(root, 2)
            .expect("create domain");
        let (_, retained) = space.revoke_cap_in_slot(root, 2).expect("revoke");
        assert!(retained >= 1);
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 1);
        assert!(space.dma_domain_object(domain_id).is_some());

        let freed = space.drain_pending_reclaim_for();
        assert_eq!(freed, 1, "retained → quiesced → freed");
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 0);
        assert!(space.dma_domain_object(domain_id).is_none());
    }

    /// A-19-5: Phase B retention surfaces as `SYS_ERR_RECLAIM_RETAINED`
    /// (`u64::MAX - 9`) on `SYS_CNODE_REVOKE` — success-with-information,
    /// the authority is gone either way. The constant is pinned in both
    /// ABI twins (the name-set drift gate covers it); the dispatch mapping
    /// is gated by a source scan.
    #[test]
    fn revoke_reports_retained_as_reclaim_retained() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let (_domain_id, _gen) = space
            .test_create_dma_domain(root, 2)
            .expect("create domain");
        let (_, retained) = space.revoke_cap_in_slot(root, 2).expect("revoke");
        assert!(retained >= 1, "Phase B retained the non-quiesced domain");

        assert_eq!(
            crate::syscall::abi::SYS_ERR_RECLAIM_RETAINED,
            u64::MAX - 9
        );

        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/syscall/mod.rs"
        ))
        .expect("read syscall/mod.rs");
        // SYS_CNODE_REVOKE: drain precedes the revoke, and retained>0 maps
        // to the pinned code.
        let arm = src.find("SYS_CNODE_REVOKE =>").expect("revoke arm");
        let window = &src[arm..(arm + 3000).min(src.len())];
        let drain = window.find("drain_pending_reclaim").expect("drain call");
        let revoke = window.find("revoke_cap_in_slot").expect("revoke call");
        let code = window
            .find("SYS_ERR_RECLAIM_RETAINED")
            .expect("retained code");
        assert!(
            drain < revoke && revoke < code,
            "revoke arm order: drain → revoke → retained-code"
        );
        // SYS_PROCESS_EXIT: the drain sits at the top, before destroy.
        let exit_arm = src.find("SYS_PROCESS_EXIT =>").expect("exit arm");
        let exit_window = &src[exit_arm..(exit_arm + 4500).min(src.len())];
        let exit_drain = exit_window
            .find("drain_pending_reclaim")
            .expect("drain at exit top");
        let destroy = exit_window.find("destroy_cspace").expect("destroy call");
        assert!(exit_drain < destroy, "exit arm order: drain → destroy");
    }

    /// §3.11/5: `DRAINING` makes a re-entrant drain a no-op — the queue is
    /// untouched and the next real drain completes normally.
    #[test]
    fn drain_is_idempotent_under_the_guard() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let (domain_id, _gen) = space
            .test_create_dma_domain(root, 2)
            .expect("create domain");
        let _ = space.revoke_cap_in_slot(root, 2).expect("revoke");
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 1);

        // Simulate an in-flight drain: a nested drain must observe the
        // guard and do nothing.
        CapabilitySpace::test_force_draining(true);
        assert_eq!(space.drain_pending_reclaim_for(), 0);
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 1);
        assert!(space.dma_domain_object(domain_id).is_some());

        CapabilitySpace::test_force_draining(false);
        assert_eq!(space.drain_pending_reclaim_for(), 1);
        assert!(space.dma_domain_object(domain_id).is_none());
    }

    /// §3.11/4: the full unwind chain — a retained domain, its last mapped
    /// frame (pinned by `dma_ref_count`), and the untyped pinned by the
    /// frame. The drain quiesces and frees the domain (releasing the DMA
    /// reference); the sweep then collects frame, then untyped — progress
    /// per pass, not convergence in one.
    #[test]
    fn retained_chain_unwinds_across_drain_and_sweep_passes() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let ut = UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 16, 4);
        let ut_handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle),
            )
            .expect("untyped cap");
        let (domain_id, _gen) = space
            .test_create_dma_domain(root, 2)
            .expect("create domain");
        let frame_cap = space
            .retype_into_slot(root, ut_handle.id, CapRights::ALL, 3, CapType::Frame, 12, 1)
            .expect("retype frame");
        let frame_id = frame_cap.object_ref;
        space
            .dma_domain_map(
                root,
                2,
                3,
                0x2_0000,
                0x1000,
                crate::dma_domain::DMA_PERM_READ,
            )
            .expect("map frame into domain");

        // Revoke the domain cap: retained (Active, not quiesced) + queued.
        let (_, retained) = space.revoke_cap_in_slot(root, 2).expect("revoke domain");
        assert!(retained >= 1);
        // Orphan the untyped and the frame: the frame is pinned by
        // dma_ref_count, the untyped by its live child object — neither
        // can go yet.
        space.test_remove_cap(root, 1);
        space.test_remove_cap(root, 3);

        // Drain: quiesce → free → unmaps the range → dma_ref_count drops.
        assert_eq!(space.drain_pending_reclaim_for(), 1);
        assert!(space.dma_domain_object(domain_id).is_none());

        // Sweep pass 1: the untyped is visited before the frame in the flat
        // order and is still pinned at that point; the frame frees.
        let r1 = space.orphan_sweep(FULL_SWEEP);
        assert!(r1.freed >= 1);
        assert!(space.frame_object(frame_id).is_none(), "frame unpins after drain");
        assert!(
            space.untyped_object(ut_handle.id).is_some(),
            "untyped still pinned until the next pass"
        );

        // Sweep pass 2: the child is gone — the parent frees.
        let r2 = space.orphan_sweep(FULL_SWEEP);
        assert!(r2.freed >= 1);
        assert!(space.untyped_object(ut_handle.id).is_none());
    }
}
