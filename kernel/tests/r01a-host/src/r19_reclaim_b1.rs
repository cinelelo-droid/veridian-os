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
        CapabilitySpace, EnqueueOutcome, PinReason, enqueue_pending_reclaim,
    };
    use crate::cap::untyped::UntypedMemory;
    use crate::dma_domain::DmaDomainLifecycle;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::vm::{self, GmemBackendState, VmBackendState, VmmBackend};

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
        // The queue and the orphan-work signal are kernel-global: flush
        // them so leftover state from a sibling test can never poison
        // this one.
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        vm::reset_vm_authorities();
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
            .retype_into_slot(crate::cnode_h(&*space, root), ut_handle, CapRights::ALL, 3, CapType::Frame, 12, 1)
            .expect("retype frame");
        let frame_id = frame_cap.object_ref;
        space
            .dma_domain_map(
                crate::cnode_h(&*space, root),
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

    fn install_untyped(space: &mut CapabilitySpace, root: u64) -> u64 {
        let ut = UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 16, 4);
        let handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
            )
            .expect("untyped cap");
        handle.id
    }

    fn install_authority(space: &mut CapabilitySpace, root: u64, slot: usize) {
        let authority_ref = vm::register_vm_authority().expect("authority registration");
        space
            .bind_vm_authority_to_cnode_slot(crate::cnode_h(&*space, root), 0, slot, authority_ref)
            .expect("authority mint");
    }

    fn model_vm_create(space: &mut CapabilitySpace, root: u64, auth_cptr: u64, dest_slot: usize) -> u64 {
        space
            .vm_create(
                crate::cnode_h(&*space, root),
                auth_cptr,
                0,
                dest_slot,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("vm create");
        space
            .test_slot_cap(root, dest_slot)
            .expect("vm cap")
            .object_ref
    }

    /// REV-03: a vCPU retained by the revoke's park gate (in-flight) is
    /// generic orphan work — the flag is set and a later drain's sweep
    /// retries it: parked, the same drain frees it. Removing the generic
    /// retry must leave the vCPU slot occupied forever.
    #[test]
    fn parked_vcpu_retained_by_revoke_is_retried_by_drain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        install_authority(&mut space, root, 1);
        let vm_id = model_vm_create(&mut space, root, 1, 2);
        space.vcpu_create(crate::cnode_h(&*space, root), 2, 0, 3).expect("vcpu");
        let vcpu_id = space
            .vm_object(vm_id)
            .expect("vm")
            .vcpu_table[0]
            .expect("table slot");

        // In-flight: the revoke's park gate defers the whole Phase B.
        space
            .vcpu_object_mut(vcpu_id)
            .expect("vcpu")
            .latch
            .lock()
            .run_state = vm::VcpuRunState::Entered { cpu: 0, runner: 0 };

        let (_, retained) = space
            .revoke_cap_in_slot(root, 3)
            .expect("Phase A always succeeds");
        assert!(retained >= 1, "the in-flight vCPU is retained");
        assert!(
            CapabilitySpace::test_orphan_work_pending(),
            "REV-03: the deferred pass raised the orphan-work flag"
        );
        assert!(space.vcpu_object(vcpu_id).is_some());

        // Drain 1: the sweep retries but the vCPU is still in flight —
        // retained, flag stays up.
        space.drain_pending_reclaim_for();
        assert!(
            space.vcpu_object(vcpu_id).is_some(),
            "still in-flight — retained, not detached under the runner"
        );
        assert!(
            CapabilitySpace::test_orphan_work_pending(),
            "retention keeps the flag visible for the next drain"
        );

        // Park it — the next drain's sweep frees it. The flag stays up:
        // the live Vm still pins its (capless) GuestMemory via
        // `GmemOwnedByLiveVm` — legitimate pending work until the Vm dies.
        space
            .vcpu_object_mut(vcpu_id)
            .expect("vcpu")
            .latch
            .lock()
            .run_state = vm::VcpuRunState::Parked;
        let freed = space.drain_pending_reclaim_for();
        assert!(freed >= 1, "the generic retry reclaimed the parked vCPU");
        assert!(space.vcpu_object(vcpu_id).is_none());

        // Unwind the rest of the family: revoking the Vm cap frees the
        // Vm in-pass (its vCPU table is already empty); the gmem orphan
        // then has no owner and the sweep frees it — the flag clears on
        // a full clean revolution.
        let _ = space.revoke_cap_in_slot(root, 2).expect("revoke vm cap");
        assert!(space.vm_object(vm_id).is_none());
        space.drain_pending_reclaim_for();
        assert!(
            !CapabilitySpace::test_orphan_work_pending(),
            "a clean revolution clears the orphan-work flag"
        );
    }

    /// REV-07 (ruling 11): queue occupancy is one entry per registry slot
    /// id — a stale generation and the recycled live generation can never
    /// consume two entries; the stale one is replaced or purged.
    #[test]
    fn stale_and_recycled_generations_cannot_consume_two_queue_slots() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let (d1, g1) = space
            .test_create_dma_domain(root, 2)
            .expect("domain gen-1");
        let h1 = ObjectHandle {
            id: d1,
            generation: g1,
        };
        assert_eq!(
            enqueue_pending_reclaim(h1, PinReason::DomainNotEligible),
            EnqueueOutcome::Queued
        );

        // Recycle the slot: quiesce, drop the cap, sweep frees the object
        // — and the free purges the slot's queue entry (REV-07).
        space.dma_domain_quiesce(crate::cnode_h(&*space, root), 2).expect("quiesce");
        space.test_remove_cap(root, 2);
        let _ = space.orphan_sweep(FULL_SWEEP);
        assert!(space.dma_domain_object(d1).is_none());
        assert_eq!(
            CapabilitySpace::pending_reclaim_len(),
            0,
            "the domain free purged the slot's queue entry"
        );

        let (d2, g2) = space
            .test_create_dma_domain(root, 2)
            .expect("domain gen-2");
        assert_eq!(d2, d1, "the slot was recycled");
        assert_ne!(g2, g1, "the generation advanced");

        // A stale-generation enqueue and the live one share ONE slot.
        assert_eq!(
            enqueue_pending_reclaim(h1, PinReason::DomainNotEligible),
            EnqueueOutcome::Queued
        );
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 1);
        assert_eq!(
            enqueue_pending_reclaim(
                ObjectHandle {
                    id: d2,
                    generation: g2
                },
                PinReason::DomainNotEligible
            ),
            EnqueueOutcome::ReplacedStale,
            "the live generation replaces the stale entry in place"
        );
        assert_eq!(
            CapabilitySpace::pending_reclaim_len(),
            1,
            "never two entries per slot"
        );
        assert_eq!(
            CapabilitySpace::pending_reclaim_entry_gen(d2),
            Some(g2),
            "the queued entry names the live generation"
        );
        assert_eq!(
            enqueue_pending_reclaim(
                ObjectHandle {
                    id: d2,
                    generation: g2
                },
                PinReason::DomainNotEligible
            ),
            EnqueueOutcome::AlreadyQueued
        );
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 1);
    }

    /// REV-09 (ruling 10): a distinct candidate omitted by the bounded
    /// candidate list must surface as retained — the revoke reports
    /// `SYS_ERR_RECLAIM_RETAINED` semantics, never a clean `0`.
    #[test]
    fn omitted_distinct_candidate_returns_reclaim_retained() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let ut_id = install_untyped(&mut space, root);
        let _ep_cap = space
            .retype_into_slot(crate::cnode_h(&*space, root), crate::untyped_h(&*space, ut_id), CapRights::ALL, 2, CapType::Endpoint, 6, 1)
            .expect("retype endpoint");
        let wide = space.test_create_cnode(9).expect("wide CNode");
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::CNode, CapRights::ALL, wide),
            )
            .expect("wide cnode cap");
        for slot in 0..256usize {
            space
                .mint_cap_to_cnode_slot(root, 2, 3, slot, CapRights::ALL, 0)
                .expect("mint child");
        }
        // A distinct domain past the 256-entry bound, inside the subtree.
        let ep = space.test_slot_cap(root, 2).expect("ep cap");
        let (dnode, dgen) = CapabilitySpace::test_derive_cdt_node(ep.cdt_node, ep.cdt_gen)
            .expect("child edge");
        let dhandle = space.test_alloc_dma_domain().expect("alloc domain");
        let mut dcap = Capability::for_object(
            CapType::DmaDomain,
            CapRights::DMA_DOMAIN_FAMILY,
            dhandle,
        );
        dcap.cdt_node = dnode;
        dcap.cdt_gen = dgen;
        space.test_insert_cap(wide, 400, dcap).expect("domain cap");

        let (_, retained) = space
            .revoke_cap_in_slot(root, 2)
            .expect("revoke succeeds");
        assert!(
            retained >= 1,
            "REV-09: the omitted distinct candidate is counted retained"
        );
        assert!(space.dma_domain_object(dhandle.id).is_some());
    }

    /// REV-09: a Phase-B free-helper refusal (backend decline inside
    /// `free_dma_domain`, injected) must surface as retained — the
    /// object stays live and the flag marks the deferred work.
    #[test]
    fn phase_b_backend_refusal_returns_reclaim_retained() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let (domain_id, _gen) = space
            .test_create_dma_domain(root, 2)
            .expect("create domain");
        space.dma_domain_quiesce(crate::cnode_h(&*space, root), 2).expect("quiesce");

        // Inject a one-shot backend refusal at the free step.
        CapabilitySpace::test_set_free_helper_fail(true);
        let (_, retained) = space
            .revoke_cap_in_slot(root, 2)
            .expect("Phase A always succeeds");
        assert!(
            retained >= 1,
            "REV-09: a refused free helper counts retained, never 0"
        );
        assert!(
            space.dma_domain_object(domain_id).is_some(),
            "the refused object survives — a bounded, visible leak"
        );
        assert!(
            CapabilitySpace::test_orphan_work_pending(),
            "the refusal is flagged as orphan work"
        );
    }

    /// REV-09: an internal `reclaim_pass` error after Phase A folds into
    /// `retained += candidates.len()` — the revoke-mode interface never
    /// maps an `Err` to a clean success.
    #[test]
    fn reclaim_pass_err_after_phase_a_never_maps_to_clean_success() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let (domain_id, _gen) = space
            .test_create_dma_domain(root, 2)
            .expect("create domain");
        space.dma_domain_quiesce(crate::cnode_h(&*space, root), 2).expect("quiesce");

        CapabilitySpace::test_set_reclaim_pass_err(true);
        let (_, retained) = space
            .revoke_cap_in_slot(root, 2)
            .expect("the revoke-mode interface is infallible");
        assert!(
            retained >= 1,
            "an internal Phase-B error becomes retained work, not 0"
        );
        assert!(
            CapabilitySpace::test_orphan_work_pending(),
            "the folded error flags orphan work for the next drain"
        );

        // The domain's authority is gone; the drain-side sweep recovers
        // the quiesced orphan and frees it.
        let _ = space.drain_pending_reclaim_for();
        assert!(space.dma_domain_object(domain_id).is_none());
    }

    /// REV-08 (ruling 12): a failed quiesce does not lose the claimed
    /// entry — it returns to the queue with its lifecycle honestly
    /// transitioned (attached device → Quarantined, unconfirmed), and
    /// the next drain retries it.
    #[test]
    fn quiesce_failure_reenqueues_the_entry() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let (domain_id, _gen) = space
            .test_create_dma_domain(root, 2)
            .expect("create domain");
        // An attached device: without an `iommu-program` backend the
        // quiesce is unprovable — fails closed to unconfirmed Quarantined.
        let domain_token = space
            .dma_domain_object(domain_id)
            .expect("domain")
            .broker_token();
        space
            .dma_domain_object_mut(domain_id)
            .expect("domain")
            .attached_devices
            .push(crate::platform::broker::authority::DeviceAttachmentToken::new(
                crate::platform::broker::authority::DeviceAttachmentId::new(7).unwrap(),
                crate::platform::broker::authority::DeviceAttachmentGeneration::new(
                    domain_token.generation().get(),
                )
                .unwrap(),
                crate::platform::broker::authority::DeviceAttachmentGeneration::initial(),
                domain_token,
                crate::platform::broker::authority::DeviceIdentity::new(0, 1).unwrap(),
            ))
            .expect("attach id");

        let _ = space.revoke_cap_in_slot(root, 2).expect("revoke");
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 1);

        // Drain: claim → quiesce fails (UnsupportedBackend) → the entry
        // is NOT dropped — it is re-queued with the quarantine recorded.
        let freed = space.drain_pending_reclaim_for();
        assert_eq!(freed, 0, "a failed quiesce frees nothing");
        assert_eq!(
            CapabilitySpace::pending_reclaim_len(),
            1,
            "REV-08: the claimed entry returns to the queue, never lost"
        );
        assert_eq!(CapabilitySpace::claimed_reclaim_len(), 0);
        let domain = space.dma_domain_object(domain_id).expect("domain survives");
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert!(!domain.containment_confirmed);
        // The pending work is queue-resident (len == 1 above) — the flag
        // is only for work with no other signal, so the drain tail's
        // sweep legitimately saw a clean revolution.
    }

    /// REV-08: a claimed entry is owned by its drainer — a second drain
    /// under `DRAINING` exits immediately and a sweep-side enqueue sees
    /// the claimed generation as already-accounted.
    #[test]
    fn claimed_entry_is_not_reclaimed_by_a_concurrent_drain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, _root) = fresh_space();

        let handle = space.test_alloc_dma_domain().expect("alloc domain");
        // Fabricate "another drainer claimed it" — the entry is in-flight,
        // absent from the queue.
        CapabilitySpace::test_force_claimed(handle);
        assert_eq!(CapabilitySpace::claimed_reclaim_len(), 1);

        // The sweep-side enqueue sees the claimed generation as owned —
        // it must not land a second entry in the queue.
        assert_eq!(
            enqueue_pending_reclaim(handle, PinReason::DomainNotEligible),
            EnqueueOutcome::AlreadyQueued
        );
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 0);

        // A re-entrant drain under the DRAINING guard does nothing — the
        // claimed entry is untouched, never re-claimed.
        CapabilitySpace::test_force_draining(true);
        assert_eq!(space.drain_pending_reclaim_for(), 0);
        assert_eq!(CapabilitySpace::claimed_reclaim_len(), 1);
        CapabilitySpace::test_force_draining(false);
    }

    /// REV-08 structural guard: `kernel_quiesce_dma_domain_unlocked`
    /// receives only the claimed snapshot — the signature has no
    /// `&mut CapabilitySpace`, so the body physically cannot take
    /// `CAP_SPACE`. This source gate pins both halves: the body never
    /// names CAP_SPACE, and the drain runs the quiesce between the two
    /// space-hold steps.
    #[test]
    fn quiesce_body_cannot_touch_cap_space() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/cap/space.rs"
        ))
        .expect("read space.rs");

        let body_at = src
            .find("fn kernel_quiesce_dma_domain_unlocked")
            .expect("unlocked quiesce body");
        // The free fn ends at the first closing brace at column 0.
        let body_end = src[body_at..]
            .find("\n}")
            .map(|i| body_at + i)
            .expect("fn closing brace");
        let body = &src[body_at..body_end];
        assert!(
            !body.contains("CAP_SPACE"),
            "the unlocked quiesce body must not reference CAP_SPACE"
        );
        assert!(
            !body.contains("self."),
            "the body sees only the claim snapshot — no CapabilitySpace"
        );

        // The kernel drain's rhythm: claim under CAP_SPACE → unlocked
        // quiesce → complete under CAP_SPACE.
        let drain_at = src
            .find("pub(crate) fn drain_pending_reclaim()")
            .expect("kernel drain");
        let drain = &src[drain_at..(drain_at + 3000).min(src.len())];
        let claim = drain.find("claim_drain_entry").expect("claim step");
        let quiesce = drain
            .find("kernel_quiesce_dma_domain_unlocked")
            .expect("unlocked quiesce call");
        let complete = drain.find("complete_drain_entry").expect("complete step");
        assert!(
            claim < quiesce && quiesce < complete,
            "drain order: claim → unlocked quiesce → complete"
        );
    }
}
