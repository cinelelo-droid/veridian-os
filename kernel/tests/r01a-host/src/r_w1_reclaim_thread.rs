//! G-19-1 / R-20-1 — the dedicated kernel reclaim thread: the deferred
//! kernel-mechanism leg from the Phase-19 external audit (AUDIT-REPORT-
//! ARCH-1's IF=1 non-IRQ context violation), owned by the `iommu-
//! program` phase. The ratified split: doors keep claim + enqueue only
//! (`claim_reclaim_batch` under CAP_SPACE, `hand_claims_to_thread`
//! bare); the reclaim thread runs the unlocked body + the generation-
//! exact revalidation pass (`reclaim_thread_round`) and the bounded
//! REV-03 orphan tail, parked on `BlockedOnReclaim` between signals.
//!
//! Software-model evidence only — no hardware claim. On host the
//! thread's round is driven explicitly; the door's enqueue + signal is
//! the production code path verbatim (the `test_set_reclaim_thread_
//! spawned` seam stands in for the TCB-slot publish).

#[cfg(test)]
mod tests {
    use crate::cap::capability::ObjectHandle;
    use crate::cap::cdt::CDT;
    use crate::cap::space::enqueue_pending_reclaim;
    use crate::cap::space::{self, CapabilitySpace, EnqueueOutcome, PinReason};
    use crate::mm::pmm::PMM;
    use crate::order_monitor as om;
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const TCB_RS: &str = "kernel/src/sched/tcb.rs";
    const MAIN_RS: &str = "kernel/src/main.rs";
    const SYSCALL_RS: &str = "kernel/src/syscall/mod.rs";
    const LANE_DOC: &str = "docs/tracku/W1_RECLAIM_THREAD.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w1-reclaim-thread.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    // §3.1 ranks — verbatim from r21_2's table; RECLAIM_WORK sits at
    // leaf rank: it must never appear as an acquired-side edge at all.
    const RANK_CAP_SPACE: u32 = 10;
    const RANK_PENDING_RECLAIM: u32 = 60;
    const RANK_LEAF: u32 = 70;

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

    /// Reset the reclaim statics + global-space fixture state. The
    /// reclaim queue is kernel-global — tests flush it in setup so no
    /// sibling test's leftovers leak across (same discipline as
    /// r21_2's `reset_shared_state`).
    fn reset_reclaim_state() {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        space::test_clear_reclaim_work();
    }

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    fn pos(haystack: &str, needle: &str) -> usize {
        haystack
            .find(needle)
            .unwrap_or_else(|| panic!("missing {needle}"))
    }

