//! FASE 21.2 / R-21-2 — host-side concurrency evidence for
//! `docs/ring0/R0_10_CONCURRENCY_CONTRACT.md` (ratified in step 21.1).
//!
//! Contract §6 rows covered here: L-ORD-1..3, L-ORD-5..8, XCPU-3..6,
//! LIFE-3 (record-table half), PI-1's fallback discipline. `cap::space`,
//! `cap::cdt`, `cap::cnode` are REAL production code via `#[path]`; the
//! `mm::vmm` and `sched::scheduler` mirrors now include a model
//! `PAGE_TABLE_EDIT_LOCK` matching the production F-20-3 serialization.
//!
//! The order monitor (`crate::order_monitor`) records every
//! held→acquired edge on armed threads and flags any *blocking* edge
//! whose ranks violate the §3.1 partial order. Try-acquisitions are
//! recorded but never violate — a failed try returns, it never waits.
//!
//! Software-model evidence only — no hardware claim. Real multi-AP
//! contention on the order as a whole stays KVM-gated under the standing
//! I.3B HOLD (row XCPU-7, class d).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{self, CapabilitySpace, DepositCommitError, EnqueueOutcome, PinReason};
    use crate::mm::address::{PhysAddr, VirtAddr};
    use crate::mm::pmm::PMM;
    use crate::mm::vmm::{self, EditOp, PageTableManager, VSpaceRegistration};
    use crate::order_monitor as om;
    use crate::sched::scheduler::{self, TestTcb, ThreadEntry};
    use crate::sched::tcb::ThreadState;
    use crate::Mutex;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::Barrier;
    use std::time::Duration;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    // ── §3.1 rank table — outermost → leafward ───────────────────────
    const RANK_CAP_SPACE: u32 = 10;
    const RANK_CORE_QUEUES: u32 = 30;
    const RANK_EDIT: u32 = 40;
    const RANK_CREATED: u32 = 45;
    const RANK_THREADS: u32 = 50;
    const RANK_TRANSLATIONS: u32 = 55;
    const RANK_PENDING_RECLAIM: u32 = 60;
    const RANK_PMM: u32 = 65;
    const RANK_LEAF: u32 = 70; // CDT, CLAIMED, DESTROYED, other sinks
    /// E60: `CDT → CNODE_POOL` — cnode scans run under the CDT guard, so
    /// the pool sits one tier leafward of CDT (nothing is ever acquired
    /// under it).
    const RANK_CNODE_POOL: u32 = 80;

    /// Model stand-in for `CORE_QUEUES[victim]` in the steal-scan test —
    /// registered at the run-queue rank so a monitored steal mirrors the
    /// `CORE_QUEUES → THREADS` edge E18.
    static STEAL_VICTIM_Q: Mutex<VecDeque<usize>> = Mutex::new(VecDeque::new());
    /// Model `is_migrating` flags — the F-20-1 revalidation bit the steal
    /// scan must re-check under the candidate's THREADS guard.
    static STEAL_MIGRATING: [AtomicBool; 8] = [const { AtomicBool::new(false) }; 8];

    fn register_declared_order() {
        om::register("CAP_SPACE", space::CAP_SPACE.monitor_key(), RANK_CAP_SPACE);
        om::register("CDT", CDT.monitor_key(), RANK_LEAF);
        om::register(
            "CNODE_POOL",
            crate::cap::cnode::test_cnode_pool_monitor_key(),
            RANK_CNODE_POOL,
        );
        let (pend, claimed) = CapabilitySpace::test_reclaim_monitor_keys();
        om::register("PENDING_RECLAIM", pend, RANK_PENDING_RECLAIM);
        om::register("CLAIMED_RECLAIM", claimed, RANK_LEAF);
        om::register(
            "PAGE_TABLE_EDIT_LOCK",
            vmm::PAGE_TABLE_EDIT_LOCK.monitor_key(),
            RANK_EDIT,
        );
        om::register(
            "CREATED_VSPACES",
            vmm::CREATED_VSPACES.monitor_key(),
            RANK_CREATED,
        );
        om::register(
            "DESTROYED_VSPACES",
            vmm::DESTROYED_VSPACES.monitor_key(),
            RANK_LEAF,
        );
        om::register(
            "TRANSLATIONS",
            vmm::TRANSLATIONS.monitor_key(),
            RANK_TRANSLATIONS,
        );
        // A-D1-2 (w3-sharedframe-2mib): the huge-leaf table is only
        // ever acquired after TRANSLATIONS in any nested walk — it
        // sits one rank above it.
        om::register(
            "HUGE_TRANSLATIONS",
            vmm::HUGE_TRANSLATIONS.monitor_key(),
            RANK_TRANSLATIONS + 1,
        );
        om::register("EDIT_EVENTS", vmm::EDIT_EVENTS.monitor_key(), RANK_LEAF);
        om::register("PMM", PMM.monitor_key(), RANK_PMM);
        for i in 0..scheduler::MAX_THREADS {
            om::register(
                Box::leak(format!("THREADS[{i}]").into_boxed_str()),
                scheduler::THREADS[i].monitor_key(),
                RANK_THREADS,
            );
        }
        om::register(
            "CURRENT_THREAD_IDX",
            scheduler::CURRENT_THREAD_IDX.monitor_key(),
            RANK_LEAF,
        );
        om::register(
            "PENDING_EXIT_VSPACES",
            scheduler::PENDING_EXIT_VSPACES.monitor_key(),
            RANK_LEAF,
        );
        om::register(
            "DELETE_THREAD_VSPACE_CLASS",
            scheduler::DELETE_THREAD_VSPACE_CLASS.monitor_key(),
            RANK_LEAF,
        );
        om::register(
            "STEAL_VICTIM_Q",
            STEAL_VICTIM_Q.monitor_key(),
            RANK_CORE_QUEUES,
        );
    }

    /// One usable-RAM region so the sweep's `is_address_in_usable_ram`
    /// classification is deterministic (same shape as r19 fixtures).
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

    /// Shared-global reset, same shape as the phase-19/20 fixtures.
    fn reset_shared_state() {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        scheduler::reset_pending_exits();
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        vmm::reset_vspaces();
        vmm::SHOOTDOWN_WEDGED.store(false, Ordering::Relaxed);
        scheduler::DELETE_THREAD_VSPACE_CLASS.lock().clear();
        for slot in scheduler::THREADS.iter() {
            *slot.lock() = None;
        }
        for flag in STEAL_MIGRATING.iter() {
            flag.store(false, Ordering::Relaxed);
        }
        STEAL_VICTIM_Q.lock().clear();
        om::reset();
    }

    /// Assert the armed run produced zero order violations and print the
    /// observed edge set into the test log for the sidecar.
    fn assert_clean(context: &str) -> Vec<String> {
        let violations = om::violations();
        assert!(violations.is_empty(), "{context}: order violations {violations:?}");
        om::observed()
    }

    /// Extract a top-level function body: from `fn NAME` to the first
    /// line that is exactly `}` — these files keep top-level fns at
    /// column 0.
    fn fn_body<'a>(src: &'a str, name: &str) -> &'a str {
        let start = src.find(name).unwrap_or_else(|| panic!("{name} not found"));
        let rest = &src[start..];
        let end = rest
            .find("\n}\n")
            .map(|i| i + 3)
            .or_else(|| rest.rfind('}').map(|i| i + 1))
            .expect("fn end");
        &rest[..end]
    }

    // ────────────────────────────────────────────────────────────────
    // L-ORD-1 — monitor self-test: reversed direction must flag, the
    // declared direction must stay clean.
    // ────────────────────────────────────────────────────────────────
    #[test]
    fn l_ord_1_monitor_flags_reversed_order() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_shared_state();
        register_declared_order();

        om::arm();
        {
            let _cdt = CDT.lock();
            let _space = space::CAP_SPACE.lock();
        }
        om::disarm();
        assert_eq!(
            om::violations(),
            vec!["CDT -> CAP_SPACE".to_string()],
            "reversed leaf->outermost acquisition must be flagged"
        );

        om::reset();
        om::arm();
        {
            let _space = space::CAP_SPACE.lock();
            let _cdt = CDT.lock();
        }
        om::disarm();
        assert!(
            om::violations().is_empty(),
            "declared CAP_SPACE -> CDT direction must not flag"
        );
    }

    // ────────────────────────────────────────────────────────────────
    // L-ORD-1/2/7 + XCPU-5/LIFE-4 — real production paths under the
    // monitor: use-side cap gate (E1), reclaim enqueue dedup (E32),
    // claim under CAP_SPACE (E10), re-enqueue in-hold (E9), deposit
    // path CAP_SPACE→THREADS (E2) and THREADS→CDT (E22).
    // ────────────────────────────────────────────────────────────────
    #[test]
    fn l_ord_1_declared_order_holds_across_real_paths() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_shared_state();
        register_declared_order();

        // Fixture inside the GLOBAL CAP_SPACE (the static the production
        // free fns lock): root CNode with a minted self-cap, a minted
        // endpoint cap, a reclaimable DmaDomain, and a retained one.
        let (root_cap, root_h, ep_cap, free_handle, retain_handle, root) = {
            let mut s = space::CAP_SPACE.lock();
            let root = s.test_create_cnode(6).expect("root cnode");
            let root_h = s.test_handle_for(CapType::CNode, root).expect("root handle");
            s.test_insert_cap(root, 0, Capability::new(CapType::CNode, CapRights::ALL, root))
                .expect("self cap");
            s.test_create_endpoint(root, 1).expect("endpoint");
            // Minted caps carry real CDT edges -> the use-side liveness
            // funnel and the deposit revalidation both take CDT.
            let root_cap = s.test_slot_cap(root, 0).expect("root slot cap");
            let ep_cap = s.test_slot_cap(root, 1).expect("endpoint slot cap");
            let free_h = s.test_alloc_dma_domain().expect("free domain");
            let retain_h = s.test_alloc_dma_domain().expect("retain domain");
            s.dma_domain_object_mut(retain_h.id)
                .expect("retain domain obj")
                .lifecycle = crate::dma_domain::DmaDomainLifecycle::Quarantined;
            // containment_confirmed stays false -> claim refuses it
            // (A-16-5: unconfirmed quarantine is retained, never freed).
            (root_cap, root_h, ep_cap, free_h, retain_h, root)
        };

        om::arm();

        // E1: CAP_SPACE -> CDT through the use-side edge revalidation.
        let _ = space::cap_still_live(&root_cap);

        // E32: PENDING_RECLAIM -> CLAIMED_RECLAIM inside the enqueue
        // dedup check (the claimed-set scan runs under the queue hold).
        assert_eq!(
            space::enqueue_pending_reclaim(free_handle, PinReason::DomainNotEligible),
            EnqueueOutcome::Queued
        );
        assert_eq!(
            space::enqueue_pending_reclaim(retain_handle, PinReason::DomainNotEligible),
            EnqueueOutcome::Queued
        );

        // E2/E9/E10 + XCPU-5 + LIFE-4: kernel drain wrapper — claim under
        // CAP_SPACE (CLAIMED push), unlocked quiesce on the snapshot,
        // revalidate+free under CAP_SPACE; the unconfirmed-quarantine
        // domain is retained and re-enqueued inside the hold.
        let freed = space::drain_pending_reclaim();
        assert!(freed >= 1, "claimed domain freed");
        assert_eq!(
            CapabilitySpace::claimed_reclaim_len(),
            0,
            "no entry left in the claimed set"
        );
        assert!(
            CapabilitySpace::pending_reclaim_len() >= 1,
            "retained domain re-enqueued for the next drain point"
        );

        // E2 + E22: deposit with a real cap transfer — under
        // CAP_SPACE + THREADS[peer] the derive touches CDT.
        {
            let mut slot = scheduler::THREADS[4].lock();
            let mut tcb = TestTcb::new();
            tcb.state = ThreadState::BlockedOnReceive;
            tcb.generation = 7;
            *slot = Some(ThreadEntry { tcb });
        }
        let committed = AtomicBool::new(false);
        let res = space::CAP_SPACE.lock().ipc_deposit_and_commit(
            4,
            7,
            ThreadState::BlockedOnReceive,
            Some(root_h),
            |_tcb| Ok(([Some(ep_cap), None, None], 1)),
            |tcb, _slots, n| {
                assert_eq!(n, 1);
                committed.store(true, Ordering::SeqCst);
            },
        );
        assert!(res.is_ok(), "deposit+commit: {res:?}");
        assert!(committed.load(Ordering::SeqCst));

        om::disarm();
        let observed = assert_clean("declared-order drive");
        for want in [
            "CAP_SPACE -> CDT",
            "CAP_SPACE -> THREADS[4]",
            "PENDING_RECLAIM -> CLAIMED_RECLAIM",
            "CAP_SPACE -> CLAIMED_RECLAIM",
            "CAP_SPACE -> PENDING_RECLAIM",
            "THREADS[4] -> CDT",
        ] {
            assert!(
                observed.iter().any(|e| e.starts_with(want)),
                "expected edge {want} exercised; observed {observed:?}"
            );
        }

        // Cleanup: purge the retained queue entry, drop the deposited
        // cap, and free the objects this test installed into the global
        // space.
        let deposited_slot = res.expect("checked ok").0[0] as usize;
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        let mut s = space::CAP_SPACE.lock();
        s.test_remove_cap(root, deposited_slot);
        s.test_free_dma_domain(retain_handle.id);
    }

    // ────────────────────────────────────────────────────────────────
    // XCPU-3 + L-ORD-2: timer-drain vs delivery commit — the
    // (generation, state, ipc_timed_out) recheck inside
    // CAP_SPACE+THREADS[peer] admits exactly two serializations; a
    // deliver-after-timeout is structurally impossible.
    // ────────────────────────────────────────────────────────────────
    #[test]
    fn xcpu_3_deposit_commit_vs_timeout_purge() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_shared_state();
        register_declared_order();

        const PEER: usize = 5;
        const ROUNDS: u64 = 64;
        let commits = AtomicU64::new(0);
        let refuses = AtomicU64::new(0);

        for round in 0..ROUNDS {
            {
                let mut slot = scheduler::THREADS[PEER].lock();
                let mut tcb = TestTcb::new();
                tcb.state = ThreadState::BlockedOnReceive;
                tcb.generation = round + 1;
                *slot = Some(ThreadEntry { tcb });
            }
            let barrier = Barrier::new(2);
            let commits = &commits;
            let refuses = &refuses;
            std::thread::scope(|scope| {
                scope.spawn(|| {
                    barrier.wait();
                    om::arm();
                    let r = space::CAP_SPACE.lock().ipc_deposit_and_commit(
                        PEER,
                        round + 1,
                        ThreadState::BlockedOnReceive,
                        Some(ObjectHandle { id: 1, generation: 0 }),
                        |_tcb| Ok(([None, None, None], 0)),
                        |tcb, _slots, _n| {
                            // The law under test: never deliver onto a
                            // waiter whose timeout already fired.
                            assert!(
                                !tcb.ipc_timed_out,
                                "XCPU-3: commit ran after the peer timed out"
                            );
                        },
                    );
                    om::disarm();
                    match r {
                        Ok(..) => {
                            commits.fetch_add(1, Ordering::Relaxed);
                        }
                        Err(DepositCommitError::PeerGone(_)) => {
                            refuses.fetch_add(1, Ordering::Relaxed);
                        }
                        Err(other) => panic!("unexpected deposit refusal: {other:?}"),
                    }
                });
                scope.spawn(|| {
                    barrier.wait();
                    om::arm();
                    // C1 mirror: the timeout mark lands under the peer
                    // lock (in production under CORE_QUEUES[cpu]); the
                    // endpoint-queue purge runs only after every
                    // scheduler lock is dropped.
                    {
                        let mut slot = scheduler::THREADS[PEER].lock();
                        if let Some(entry) = slot.as_mut() {
                            entry.tcb.ipc_timed_out = true;
                            entry.tcb.state = ThreadState::Ready;
                        }
                    }
                    space::remove_thread_from_ipc_queues(PEER);
                    om::disarm();
                });
            });
            *scheduler::THREADS[PEER].lock() = None;
        }

        assert_eq!(
            commits.load(Ordering::Relaxed) + refuses.load(Ordering::Relaxed),
            ROUNDS,
            "every attempt resolved as commit-before-mark or PeerGone"
        );
        let observed = assert_clean("deposit-vs-timeout");
        assert!(
            observed.iter().any(|e| e.starts_with("CAP_SPACE -> THREADS[5]")),
            "deposit edge exercised: {observed:?}"
        );
    }

    // ────────────────────────────────────────────────────────────────
    // XCPU-4: ORPHAN_STATE epoch CAS — a setter racing an in-flight
    // revolution can never be silently lost. The deterministic
    // mid-revolution case is already pinned by r19_reclaim_a2's
    // TEST_ORPHAN_MIDREV seam; this adds the real-thread race.
    // ────────────────────────────────────────────────────────────────
    #[test]
    fn xcpu_4_orphan_epoch_cas_never_loses_a_setter() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_shared_state();

        const MARKS: usize = 256;
        let stop = AtomicBool::new(false);
        let still_set = AtomicU64::new(0);
        let consumed = AtomicU64::new(0);
        let anomaly = AtomicU64::new(0);

        std::thread::scope(|scope| {
            let drainer = scope.spawn(|| {
                while !stop.load(Ordering::Acquire) {
                    let _ = space::drain_pending_reclaim();
                    std::thread::yield_now();
                }
            });
            let marker = scope.spawn(|| {
                for _ in 0..MARKS {
                    let before = CapabilitySpace::test_orphan_state_raw();
                    CapabilitySpace::test_set_orphan_work_pending(true);
                    let after = CapabilitySpace::test_orphan_state_raw();
                    if after & 1 == 1 {
                        still_set.fetch_add(1, Ordering::Relaxed);
                    } else if (after >> 1) <= (before >> 1) {
                        // Illegal: a clear whose snapshot predates this
                        // mark would write (pre_epoch << 1) | 0 — the
                        // CAS must have failed, so this can never appear.
                        anomaly.fetch_add(1, Ordering::Relaxed);
                    } else {
                        // Consumed by a revolution that started after the
                        // mark — the clear carried a post-mark epoch.
                        consumed.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
            marker.join().expect("marker thread");
            stop.store(true, Ordering::Release);
            drainer.join().expect("drainer thread");
        });

        assert_eq!(
            anomaly.load(Ordering::Relaxed),
            0,
            "a mark was lost by a stale-epoch clear"
        );
        assert!(
            still_set.load(Ordering::Relaxed) + consumed.load(Ordering::Relaxed) >= MARKS as u64,
            "every mark resolved"
        );
        // No lost wakeup: once marking stops, bounded drains reach a
        // clean revolution and the pending bit clears. The background
        // drainer may consume the marker's last pend before its exit,
        // so re-arm the bit here — the bound below then witnesses a
        // drain that actually runs a revolution, deterministically.
        CapabilitySpace::test_set_orphan_work_pending(true);
        let mut n = 0;
        while CapabilitySpace::test_orphan_work_pending() && n < 64 {
            let _ = space::drain_pending_reclaim();
            n += 1;
        }
        assert!(
            !CapabilitySpace::test_orphan_work_pending(),
            "pending bit cleared after marking stopped"
        );
        assert_ne!(n, 0, "at least one drain ran post-marking");
    }

    // ────────────────────────────────────────────────────────────────
    // L-ORD-7 + XCPU-5: claim discipline — a claimed entry is never
    // re-queued at the same generation; DRAINING single-files
    // concurrent drainers; the queue empties with no leaked claims.
    // ────────────────────────────────────────────────────────────────
    #[test]
    fn l_ord_7_claim_discipline_and_drainer_exclusion() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_shared_state();
        register_declared_order();

        let claimed = ObjectHandle { id: 7, generation: 3 };
        CapabilitySpace::test_force_claimed(claimed);
        assert_eq!(
            space::enqueue_pending_reclaim(claimed, PinReason::DomainNotEligible),
            EnqueueOutcome::AlreadyQueued,
            "same-generation re-entry behind an in-flight claim refused"
        );
        assert_eq!(
            space::enqueue_pending_reclaim(
                ObjectHandle { id: 7, generation: 4 },
                PinReason::DomainNotEligible
            ),
            EnqueueOutcome::Queued,
            "a different generation still enqueues (claimed entry is stale)"
        );
        CapabilitySpace::test_clear_pending_reclaim();

        // Concurrent drainers: DRAINING single-files them — the second
        // returns 0 immediately, never blocks mid-drain.
        CapabilitySpace::test_force_draining(true);
        assert_eq!(
            space::drain_pending_reclaim(),
            0,
            "held DRAINING gate refuses re-entry"
        );
        CapabilitySpace::test_force_draining(false);

        // Race: an enqueuer churning distinct handles against a drainer
        // and a second would-be drainer; every handle names an absent
        // slot so each claim drops it — the queue must empty, the
        // claimed set must drain, and DRAINING must release.
        let enq_stop = AtomicBool::new(false);
        let enqueued = AtomicU64::new(0);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                om::arm();
                for round in 0..256u32 {
                    let h = ObjectHandle {
                        id: (round % 8 + 1) as u64,
                        generation: round / 8 + 1,
                    };
                    let _ = space::enqueue_pending_reclaim(h, PinReason::DomainNotEligible);
                    enqueued.fetch_add(1, Ordering::Relaxed);
                }
                enq_stop.store(true, Ordering::Release);
                om::disarm();
            });
            scope.spawn(|| {
                om::arm();
                while !enq_stop.load(Ordering::Acquire)
                    || CapabilitySpace::pending_reclaim_len() > 0
                {
                    let _ = space::drain_pending_reclaim();
                }
                om::disarm();
            });
            // A third concurrent drainer — must always lose the gate.
            scope.spawn(|| {
                let mut lost = 0u64;
                for _ in 0..256 {
                    if space::drain_pending_reclaim() == 0 {
                        lost += 1;
                    }
                    std::thread::yield_now();
                }
                assert!(lost > 0, "competing drainer observed the gate");
            });
        });

        assert_eq!(CapabilitySpace::pending_reclaim_len(), 0, "queue drained");
        assert_eq!(CapabilitySpace::claimed_reclaim_len(), 0, "claims released");
        let observed = assert_clean("claim interleave");
        assert!(
            observed
                .iter()
                .any(|e| e.starts_with("PENDING_RECLAIM -> CLAIMED_RECLAIM")),
            "dedup edge exercised: {observed:?}"
        );
    }

    // ────────────────────────────────────────────────────────────────
    // L-ORD-3: destroy serializes against concurrent maps under EDIT —
    // a map whose edit-acquire precedes the destroy's is gone after;
    // only maps acquired after the destroy released survive.
    // ────────────────────────────────────────────────────────────────
    #[test]
    fn l_ord_3_destroy_serializes_against_concurrent_map() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_shared_state();
        register_declared_order();

        let root = PhysAddr::new(0x5000_0000);
        vmm::register_vspace(root, ObjectHandle::NONE);
        let space = Box::new(CapabilitySpace::new());
        let pt_va = |i: u64| VirtAddr::new(0x40_0000 + i * 0x1000);
        let pt_pa = |i: u64| PhysAddr::new(0x900_0000 + i * 0x1000);

        // Pre-seed leaves so the destroy walk has real work.
        for i in 0..8 {
            PageTableManager::new_for_process(root).seed_page(pt_va(i), pt_pa(i));
        }

        const LATE_MAPS: u64 = 24;
        let barrier = Barrier::new(2);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                barrier.wait();
                om::arm();
                for i in 8..8 + LATE_MAPS {
                    PageTableManager::new_for_process(root).seed_page(pt_va(i), pt_pa(i));
                }
                om::disarm();
            });
            scope.spawn(|| {
                barrier.wait();
                om::arm();
                vmm::destroy_vspace(root, vmm::vspace_generation_of(root), &space).expect("destroy_vspace");
                om::disarm();
            });
        });

        let events = vmm::EDIT_EVENTS.lock().clone();
        let dseq = events
            .iter()
            .find(|e| e.op == EditOp::Destroy)
            .expect("destroy event")
            .seq;
        let mut late = 0u64;
        for e in events.iter().filter(|e| e.op == EditOp::Map) {
            if e.seq < dseq {
                assert_eq!(
                    PageTableManager::new_for_process(root).translate(VirtAddr::new(e.va)),
                    None,
                    "map acquired before the destroy's EDIT hold survived it"
                );
            } else {
                late += 1;
            }
        }
        assert_eq!(
            vmm::vspace_registration_state(root),
            VSpaceRegistration::Destroyed,
            "root tombstoned"
        );
        let observed = assert_clean("destroy-vs-map");
        for want in [
            "PAGE_TABLE_EDIT_LOCK -> TRANSLATIONS",
            "PAGE_TABLE_EDIT_LOCK -> CREATED_VSPACES",
            "PAGE_TABLE_EDIT_LOCK -> PMM",
            "CREATED_VSPACES -> DESTROYED_VSPACES",
        ] {
            assert!(
                observed.iter().any(|e| e.starts_with(want)),
                "expected edge {want} exercised; observed {observed:?}"
            );
        }
        let _ = late;
    }

    // ────────────────────────────────────────────────────────────────
    // L-ORD-8: register-vs-destroy interleave — the tri-state never
    // lies: Registered ⟺ live record ∧ no tombstone for its OWN
    // incarnation (a tombstone for a superseded incarnation is legal);
    // Destroyed ⟺ no record ∧ tombstone.
    // ────────────────────────────────────────────────────────────────
    #[test]
    fn l_ord_8_register_destroy_interleave_tri_state() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_shared_state();
        register_declared_order();
        let space = Box::new(CapabilitySpace::new());

        for round in 0..16u64 {
            let root = PhysAddr::new(0x6000_0000 + round * 0x10_0000);
            let barrier = Barrier::new(2);
            std::thread::scope(|scope| {
                scope.spawn(|| {
                    barrier.wait();
                    om::arm();
                    vmm::register_vspace(root, ObjectHandle::NONE);
                    om::disarm();
                });
                scope.spawn(|| {
                    barrier.wait();
                    om::arm();
                    let _ = vmm::destroy_vspace(root, vmm::vspace_generation_of(root), &space);
                    om::disarm();
                });
            });
            let state = vmm::vspace_registration_state(root);
            let live = vmm::CREATED_VSPACES
                .lock()
                .iter()
                .flatten()
                .any(|e| e.root == root);
            let tombstoned = vmm::DESTROYED_VSPACES
                .lock()
                .roots
                .iter()
                .any(|(r, _)| *r == root);
            match state {
                VSpaceRegistration::Registered => {
                    assert!(live, "Registered requires a live record");
                    // F-MEM-REV-1-1: the tombstone is one-way — a
                    // superseded incarnation's tombstone MAY persist
                    // under a re-issued phys; what Registered forbids
                    // is a tombstone naming the live record's own
                    // generation (or newer — register refuses those).
                    let own_gen = vmm::vspace_generation_of(root);
                    let self_tombstoned = vmm::DESTROYED_VSPACES
                        .lock()
                        .roots
                        .iter()
                        .any(|(r, g)| *r == root && *g >= own_gen);
                    assert!(
                        !self_tombstoned,
                        "Registered forbids a tombstone for its incarnation"
                    );
                }
                VSpaceRegistration::Destroyed => {
                    assert!(!live, "Destroyed forbids a live record");
                    assert!(tombstoned, "Destroyed requires the tombstone");
                }
                VSpaceRegistration::NeverRegistered => {
                    panic!("an op ran — NeverRegistered is unreachable here")
                }
            }
        }
        let observed = assert_clean("register/destroy");
        assert!(
            observed
                .iter()
                .any(|e| e.starts_with("CREATED_VSPACES -> DESTROYED_VSPACES")),
            "tombstone edge exercised: {observed:?}"
        );
    }

    // ────────────────────────────────────────────────────────────────
    // L-ORD-5 + XCPU-6: steal-scan model — mirrors
    // handle_pull_task_ipi's scan (scheduler.rs:3747-3786): the victim
    // queue is held while each candidate's THREADS[i] is *try*-locked
    // and F-20-1 revalidation re-checks (Ready && !migrating) in-hold.
    // A candidate that is mid-migration or whose slot is contended must
    // never be claimed.
    // ────────────────────────────────────────────────────────────────
    #[test]
    fn xcpu_6_steal_scan_skips_migrating_or_locked_candidates() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_shared_state();
        register_declared_order();

        for idx in 1..=4usize {
            let mut slot = scheduler::THREADS[idx].lock();
            let mut tcb = TestTcb::new();
            tcb.state = ThreadState::Ready;
            *slot = Some(ThreadEntry { tcb });
            STEAL_VICTIM_Q.lock().push_back(idx);
        }

        let stolen = AtomicU64::new(0);
        let skipped_flagged = AtomicU64::new(0);
        let skipped_locked = AtomicU64::new(0);
        let barrier = Barrier::new(2);

        // Candidate 1 starts flagged (under its own guard, before the
        // barrier) — the thief's first scan deterministically observes
        // the flagged-skip path. The migrator releases it at the end.
        {
            let _pin = scheduler::THREADS[1].lock();
            STEAL_MIGRATING[1].store(true, Ordering::Release);
        }

        std::thread::scope(|scope| {
            // Migrator: mirrors the migration hold — mark is_migrating
            // and pin the candidate's THREADS guard across a window, so
            // a racing thief sees a flag set or a contended lock. The
            // flag is only ever set/cleared under the candidate's own
            // THREADS guard, so an in-hold read is the serialization
            // point the F-20-1 revalidation requires.
            scope.spawn(|| {
                barrier.wait();
                om::arm();
                for cycle in 0..64usize {
                    let idx = cycle % 3 + 2;
                    {
                        let _tcb = scheduler::THREADS[idx].lock();
                        STEAL_MIGRATING[idx].store(true, Ordering::Release);
                        std::thread::sleep(Duration::from_micros(50));
                        STEAL_MIGRATING[idx].store(false, Ordering::Release);
                    }
                }
                // Release the pre-flagged candidate so the queue drains.
                let _tcb = scheduler::THREADS[1].lock();
                STEAL_MIGRATING[1].store(false, Ordering::Release);
                om::disarm();
            });
            // Thief: the PULL_TASK scan — queue lock held, candidates
            // try-locked, revalidation in-hold. A claim is legal only
            // for a candidate observed Ready && !migrating under its own
            // guard — the flag and the guard are the same serialization
            // point, so a claim can never race a flag write.
            scope.spawn(|| {
                barrier.wait();
                om::arm();
                loop {
                    let mut claimed = Vec::new();
                    {
                        let mut q = STEAL_VICTIM_Q.lock();
                        let mut i = 0;
                        while i < q.len() {
                            let idx = q[i];
                            let mut take = false;
                            match scheduler::THREADS[idx].try_lock() {
                                None => {
                                    skipped_locked.fetch_add(1, Ordering::Relaxed);
                                }
                                Some(guard) => {
                                    if let Some(entry) = guard.as_ref() {
                                        // F-20-1 revalidation, in-hold.
                                        if STEAL_MIGRATING[idx].load(Ordering::Acquire) {
                                            skipped_flagged.fetch_add(1, Ordering::Relaxed);
                                        } else if entry.tcb.state == ThreadState::Ready {
                                            take = true;
                                        }
                                    }
                                }
                            }
                            if take {
                                claimed.push(q.remove(i).expect("queue member"));
                            } else {
                                i += 1;
                            }
                        }
                    }
                    stolen.fetch_add(claimed.len() as u64, Ordering::Relaxed);
                    if STEAL_VICTIM_Q.lock().is_empty() {
                        break;
                    }
                    std::thread::yield_now();
                }
                om::disarm();
            });
        });

        assert!(stolen.load(Ordering::Relaxed) > 0, "real steals happened");
        assert!(
            skipped_flagged.load(Ordering::Relaxed) >= 1,
            "the pre-flagged candidate was skipped while migrating"
        );
        let observed = assert_clean("steal-scan model");
        assert!(
            observed
                .iter()
                .any(|e| e.starts_with("STEAL_VICTIM_Q -> THREADS[") && e.contains("Try")),
            "try-only steal edge exercised: {observed:?}"
        );
    }

    // ────────────────────────────────────────────────────────────────
    // L-ORD-6 + PI-1 fallback: try-acquisitions under a held lock never
    // block; the source gates pin the fastpath carve-outs (X1/X5), the
    // C1 timer purge order, and the reaper's retry discipline (LIFE-3
    // source half).
    // ────────────────────────────────────────────────────────────────
    #[test]
    fn l_ord_6_try_lock_never_blocks_while_holding() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_shared_state();
        register_declared_order();

        // Contend THREADS[2] from this thread; an armed worker must get
        // a prompt try_lock failure while holding the queue lock — a
        // failed try records no edge (no guard ever existed).
        let _contended = scheduler::THREADS[2].lock();
        let barrier = Barrier::new(2);
        let elapsed_us = AtomicU64::new(0);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                barrier.wait();
                om::arm();
                let _q = STEAL_VICTIM_Q.lock();
                let t0 = std::time::Instant::now();
                let r = scheduler::THREADS[2].try_lock();
                elapsed_us.store(t0.elapsed().as_micros() as u64, Ordering::Relaxed);
                assert!(r.is_none(), "contended try_lock must fail closed");
                // A *successful* try under a held lock records a Try edge
                // — and try-edges are never violations (they never wait).
                let ok = scheduler::THREADS[3].try_lock();
                assert!(ok.is_some(), "uncontended try_lock succeeds");
                om::disarm();
            });
            barrier.wait();
        });
        assert!(
            elapsed_us.load(Ordering::Relaxed) < 50_000,
            "try_lock under a held lock returned in bounded time"
        );
        let observed = assert_clean("try fallback");
        assert!(
            observed
                .iter()
                .any(|e| e.starts_with("STEAL_VICTIM_Q -> THREADS[3]") && e.contains("Try")),
            "try edge recorded: {observed:?}"
        );
    }

    #[test]
    fn l_ord_6_source_gates_pin_the_carveouts() {
        // X1: inside try_fastpath_lookup the only blocking acquisition is
        // THREADS[current_idx]; every other lock is try-only.
        let sys_src = crate::source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
        let body = fn_body(&sys_src, "fn try_fastpath_lookup");
        assert!(!body.contains("CAP_SPACE.lock()"), "blocking CAP_SPACE in fastpath");
        assert!(
            !body.contains("CREATED_VSPACES.lock()"),
            "blocking CREATED_VSPACES in fastpath"
        );
        for line in body.lines().filter(|l| l.contains(".lock()")) {
            assert!(
                line.contains("try_lock") || line.contains("THREADS[current_idx].lock()"),
                "undeclared blocking acquisition in fastpath: {line}"
            );
        }
        // PI fallback sites: head-waiter donation is try-only.
        assert!(
            body.contains("THREADS[head_idx].try_lock()"),
            "PI donation falls back try-only"
        );

        // X5: update_vspace_affinity touches CREATED_VSPACES by try only.
        // Re-aim (a-mm-corr): the carve-out is gone outright — a-mm-corr
        // deleted the droppable affinity mirror (F-MM-1-1). The stronger
        // truth now: NOTHING under kernel/src touches CREATED_VSPACES by
        // try_lock in the switch path, and the destroy live-set consult
        // is lock-free — it reads the atomic ACTIVE/PENDING CR3 records.
        let vmm_src = crate::source_pins::read_anchor("kernel/src/mm/vmm.rs");
        assert!(
            !vmm_src.contains("CREATED_VSPACES.try_lock()"),
            "a droppable CREATED_VSPACES try_lock survives in vmm.rs"
        );
        assert!(
            !vmm_src.contains("pub fn update_vspace_affinity"),
            "the affinity mirror was reintroduced"
        );
        assert!(
            vmm_src.contains("crate::mm::tlb::vspace_recorded_live"),
            "destroy_vspace lost the lock-free atomic live-set consult"
        );

        // C1 (§4.3): timer_tick's in-hold window never names CAP_SPACE —
        // the IPC-timeout purge runs after the queue guard drops.
        let sched_src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
        let tick = fn_body(&sched_src, "fn timer_tick(");
        let hold_start = tick
            .find("CORE_QUEUES[cpu].try_lock()")
            .expect("queue try_lock");
        let hold_end = tick[hold_start..]
            .find("} else {")
            .map(|i| hold_start + i)
            .expect("tick hold window");
        assert!(
            !tick[hold_start..hold_end].contains("CAP_SPACE"),
            "CAP_SPACE inside the CORE_QUEUES hold"
        );
        assert!(
            tick.find("remove_thread_from_ipc_queues").unwrap() > hold_end,
            "the purge runs after the queue guard drops"
        );

        // LIFE-3: the reaper keeps the record on a still-active refusal
        // and consumes it only after a non-active outcome.
        let reap = fn_body(&sched_src, "fn reap_exited_thread");
        let refuse = reap.find("if still_active").expect("still-active check");
        let consume = reap.find("Consume the record").expect("record consumption");
        assert!(refuse < consume, "record survives a refused destroy");
    }

    // ────────────────────────────────────────────────────────────────
    // LIFE-3 (record-table half): the pending-exit table is bounded and
    // fail-closed; release consumes exactly the named record.
    // ────────────────────────────────────────────────────────────────
    #[test]
    fn life_3_pending_exit_table_is_bounded_and_exact() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_shared_state();
        register_declared_order();
        om::arm();

        for i in 0..8usize {
            assert!(
                scheduler::record_pending_exit(i + 1, PhysAddr::new(0x1000 * (i as u64 + 1)), 0),
                "record {i} accepted"
            );
        }
        assert!(
            !scheduler::record_pending_exit(9, PhysAddr::new(0x9000), 0),
            "a full table refuses — the exiting thread stays blocked"
        );
        assert_eq!(scheduler::pending_exit_count(), 8);
        // Re-aim (class3-r3-corr): release keys the full
        // (idx, vspace, gen) record identity.
        scheduler::release_pending_exit(3, PhysAddr::new(0x3000), 0);
        assert_eq!(scheduler::pending_exit_count(), 7);
        scheduler::release_pending_exit(3, PhysAddr::new(0x3000), 0);
        assert_eq!(
            scheduler::pending_exit_count(),
            7,
            "releasing an absent record is a no-op"
        );
        scheduler::reset_pending_exits();
        assert_eq!(scheduler::pending_exit_count(), 0);
        om::disarm();
        assert_clean("pending-exit table");
    }
}