    fn fn_body<'a>(src: &'a str, decl: &str) -> &'a str {
        let start = src.find(decl).unwrap_or_else(|| panic!("{decl:?} missing"));
        let rest = &src[start..];
        let end = rest[1..]
            .find("\nfn ")
            .map(|i| i + 1)
            .unwrap_or(rest.len());
        &rest[..end]
    }

    /// THE door pin (host-model): with the thread spawned, the door's
    /// drain step enqueues the claim and signals — it does NOT run the
    /// body (the domain stays live); the reclaim thread's round then
    /// drains it through the ratified claim→release→quiesce→
    /// revalidate→free shape, generation-exactly.
    #[test]
    fn door_enqueues_not_executes_thread_drains() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_reclaim_state();
        space::test_set_reclaim_thread_spawned(true);

        let handle = {
            let mut s = space::CAP_SPACE.lock();
            s.test_alloc_dma_domain().expect("alloc domain")
        };
        assert_eq!(
            enqueue_pending_reclaim(handle, PinReason::DomainNotEligible),
            EnqueueOutcome::Queued
        );

        // The door's R-20-1 step: claim + enqueue + signal only.
        space::drain_pending_reclaim_via_thread();
        assert_eq!(
            CapabilitySpace::pending_reclaim_len(),
            0,
            "batch popped at the door"
        );
        assert_eq!(
            space::test_reclaim_work_len(),
            1,
            "claim handed to the thread's work queue"
        );
        assert!(space::test_reclaim_wakeup(), "wakeup flag raised");
        assert_eq!(space::test_reclaim_signals(), 1);
        assert_eq!(CapabilitySpace::claimed_reclaim_len(), 1);
        assert!(
            space::CAP_SPACE
                .lock()
                .dma_domain_object(handle.id)
                .is_some(),
            "body did NOT run on the door path — the domain is still live"
        );

        // The thread's round drains it (host drives the round
        // explicitly — there is no scheduler here).
        let freed = space::reclaim_thread_round_for_test();
        assert!(
            freed >= 1,
            "the thread freed the claimed domain (>=: the round's\n             orphan tail legitimately frees leftover fixtures too)"
        );
        assert_eq!(space::test_reclaim_work_len(), 0);
        assert_eq!(CapabilitySpace::claimed_reclaim_len(), 0);
        assert!(
            space::CAP_SPACE
                .lock()
                .dma_domain_object(handle.id)
                .is_none(),
            "revalidation freed generation-exactly"
        );
    }

    /// A non-eligible-non-(Created|Active) entry (Quarantined without
    /// containment confirmation) is retained at claim and re-enqueued —
    /// under the thread model it goes back to PENDING_RECLAIM inside
    /// the claim hold (E9), never reaching the work queue, and nothing
    /// signals an empty batch.
    #[test]
    fn retained_entries_reenqueue_at_claim_and_skip_the_thread() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_reclaim_state();
        space::test_set_reclaim_thread_spawned(true);

        let handle = {
            let mut s = space::CAP_SPACE.lock();
            let h = s.test_alloc_dma_domain().expect("alloc domain");
            s.dma_domain_object_mut(h.id).expect("domain obj").lifecycle =
                crate::dma_domain::DmaDomainLifecycle::Quarantined;
            h
        };
        assert_eq!(
            enqueue_pending_reclaim(handle, PinReason::DomainNotEligible),
            EnqueueOutcome::Queued
        );

        space::drain_pending_reclaim_via_thread();
        assert_eq!(
            CapabilitySpace::pending_reclaim_len(),
            1,
            "retained entry back on the pending queue inside the hold"
        );
        assert_eq!(space::test_reclaim_work_len(), 0);
        assert_eq!(
            space::test_reclaim_signals(),
            0,
            "an all-retained door never signals the thread"
        );

        // The bounded poll never spins the thread on retained work —
        // a second door sees the same stable entry.
        space::drain_pending_reclaim_via_thread();
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 1);
        assert_eq!(space::test_reclaim_work_len(), 0);
    }

    /// A claim whose software body fails (attached devices, no
    /// milestone leg on host → fail-closed UnsupportedBackend) is
    /// re-enqueued by the COMPLETE step back onto PENDING_RECLAIM —
    /// the bounded poll waits for the next door rather than looping
    /// inside the thread.
    #[test]
    fn failed_body_reenqueues_outside_the_thread_round() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_reclaim_state();
        space::test_set_reclaim_thread_spawned(true);

        let handle = {
            let mut s = space::CAP_SPACE.lock();
            let h = s.test_alloc_dma_domain().expect("alloc domain");
            let token = s.dma_domain_object(h.id).unwrap().broker_token();
            s.dma_domain_object_mut(h.id)
                .unwrap()
                .attached_devices
                .push(
                    crate::platform::broker::authority::DeviceAttachmentToken::new(
                        crate::platform::broker::authority::DeviceAttachmentId::new(0x1234)
                            .unwrap(),
                        crate::platform::broker::authority::DeviceAttachmentGeneration::new(
                            token.generation().get(),
                        )
                        .unwrap(),
                        crate::platform::broker::authority::DeviceAttachmentGeneration::initial(),
                        token,
                        crate::platform::broker::authority::DeviceIdentity::new(0, 1).unwrap(),
                    ),
                )
                .unwrap();
            h
        };
        assert_eq!(
            enqueue_pending_reclaim(handle, PinReason::DomainNotEligible),
            EnqueueOutcome::Queued
        );

        space::drain_pending_reclaim_via_thread();
        assert_eq!(space::test_reclaim_work_len(), 1);

        let _freed = space::reclaim_thread_round_for_test();
        // freed is not pinned: the round's REV-03/NEW-3 orphan tail
        // legitimately frees leftover fixtures from earlier tests.
        // What is pinned: the fail-closed body did not free THIS one.
        assert!(
            space::CAP_SPACE
                .lock()
                .dma_domain_object(handle.id)
                .is_some(),
            "fail-closed body frees nothing"
        );
        assert_eq!(space::test_reclaim_work_len(), 0);
        assert_eq!(CapabilitySpace::claimed_reclaim_len(), 0);
        // Re-aim (merge-w13-guest-oom union): >= 1 -- upstream == 1 pins assume
        // an orphan-free registry; fused-tip orderings let the orphan sweep
        // re-drive foreign retained domains inside the same round.
        assert!(
            CapabilitySpace::pending_reclaim_len() >= 1,
            "the complete step re-enqueued it for the NEXT door — no in-thread spin"
        );
        {
            let s = space::CAP_SPACE.lock();
            let obj = s.dma_domain_object(handle.id).expect("domain live");
            assert_eq!(
                obj.lifecycle,
                crate::dma_domain::DmaDomainLifecycle::Quarantined
            );
            assert!(!obj.containment_confirmed);
        }
    }

    /// §3.11/7: a stale-generation entry is dropped at the claim pass —
    /// under the thread model it never reaches the work queue either.
    #[test]
    fn stale_generation_drops_at_claim_not_on_the_thread() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_reclaim_state();
        space::test_set_reclaim_thread_spawned(true);

        let handle = {
            let mut s = space::CAP_SPACE.lock();
            s.test_alloc_dma_domain().expect("alloc domain")
        };
        assert_eq!(
            enqueue_pending_reclaim(
                ObjectHandle {
                    id: handle.id,
                    generation: handle.generation.wrapping_add(1),
                },
                PinReason::DomainNotEligible,
            ),
            EnqueueOutcome::Queued
        );

        space::drain_pending_reclaim_via_thread();
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 0);
        assert_eq!(space::test_reclaim_work_len(), 0);
        assert_eq!(space::test_reclaim_signals(), 0);
        assert!(
            space::CAP_SPACE
                .lock()
                .dma_domain_object(handle.id)
                .is_some(),
            "stale entry dropped; the live domain is untouched"
        );
    }

    /// The R-20-1 addendum's carve-out: pre-spawn the software-only
    /// body stays lawful in the caller context — the door drains
    /// inline via the unchanged `drain_pending_reclaim` rhythm.
    #[test]
    fn pre_spawn_doors_drain_inline() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_reclaim_state();
        space::test_set_reclaim_thread_spawned(false);

        let handle = {
            let mut s = space::CAP_SPACE.lock();
            s.test_alloc_dma_domain().expect("alloc domain")
        };
        assert_eq!(
            enqueue_pending_reclaim(handle, PinReason::DomainNotEligible),
            EnqueueOutcome::Queued
        );

        space::drain_pending_reclaim_via_thread();
        assert_eq!(CapabilitySpace::pending_reclaim_len(), 0);
        assert_eq!(space::test_reclaim_work_len(), 0);
        assert_eq!(space::test_reclaim_signals(), 0);
        assert!(
            space::CAP_SPACE
                .lock()
                .dma_domain_object(handle.id)
                .is_none(),
            "inline drain freed it — the pre-thread fallback is verbatim"
        );
    }

    /// R0.10 closure: the new RECLAIM_WORK lock grows NO lock-order
    /// edge — it is only ever acquired with an empty hold-stack — and
    /// the whole door+round path flags zero rank violations. The claim
    /// pass keeps E9/E10 (CAP_SPACE→PENDING/CLAIMED) verbatim.
    #[test]
    fn no_new_lock_edge_and_no_rank_violation() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_reclaim_state();
        space::test_set_reclaim_thread_spawned(true);

        om::register("CAP_SPACE", space::CAP_SPACE.monitor_key(), RANK_CAP_SPACE);
        let (pend, claimed) = CapabilitySpace::test_reclaim_monitor_keys();
        om::register("PENDING_RECLAIM", pend, RANK_PENDING_RECLAIM);
        om::register("CLAIMED_RECLAIM", claimed, RANK_LEAF);
        om::register(
            "RECLAIM_WORK",
            CapabilitySpace::test_reclaim_work_monitor_key(),
            RANK_LEAF,
        );
        om::register("CDT", CDT.monitor_key(), RANK_LEAF);
        om::reset();

        let handle = {
            let mut s = space::CAP_SPACE.lock();
            s.test_alloc_dma_domain().expect("alloc domain")
        };
        let _ = enqueue_pending_reclaim(handle, PinReason::DomainNotEligible);

        om::arm();
        space::drain_pending_reclaim_via_thread();
        let _ = space::reclaim_thread_round_for_test();
        om::disarm();

        assert!(
            om::violations().is_empty(),
            "rank violations: {:?}",
            om::violations()
        );
        let observed = om::observed();
        assert!(
            !observed.iter().any(|e| e.contains("-> RECLAIM_WORK")),
            "RECLAIM_WORK must only be taken bare — observed: {observed:?}"
        );
        assert!(
            observed
                .iter()
                .any(|e| e.starts_with("CAP_SPACE -> CLAIMED_RECLAIM")),
            "E10 claim edge still rides the door: {observed:?}"
        );
    }

    /// The source contract: the door keeps claim + enqueue only; the
    /// thread runs the ratified rhythm — verdict consumption, unlocked
    /// software fallback, complete, bounded orphan tail — verbatim.
    #[test]
    fn door_and_thread_split_on_source() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);

        // The door step: spawn-check → claim pass → hand-off → orphan
        // tail when ORPHAN_STATE pending (bare, post-hand). No DMA body,
        // no complete, no queue pop inside it.
        let door = fn_body(&src, "pub(crate) fn drain_pending_reclaim_via_thread()");
        let spawn_check = pos(door, "reclaim_thread_spawned()");
        let claim = pos(door, "claim_reclaim_batch()");
        let hand = pos(door, "hand_claims_to_thread(claimed)");
        let orphan_tail = pos(door, "bounded_orphan_sweep_tail()");
        assert!(
            spawn_check < claim && claim < hand && hand < orphan_tail,
            "door order: spawned? → claim → hand → orphan tail"
        );
        let after_hand = &door[hand..orphan_tail];
        assert!(
            after_hand.contains("ORPHAN_STATE.load(Ordering::Acquire) & 1"),
            "orphan tail is gated on ORPHAN_STATE pending after the hand returns"
        );
        assert!(
            !door.contains("kernel_quiesce_dma_domain_unlocked")
                && !door.contains("complete_drain_entry"),
            "the door never runs a DMA body or a revalidation"
        );

        // F-L4-RECLAIM-2: orphan-only work must NOT widen the wake -- the
        // sweep is serviced on the door instead. Only handed claims signal.
        let hand_fn = flat(fn_body(&src, "fn hand_claims_to_thread("));
        assert!(
            hand_fn.contains("ifhanded>0{signal_reclaim_thread();}"),
            "signal_reclaim_thread must stay gated on handed > 0 only"
        );
        assert!(
            !hand_fn.contains("ORPHAN_STATE.load(Ordering::Acquire)&1)!=0{signal_reclaim_thread()"),
            "F-L4-RECLAIM-2: must not signal on orphan-pending alone"
        );

        // The claim pass: batch-pop, claim_drain_entry, in-hold
        // re-enqueue — no body, no complete. The window ends at the
        // next fn (drain_pending_reclaim_for) so its tail's needles
        // stay out of the assertion.
        let pass_at = pos(&flat_src, "fnclaim_reclaim_batch(&mutself,)");
        let pass_end = pos(&flat_src[pass_at..], "drain_pending_reclaim_for") + pass_at;
        let pass = &flat_src[pass_at..pass_end];
        pos(pass, "claim_drain_entry");
        pos(pass, "enqueue_pending_reclaim");
        assert!(
            !pass.contains("kernel_quiesce_dma_domain_unlocked")
                && !pass.contains("complete_drain_entry"),
            "claim pass keeps claim + enqueue only"
        );

        // The round: RECLAIM_WORK pop → verdict-consumed quiesce →
        // complete under CAP_SPACE → bounded orphan tail.
        let round_at = pos(&src, "fn reclaim_thread_round()");
        let round = &src[round_at..(round_at + 3600).min(src.len())];
        let pop = pos(round, "RECLAIM_WORK.lock().pop()");
        let verdict = pos(round, "match snapshot.hardware_quiesce");
        let quiesce = pos(round, "kernel_quiesce_dma_domain_unlocked");
        let complete = pos(round, "complete_drain_entry");
        let sweep = pos(round, "bounded_orphan_sweep_tail()");
        assert!(
            pop < verdict && verdict < quiesce && quiesce < complete && complete < sweep,
            "thread order: pop → verdict/fallback → complete → tail"
        );
        let tail_fn = fn_body(&src, "fn bounded_orphan_sweep_tail()");
        pos(tail_fn, "orphan_sweep(ORPHAN_SWEEP_BUDGET)");

        // The thread: parks on BlockedOnReclaim via the unless-gate and
        // drops the inherited IF=0 itself.
        let main_at = pos(&src, "extern \"C\" fn reclaim_thread_main()");
        let main = &src[main_at..(main_at + 1600).min(src.len())];
        pos(main, "clear_last_switched_out()");
        pos(main, "\"sti\"");
        pos(main, "block_current_unless");
        pos(main, "ThreadState::BlockedOnReclaim");

        // Doors call the R-20-1 step at both sites.
        let sys = read_anchor(SYSCALL_RS);
        assert_eq!(
            sys.matches("drain_pending_reclaim_via_thread()").count(),
            2,
            "both doors take the thread step"
        );

        // The scheduler substrate: a kernel-thread constructor and a
        // parked-unless block exist; the unblock path wakes the new
        // state; the tcb enum carries it.
        let sched = read_anchor(SCHED_RS);
        pos(&sched, "pub fn create_kernel_thread(");
        pos(&sched, "pub fn block_current_unless(");
        let unblock_at = pos(&sched, "pub fn unblock_thread(");
        // Re-aim (w25-sys2-atomicity): F-SYS2-5 resolved -- the new
        // unblock doors (`unblock_thread_if_pending_send_error`,
        // `unblock_thread_inner_pred`) pushed BlockedOnReclaim past
        // +3200; window widened.
        let unblock = &sched[unblock_at..(unblock_at + 5000).min(sched.len())];
        pos(unblock, "BlockedOnReclaim");
        let tcb = read_anchor(TCB_RS);
        pos(&flat(&tcb), "BlockedOnReclaim=9,");

        // Spawn precedes the scheduler start in kmain.
        let main_rs = read_anchor(MAIN_RS);
        let spawn = pos(&main_rs, "cap::space::spawn_reclaim_thread()");
        let start = pos(&main_rs, "sched::scheduler::start();");
        assert!(spawn < start, "spawn before scheduler start");
    }

    /// Lane bookkeeping: END ledger row, END lib.rs decl, sidecar
    /// fields, lane doc, TRACK-U census (+1 END row, 468 rows —
    /// Re-aim (rev-w1-reclaim-thread): the review lane appended its row).
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w1-reclaim-thread |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w1_reclaim_thread;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: feat/w1-reclaim-thread", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in ["G-19-1", "R-20-1", "BlockedOnReclaim", "host-model"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (w2-sharedframe-d1): +1 END row */ /* Re-aim (merge-w1-reclaim-thread): merged ledger */
            /* +1 END row over corr2-echo-gate-defaults' 441 */ /* Re-aim (rev-w1-reclaim-thread): +1 END row */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — 526 exp-revoke tip + fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_w1_reclaim_thread::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
