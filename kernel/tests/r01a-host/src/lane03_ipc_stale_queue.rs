//! Lane-03 (proc-ipc) — stale wait-queue entry handling.
//!
//! The P0 `SYS_SEND: receiver slot N reused before delivery` class: a
//! thread that dies, times out, is suspended, or whose slot is recycled
//! while it is still linked on an endpoint/notification wait-queue must
//! never be delivered into — and must never halt a later send. The fix
//! has two halves, and these host tests pin both against the REAL
//! `ipc::endpoint` / `ipc::notification` code mounted by `#[path]`:
//!
//!   1. Guaranteed unlink — `delete_thread` / `SYS_TCB_SUSPEND` /
//!      `SYS_PROCESS_EXIT` purge every IPC wait-queue via
//!      `cap::space::remove_thread_from_ipc_queues` (driven here against
//!      the global `CAP_SPACE` registry with a real retype'd endpoint).
//!   2. Defensive drop-stale-on-dequeue — every pop path verifies
//!      liveness (`dying` OR wrong wait-state => stale => unlink + drop),
//!      so a waiter lost between the dying mark and the purge, or a
//!      timeout wake that flipped it Ready before the C1 purge ran, is
//!      skipped rather than delivered to.
//!
//! On the host facade there is no serial output: "must not warn" is
//! pinned by "must not Deliver to the dead/stale slot" — the sender
//! falls back to `Blocked` (queued), which is exactly what the kernel
//! path needs to reach the bounded stale-pop retry instead of the old
//! warn-and-fail arm.
//!
//! DELIBERATE EXCEPTION pinned by `faulted_queued_sender_still_delivers`:
//! a fault-report send parks the sender `Faulted` while its send stays
//! queued, so `Faulted` remains a legitimate *send*-queue waiter state.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, CAP_SPACE};
    use crate::cap::untyped::UntypedMemory;
    use crate::ipc::endpoint::{IpcEndpoint, PoppedPeer, ReceiveResult, SendResult};
    use crate::ipc::message::MessageRegisters;
    use crate::ipc::notification::Notification;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::sched::scheduler::{self, TestTcb, ThreadEntry, MAX_THREADS, THREADS};
    use crate::sched::tcb::ThreadState;

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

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

    /// Fresh thread table — every slot a live `TestTcb` (Ready, not dying,
    /// generation 0). The endpoint code only ever consults the fields the
    /// production TCB exposes on the facade: state/dying/generation/links.
    fn install_threads() {
        for idx in 0..MAX_THREADS {
            *THREADS[idx].lock() = Some(ThreadEntry {
                tcb: TestTcb::new(),
            });
        }
    }

    fn tcb<R>(idx: usize, f: impl FnOnce(&mut TestTcb) -> R) -> R {
        let mut g = THREADS[idx].lock();
        f(&mut g.as_mut().expect("installed thread").tcb)
    }

    fn set_state(idx: usize, state: ThreadState) {
        tcb(idx, |t| t.state = state);
    }

    fn links(idx: usize) -> (Option<usize>, Option<usize>) {
        tcb(idx, |t| (t.prev_blocked, t.next_blocked))
    }

    /// Register a real endpoint object in the global CAP_SPACE (untyped
    /// retype, same as production SYS_RETYPE) and return its object id.
    /// The global space is reset so the registry walk sees only this test's
    /// object.
    fn install_global_endpoint() -> u64 {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        let mut space = CAP_SPACE.lock();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        *space = EMPTY;
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        let ut = UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 20, 5);
        let ut_handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle),
            )
            .expect("untyped cap");
        let ep_cap = space
            .retype_into_slot(
                root,
                ut_handle.id,
                CapRights::ALL,
                2,
                CapType::Endpoint,
                6,
                1,
            )
            .expect("endpoint retype");
        ep_cap.object_ref
    }

    // ── Defensive drop-stale-on-dequeue ────────────────────────────────────

    /// THE reported bug: a receiver that died while still linked on the
    /// endpoint recv queue must be dropped at pop time — the send blocks
    /// (queues the sender) instead of delivering to a dead slot.
    #[test]
    fn send_drops_dying_recv_waiter_no_delivery() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();

        // Thread 1 parks as a receive waiter (receive() sets
        // BlockedOnReceive and links it).
        assert!(matches!(ep.receive(1), ReceiveResult::Blocked));
        assert_eq!(ep.recv_head(), Some(1));

        // delete_thread's first step: the dying mark is visible before the
        // CAP_SPACE purge runs — the race window the P0 hit.
        tcb(1, |t| t.dying = true);

        // A later send must NOT deliver to the dead waiter: the stale head
        // is unlinked and dropped, the sender queues instead.
        match ep.send(0, MessageRegisters::one_word(9, 42), 0xAB) {
            SendResult::Blocked => {}
            SendResult::Delivered { receiver_idx, .. } => {
                panic!("delivered to dying slot {receiver_idx}");
            }
            SendResult::PeerDead => panic!("endpoint is not dead-latched"),
        }
        assert_eq!(ep.recv_head(), None, "stale head must be unlinked");
        assert_eq!(links(1), (None, None), "dropped waiter's links cleared");
        assert_eq!(ep.send_head(), Some(0), "sender must be queued, not lost");
        assert_eq!(tcb(0, |t| t.state), ThreadState::BlockedOnSend);
    }

    /// The subtler stale case: NOT dying — a timeout wake flipped the
    /// waiter to Ready (or a recycled slot got a new generation) while
    /// the intrusive link still names it. Wrong-state entries drop the
    /// same way.
    #[test]
    fn send_drops_woken_recv_waiter() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();

        assert!(matches!(ep.receive(1), ReceiveResult::Blocked));

        // timer_tick marks the wait timed-out and flips the thread to
        // Ready BEFORE the post-lock IPC purge unlinks it.
        tcb(1, |t| {
            t.state = ThreadState::Ready;
            t.generation = 7;
        });

        match ep.send(0, MessageRegisters::one_word(9, 42), 0xAB) {
            SendResult::Blocked => {}
            SendResult::Delivered { receiver_idx, .. } => {
                panic!("delivered to woken slot {receiver_idx}");
            }
            SendResult::PeerDead => panic!("endpoint is not dead-latched"),
        }
        assert_eq!(ep.recv_head(), None);
        assert_eq!(links(1), (None, None));
        assert_eq!(ep.send_head(), Some(0));
    }

    /// Mirror image on the send queue: a sender that died queued must be
    /// dropped by receive(), which then blocks the receiver.
    #[test]
    fn recv_drops_dying_send_waiter() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();

        assert!(matches!(
            ep.send(0, MessageRegisters::one_word(1, 77), 0),
            SendResult::Blocked
        ));
        assert_eq!(ep.send_head(), Some(0));
        tcb(0, |t| t.dying = true);

        match ep.receive(1) {
            ReceiveResult::Blocked => {}
            ReceiveResult::Received { sender_idx, .. } => {
                panic!("received from dying slot {sender_idx}");
            }
        }
        assert_eq!(ep.send_head(), None);
        assert_eq!(links(0), (None, None));
        assert_eq!(ep.recv_head(), Some(1), "receiver must queue, not return");
        assert_eq!(tcb(1, |t| t.state), ThreadState::BlockedOnReceive);
    }

    /// Recycled-slot variant on the send queue: the queued sender's TCB
    /// was freed and re-bound (generation bump + Ready state) — the link
    /// still names idx but the waiter is gone.
    #[test]
    fn recv_drops_recycled_send_waiter() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();

        assert!(matches!(
            ep.send(0, MessageRegisters::one_word(1, 77), 0),
            SendResult::Blocked
        ));
        tcb(0, |t| {
            t.state = ThreadState::Ready;
            t.generation = 3;
        });

        assert!(matches!(ep.receive(1), ReceiveResult::Blocked));
        assert_eq!(ep.send_head(), None);
        assert_eq!(links(0), (None, None));
    }

    /// Deliberate exception: the fault-report arm parks a queued sender
    /// as `Faulted` — its send stays legitimately queued and must still
    /// be delivered (the supervisor's receive collects the report).
    #[test]
    fn faulted_queued_sender_still_delivers() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();

        assert!(matches!(
            ep.send(0, MessageRegisters::one_word(2, 0xDEAD), 0),
            SendResult::Blocked
        ));
        // handle_user_fault's Blocked arm parks the thread mid-queue.
        set_state(0, ThreadState::Faulted);

        match ep.receive(1) {
            ReceiveResult::Received {
                sender_idx,
                message,
            } => {
                assert_eq!(sender_idx, 0);
                assert_eq!(message.words[0], 0xDEAD);
            }
            ReceiveResult::Blocked => panic!("faulted queued sender must deliver"),
        }
        let peer = ep.take_last_received().expect("popped peer receipt");
        assert_eq!(peer.idx, 0);
        assert_eq!(peer.generation, 0);
    }

    /// Mid-queue staleness: a stale entry NOT at the head must also be
    /// dropped when it reaches the head — link order survives the drop.
    #[test]
    fn stale_midqueue_entry_dropped_in_order() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();

        // Three senders queue FIFO: 0, 1, 2.
        for (i, w) in [(0usize, 10u64), (1, 11), (2, 12)] {
            assert!(matches!(
                ep.send(i, MessageRegisters::one_word(3, w), 0),
                SendResult::Blocked
            ));
        }
        // Middle waiter wakes (timeout) but its purge has not run yet.
        set_state(1, ThreadState::Ready);

        // First receive pops live head 0.
        match ep.receive(5) {
            ReceiveResult::Received {
                sender_idx,
                message,
            } => {
                assert_eq!(sender_idx, 0);
                assert_eq!(message.words[0], 10);
            }
            ReceiveResult::Blocked => panic!("head sender must deliver"),
        }
        // Second receive: stale middle entry reached the head — dropped,
        // delivery continues to 2.
        match ep.receive(6) {
            ReceiveResult::Received {
                sender_idx,
                message,
            } => {
                assert_eq!(sender_idx, 2, "stale mid-queue entry must be skipped");
                assert_eq!(message.words[0], 12);
            }
            ReceiveResult::Blocked => panic!("live tail sender must deliver"),
        }
        assert_eq!(ep.send_head(), None);
        assert_eq!(links(1), (None, None));
    }

    // ── Enqueue-side guards ─────────────────────────────────────────────

    /// The intrusive wait links are shared across every IPC queue — a
    /// thread already linked must never be pushed a second time (a second
    /// link would splice two queues into one corrupted list).
    #[test]
    fn push_refuses_already_linked_thread() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();

        assert!(matches!(ep.receive(1), ReceiveResult::Blocked));
        // Thread 1 is the recv-queue singleton head: both links None.
        // Pushing it onto the send queue must be refused — the recv link
        // survives intact and the send queue stays empty.
        ep.push_send(1);
        assert_eq!(ep.send_head(), None, "linked thread must not double-queue");
        assert_eq!(ep.recv_head(), Some(1), "original queue intact");

        // A live queued waiter still delivers normally afterwards.
        match ep.send(0, MessageRegisters::one_word(4, 55), 0) {
            SendResult::Delivered { receiver_idx, .. } => assert_eq!(receiver_idx, 1),
            SendResult::Blocked => panic!("live waiter must deliver"),
            SendResult::PeerDead => panic!("endpoint is not dead-latched"),
        }
    }

    /// A dying thread must never be (re-)enqueued.
    #[test]
    fn push_refuses_dying_thread() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();

        tcb(1, |t| t.dying = true);
        ep.push_recv(1);
        assert_eq!(ep.recv_head(), None);
        assert_eq!(links(1), (None, None));
    }

    /// `push_recv_if_waiter`: a popped peer requeues only while the slot
    /// still names the same live waiter — a generation bump (slot
    /// recycle) or state change between pop and requeue refuses.
    #[test]
    fn requeue_if_waiter_gates_on_generation_and_state() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();

        assert!(matches!(ep.receive(1), ReceiveResult::Blocked));
        let peer = ep.pop_recv().expect("live waiter pops");
        assert_eq!(peer.idx, 1);

        // Still the same live waiter: requeue succeeds.
        assert!(ep.push_recv_if_waiter(peer));
        assert_eq!(ep.recv_head(), Some(1));

        // Pop again, then simulate slot turnover (generation bump).
        let peer = ep.pop_recv().expect("live waiter pops again");
        tcb(1, |t| t.generation = 9);
        assert!(
            !ep.push_recv_if_waiter(peer),
            "turned-over slot must not be re-linked"
        );
        assert_eq!(ep.recv_head(), None);

        // Same generation but no longer a waiter (woke elsewhere).
        let peer2 = PoppedPeer {
            idx: 2,
            generation: 0,
        };
        tcb(2, |t| t.state = ThreadState::Ready);
        assert!(!ep.push_recv_if_waiter(peer2));
        assert_eq!(ep.recv_head(), None);

        // Send-side twin: queued Faulted fault-report senders requeue.
        assert!(matches!(
            ep.send(3, MessageRegisters::one_word(5, 6), 0),
            SendResult::Blocked
        ));
        let speer = ep.pop_send().expect("live sender pops");
        set_state(3, ThreadState::Faulted);
        assert!(ep.push_send_if_waiter(speer), "Faulted sender requeues");
        let speer = ep.pop_send().expect("sender pops again");
        tcb(3, |t| t.dying = true);
        assert!(!ep.push_send_if_waiter(speer), "dying sender refused");
    }

    // ── Notification wait-queue ──────────────────────────────────────────

    /// A notification waiter that died linked is dropped by signal(); the
    /// word is retained for the next live waiter (never a dead wake).
    #[test]
    fn notification_signal_skips_dying_waiter() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut n = Notification::new();

        assert_eq!(n.wait(2), None, "empty word blocks the waiter");
        assert_eq!(tcb(2, |t| t.state), ThreadState::BlockedOnNotification);
        tcb(2, |t| t.dying = true);

        assert_eq!(
            n.signal(0x10),
            None,
            "stale head must be dropped, not woken"
        );
        assert_eq!(links(2), (None, None));

        // The word survived the drop — a later live waiter collects it.
        assert_eq!(n.wait(3), Some(0x10));
    }

    /// A dying thread is never enqueued on a notification wait-queue —
    /// and, post-apex-parity, `wait()` refuses BEFORE the park: the
    /// eligibility gate reports an empty word rather than stranding a
    /// thread in BlockedOnNotification with no link behind it.
    #[test]
    fn notification_wait_refuses_dying_thread() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut n = Notification::new();

        tcb(4, |t| t.dying = true);
        assert_eq!(n.wait(4), Some(0), "refused wait reports empty word");
        assert_ne!(
            tcb(4, |t| t.state),
            ThreadState::BlockedOnNotification,
            "refused wait must not park the thread"
        );
        assert_eq!(links(4), (None, None));
        // Nothing queued: a signal must not return the dying thread.
        assert_eq!(n.signal(0x1), None);
    }

    // ── Guaranteed unlink: the CAP_SPACE purge walk ─────────────────────

    /// `remove_thread_from_ipc_queues` — the exact walk delete_thread,
    /// SYS_TCB_SUSPEND, SYS_PROCESS_EXIT and the IPC-timeout purge all
    /// funnel through — must unlink a waiter from a REGISTERED endpoint
    /// so a later send blocks rather than delivering into the dead slot.
    #[test]
    fn capspace_purge_unlinks_registered_endpoint_waiter() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let ep_id = install_global_endpoint();

        // Thread 1 waits on the registered endpoint.
        {
            let mut space = CAP_SPACE.lock();
            let ep = space.endpoint_mut(ep_id).expect("endpoint object");
            assert!(matches!(ep.receive(1), ReceiveResult::Blocked));
            assert_eq!(ep.recv_head(), Some(1));
        }

        // The delete/park/reap purge path — no scheduler locks held.
        crate::cap::space::remove_thread_from_ipc_queues(1);

        {
            let mut space = CAP_SPACE.lock();
            let ep = space.endpoint_mut(ep_id).expect("endpoint object");
            assert_eq!(ep.recv_head(), None, "purge must unlink the waiter");
            assert_eq!(links(1), (None, None));
            // And a later send finds no stale slot to trip on.
            assert!(matches!(
                ep.send(0, MessageRegisters::one_word(8, 99), 0),
                SendResult::Blocked
            ));
        }
    }

    /// The purge walks notification wait-queues too — a waiter on a
    /// registered notification object is unlinked.
    #[test]
    fn capspace_purge_unlinks_notification_waiter() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        let mut space = CAP_SPACE.lock();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        *space = EMPTY;
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        let ut = UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 20, 5);
        let ut_handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle),
            )
            .expect("untyped cap");
        let n_cap = space
            .retype_into_slot(
                root,
                ut_handle.id,
                CapRights::ALL,
                2,
                CapType::Notification,
                6,
                1,
            )
            .expect("notification retype");
        let n_id = n_cap.object_ref;

        {
            let n = space.notification_mut(n_id).expect("notification object");
            assert_eq!(n.wait(2), None);
        }
        drop(space);
        crate::cap::space::remove_thread_from_ipc_queues(2);

        let mut space = CAP_SPACE.lock();
        let n = space.notification_mut(n_id).expect("notification object");
        // The waiter is gone: signal retains the word for the next waiter.
        assert_eq!(n.signal(0x40), None);
        assert_eq!(n.wait(3), Some(0x40));
        assert_eq!(links(2), (None, None));
    }

    /// Sanity pin for `scheduler::delete_thread`'s facade contract: the
    /// production version unconditionally runs the same purge the tests
    /// above drive directly (kernel/src/sched/scheduler.rs — the
    /// `remove_thread_from_ipc_queues` call precedes slot teardown).
    #[test]
    fn purge_then_send_blocks_cleanly() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let ep_id = install_global_endpoint();

        {
            let mut space = CAP_SPACE.lock();
            let ep = space.endpoint_mut(ep_id).expect("endpoint object");
            assert!(matches!(ep.receive(1), ReceiveResult::Blocked));
        }
        // delete-thread ordering, verbatim: dying mark THEN purge.
        tcb(1, |t| t.dying = true);
        crate::cap::space::remove_thread_from_ipc_queues(1);
        {
            let mut space = CAP_SPACE.lock();
            let ep = space.endpoint_mut(ep_id).expect("endpoint object");
            assert_eq!(ep.recv_head(), None);
        }
        let _ = scheduler::delete_thread(1);
    }

    // ── Apex-merge residuals ─────────────────────────────────────────

    /// `ipc_timed_out` is set by timer_tick BEFORE the CAP_SPACE purge
    /// runs — inside that window the waiter is stale even though its
    /// state is still BlockedOn*. The apex fix added the flag to
    /// `is_live_waiter`: pops drop such entries and the gated pushes /
    /// requeues refuse them.
    #[test]
    fn timed_out_waiter_dropped_and_refused() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();

        // Recv side: a waiter flagged timed-out mid-wait is dropped at
        // pop and its send queues instead.
        assert!(matches!(ep.receive(1), ReceiveResult::Blocked));
        tcb(1, |t| t.ipc_timed_out = true);
        match ep.send(0, MessageRegisters::one_word(6, 7), 0) {
            SendResult::Blocked => {}
            SendResult::Delivered { receiver_idx, .. } => {
                panic!("delivered to timed-out slot {receiver_idx}");
            }
            SendResult::PeerDead => panic!("endpoint is not dead-latched"),
        }
        assert_eq!(ep.recv_head(), None);
        assert_eq!(links(1), (None, None));

        // Send side mirror: timed-out sender is dropped by receive().
        // Sender 0 is still legitimately queued from the first half, so
        // it delivers first; only then does the stale head surface.
        assert!(matches!(
            ep.send(2, MessageRegisters::one_word(6, 8), 0),
            SendResult::Blocked
        ));
        tcb(2, |t| t.ipc_timed_out = true);
        match ep.receive(4) {
            ReceiveResult::Received { sender_idx, .. } => assert_eq!(sender_idx, 0),
            ReceiveResult::Blocked => panic!("live queued sender must deliver"),
        }
        assert!(matches!(ep.receive(5), ReceiveResult::Blocked));
        assert_eq!(ep.send_head(), None);
        assert_eq!(links(2), (None, None));

        // Enqueue side: a flagged thread can never be pushed, and the
        // generation-gated requeue refuses it even at matching gen.
        let mut ep2 = IpcEndpoint::new();
        tcb(3, |t| {
            t.state = ThreadState::BlockedOnReceive;
            t.ipc_timed_out = true;
        });
        ep2.push_recv(3);
        assert_eq!(ep2.recv_head(), None, "timed-out waiter refused at push");
        assert!(!ep2.push_recv_if_waiter(PoppedPeer {
            idx: 3,
            generation: 0
        }));
        assert_eq!(links(3), (None, None));
    }

    /// Notification `wait()` on a thread carrying stale intrusive links
    /// must never strand it in BlockedOnNotification unlinked —
    /// notification waits arm no IPC timeout, so that shape would hang
    /// forever. SEC-15 supersedes the L03 refusal: a RUNNING thread
    /// cannot hold a live wait-queue link, so residue is repaired
    /// (`remove_thread` when this queue owns it) then drained
    /// (`begin_ipc_wait`) and the thread parks LINKED — reachable, never
    /// refused into a bounded spurious wake.
    #[test]
    fn notification_wait_with_stale_links_returns_empty() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut n = Notification::new();

        // Simulate a stale mid-list link on some other queue: thread 5's
        // links name neighbours without this notification owning them.
        tcb(5, |t| {
            t.prev_blocked = Some(0);
            t.next_blocked = Some(1);
        });
        // The residue is drained and the thread parks normally — a
        // linked BlockedOnNotification waiter the signal path can reach.
        assert_eq!(n.wait(5), None);
        assert_eq!(
            tcb(5, |t| t.state),
            ThreadState::BlockedOnNotification,
            "repaired wait must park the thread"
        );
        assert_eq!(
            links(5),
            (None, None),
            "dead residue links drained at park entry"
        );

        // The waiter is deliverable — the wedge case is closed.
        assert_eq!(
            n.signal(0x80),
            Some(PoppedPeer {
                idx: 5,
                generation: 0
            })
        );
        assert_eq!(links(5), (None, None));

        // The signalled word is retained for the next waiter: a clean
        // thread receives it directly without parking.
        assert_eq!(n.wait(6), Some(0x80));
        assert_eq!(
            tcb(6, |t| t.state),
            ThreadState::Ready,
            "a satisfied wait must not park the thread"
        );
    }

    // ── L03-IPC stale-frame head-of-line (lane07 registry block) ───────

    /// Minimal saved-frame stand-in: the kernel reads `rax` off the parked
    /// thread's `SyscallFrame` to run the wait-identity check; the host
    /// model needs only that one word. Pointed to via
    /// `TestTcb::syscall_frame` exactly like production.
    #[repr(C)]
    struct FakeSavedFrame {
        rax: u64,
    }

    /// The frame read under an already-held TCB lock — mirrors the
    /// kernel's `&*(tcb.syscall_frame as *const SyscallFrame)` inside the
    /// same `with_tcb_mut` hold.
    fn saved_rax_locked(t: &TestTcb) -> Option<u64> {
        if t.syscall_frame == 0 {
            None
        } else {
            Some(unsafe { (*(t.syscall_frame as *const FakeSavedFrame)).rax })
        }
    }

    /// Faithful replica of the validated pop loop the SYS_SEND and
    /// SYS_CALL arms in `kernel/src/syscall/mod.rs` now run: pop, apply
    /// the slot gates plus `placement::recv_wait_frame_live` on the saved
    /// frame, DROP failures (the pop already unlinked them — never
    /// re-link), retry the next waiter. The facade has no `pending_ipc`,
    /// so that one sub-gate is absent here; every other gate and the
    /// predicate are the production ones. Bounds match (`MAX_THREADS`).
    fn pop_live_receiver(ep: &mut IpcEndpoint) -> Option<PoppedPeer> {
        let mut stale_pops = 0usize;
        loop {
            let peer = ep.pop_recv()?;
            let live = tcb(peer.idx, |t| {
                if t.generation != peer.generation
                    || t.dying
                    || t.ipc_timed_out
                    || t.state != ThreadState::BlockedOnReceive
                {
                    return false;
                }
                crate::placement::recv_wait_frame_live(
                    saved_rax_locked(t),
                    crate::syscall::abi::SYS_RECV,
                    crate::syscall::abi::SYS_REPLY_RECV,
                )
            });
            if live {
                return Some(peer);
            }
            stale_pops += 1;
            assert!(stale_pops <= MAX_THREADS, "stale-pop retry bound exceeded");
        }
    }

    /// THE lane07-reported head-of-line bug: a recv-queue head whose saved
    /// frame no longer decodes the receive that queued it — same
    /// generation, still `BlockedOnReceive`, not dying, not timed out —
    /// must be DROPPED at pop so the valid waiter behind it receives the
    /// message. Before the frame gate, this exact shape survived every
    /// slot check and the delivery-failure arm requeued it, so each later
    /// SYS_CALL re-popped the same dead head and failed — the observed
    /// `[SYSCALL] SYS_CALL: stale receiver frame` loop that starved
    /// `vfs_server` / `virtio_blk_driver` behind the registry endpoint.
    ///
    /// Scenario provenance: thread 1 parked via SYS_RECV; its wait was
    /// later consumed by a reply edge (re-parked in a SYS_CALL
    /// reply-wait, still `BlockedOnReceive`) while the recv-queue link
    /// was never removed — residual linkage. Generation and state alone
    /// cannot see it; only the frame does.
    #[test]
    fn stale_recv_head_dropped_valid_waiter_delivers() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();

        // Two receivers park FIFO (queue: 1 -> 2), each carrying a saved
        // frame that decodes the receive syscall it parked inside.
        let f_recv1 = FakeSavedFrame {
            rax: crate::syscall::abi::SYS_RECV,
        };
        let f_recv2 = FakeSavedFrame {
            rax: crate::syscall::abi::SYS_REPLY_RECV,
        };
        assert!(matches!(ep.receive(1), ReceiveResult::Blocked));
        tcb(1, |t| t.syscall_frame = &f_recv1 as *const _ as u64);
        assert!(matches!(ep.receive(2), ReceiveResult::Blocked));
        tcb(2, |t| t.syscall_frame = &f_recv2 as *const _ as u64);
        assert_eq!(ep.recv_head(), Some(1));

        // Thread 1's receive wait ends on another edge and it re-parks in
        // a SYS_CALL reply-wait — the saved frame now decodes SYS_CALL —
        // while the endpoint recv-queue link is left behind. Every slot
        // gate still passes (same generation, still BlockedOnReceive).
        let f_call1 = FakeSavedFrame {
            rax: crate::syscall::abi::SYS_CALL,
        };
        tcb(1, |t| t.syscall_frame = &f_call1 as *const _ as u64);

        // The pop loop must drop the stale head and reach thread 2 —
        // i.e. the valid waiter's delivery proceeds past the zombie.
        let peer =
            pop_live_receiver(&mut ep).expect("valid waiter behind stale head must be reached");
        assert_eq!(peer.idx, 2, "message must reach the live waiter");
        assert_eq!(
            ep.recv_head(),
            None,
            "stale head unlinked AND live tail consumed"
        );
        assert_eq!(links(1), (None, None), "dropped zombie's links cleared");
        assert_eq!(
            tcb(1, |t| t.state),
            ThreadState::BlockedOnReceive,
            "the zombie's REAL wait is untouched — it completes on its own edge"
        );
    }

    /// The complementary half: a popped receiver that is STILL the same
    /// live wait — generation, state, links clear AND a frame decoding
    /// its receive — must requeue through the gated helper contract, not
    /// be dropped. Only the frame/slot shift refuses.
    #[test]
    fn live_waiter_requeues_only_frame_stale_refuses() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();

        let f_recv = FakeSavedFrame {
            rax: crate::syscall::abi::SYS_RECV,
        };
        assert!(matches!(ep.receive(1), ReceiveResult::Blocked));
        tcb(1, |t| t.syscall_frame = &f_recv as *const _ as u64);

        // Replica of `requeue_ipc_receiver`'s gate in syscall/mod.rs —
        // the same predicates, including the frame check, in the same
        // order under one TCB hold.
        let requeue_admits = |peer: PoppedPeer| -> bool {
            tcb(peer.idx, |t| {
                if !(t.generation == peer.generation
                    && t.state == ThreadState::BlockedOnReceive
                    && !t.dying
                    && !t.ipc_timed_out
                    && t.prev_blocked.is_none()
                    && t.next_blocked.is_none())
                {
                    return false;
                }
                crate::placement::recv_wait_frame_live(
                    saved_rax_locked(t),
                    crate::syscall::abi::SYS_RECV,
                    crate::syscall::abi::SYS_REPLY_RECV,
                )
            })
        };

        let peer = ep.pop_recv().expect("live waiter pops");
        assert!(
            requeue_admits(peer),
            "still-live waiter must pass the requeue gate"
        );
        assert!(ep.push_recv_if_waiter(peer), "endpoint re-links it");
        assert_eq!(ep.recv_head(), Some(1));

        // Pop it again, shift the frame (wait ended on another edge, link
        // residue left), and the SAME gate must now refuse the requeue.
        let peer = ep.pop_recv().expect("waiter pops again");
        let f_call = FakeSavedFrame {
            rax: crate::syscall::abi::SYS_CALL,
        };
        tcb(1, |t| t.syscall_frame = &f_call as *const _ as u64);
        assert!(
            !requeue_admits(peer),
            "frame-stale waiter must fail the requeue gate — re-linking was the poison"
        );
    }

    /// The wait-identity predicate itself, pinned against the real
    /// syscall-number constants.
    #[test]
    fn recv_wait_frame_live_classifier() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use crate::placement::recv_wait_frame_live as live;
        use crate::syscall::abi::{SYS_CALL, SYS_RECV, SYS_REPLY_RECV, SYS_SEND};

        assert!(live(Some(SYS_RECV), SYS_RECV, SYS_REPLY_RECV));
        assert!(live(Some(SYS_REPLY_RECV), SYS_RECV, SYS_REPLY_RECV));
        assert!(
            !live(Some(SYS_CALL), SYS_RECV, SYS_REPLY_RECV),
            "a SYS_CALL reply-wait frame is NOT this queue's receive waiter"
        );
        assert!(
            !live(Some(SYS_SEND), SYS_RECV, SYS_REPLY_RECV),
            "a send-frame residue is NOT a receive waiter"
        );
        assert!(
            !live(None, SYS_RECV, SYS_REPLY_RECV),
            "no saved frame => residual linkage, never a live wait"
        );
        // A genuinely queued receiver mid-park is the positive pair: the
        // head-of-line test above composes both halves.
    }

    // ── L03-IPC send-side stale-frame (the symmetric residual link) ──

    /// Mirror of `queued_sender_frame_live` in `kernel/src/syscall/mod.rs`
    /// — the wait-identity gate for a send-queue waiter. `BlockedOnSend`
    /// requires a saved frame decoding SYS_SEND/SYS_CALL; `Faulted` is the
    /// documented fault-report exemption; any other state is stale. The
    /// production gate additionally passes a RUNNING `BlockedOnSend`
    /// entry (`active_on_cpu` set — the fault arm's mid-park window);
    /// the facade's `TestTcb` has no `active_on_cpu`, so the replica
    /// covers only the genuinely-blocked case, which is the gate's whole
    /// reason to exist.
    fn sender_frame_live(t: &TestTcb) -> bool {
        match t.state {
            ThreadState::BlockedOnSend => crate::placement::send_wait_frame_live(
                saved_rax_locked(t),
                crate::syscall::abi::SYS_SEND,
                crate::syscall::abi::SYS_CALL,
            ),
            ThreadState::Faulted => true,
            _ => false,
        }
    }

    /// Mirror of `queued_sender_is_call` — the reply-pair gate: only a
    /// genuinely-blocked `BlockedOnSend` waiter whose frame still decodes
    /// `SYS_CALL` may be transitioned into a reply wait. (The production
    /// gate also requires `active_on_cpu.is_none()`; every facade Tcb
    /// models a parked thread.)
    fn sender_is_call(t: &TestTcb) -> bool {
        t.state == ThreadState::BlockedOnSend
            && t.syscall_frame != 0
            && saved_rax_locked(t) == Some(crate::syscall::abi::SYS_CALL)
    }

    /// Faithful replica of the validated send-pop loop the SYS_RECV and
    /// SYS_REPLY_RECV arms in `kernel/src/syscall/mod.rs` now run — the
    /// send-side twin of `pop_live_receiver` above: pop, apply the slot
    /// gates plus `sender_frame_live` on the saved frame, DROP failures
    /// (the pop already unlinked them — never re-link), retry the next
    /// waiter. Bounds match (`MAX_THREADS`).
    fn pop_live_sender(ep: &mut IpcEndpoint) -> Option<PoppedPeer> {
        let mut stale_pops = 0usize;
        loop {
            let peer = ep.pop_send()?;
            let live = tcb(peer.idx, |t| {
                if t.generation != peer.generation || t.dying {
                    return false;
                }
                sender_frame_live(t)
            });
            if live {
                return Some(peer);
            }
            stale_pops += 1;
            assert!(stale_pops <= MAX_THREADS, "stale-pop retry bound exceeded");
        }
    }

    /// THE symmetric send-side head-of-line bug: a send-queue head whose
    /// saved frame no longer decodes the send/call that queued it — same
    /// generation, still `BlockedOnSend`, not dying, not timed out —
    /// must be DROPPED at pop so the valid sender behind it is reached.
    /// Without the frame gate this exact shape survives every slot
    /// check: it is delivered with stale `ipc_message` payload, or
    /// worse — if the residue decodes `SYS_CALL` — `reply_wait::begin`
    /// re-pairs it to a server it never called (the unauthorized
    /// pairing `belongs_to` was built to refuse but the delivery path
    /// manufactured anyway).
    ///
    /// Scenario provenance: thread 1 parked via SYS_SEND; a stale wake
    /// ended that wait on another edge and the thread re-parked into a
    /// receive wait on another endpoint — its saved frame now decodes
    /// SYS_RECV — while a racing state write left `BlockedOnSend` and
    /// the send-queue link behind. Every slot gate still passes; only
    /// the frame sees the wait is over.
    #[test]
    fn stale_send_head_dropped_valid_sender_delivers() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();

        // Two senders park FIFO (queue: 1 -> 2), each carrying a saved
        // frame that decodes the send-family wait it parked inside —
        // sender 1's reads rax=0: the SYS_SEND blocked arm pre-writes the
        // wake result over a queued waiter's frame (PLAN-PHASE10 10.2).
        let f_send1 = FakeSavedFrame { rax: 0 };
        let f_call2 = FakeSavedFrame {
            rax: crate::syscall::abi::SYS_CALL,
        };
        assert!(matches!(
            ep.send(1, MessageRegisters::one_word(7, 111), 0),
            SendResult::Blocked
        ));
        tcb(1, |t| t.syscall_frame = &f_send1 as *const _ as u64);
        assert!(matches!(
            ep.send(2, MessageRegisters::one_word(7, 222), 0),
            SendResult::Blocked
        ));
        tcb(2, |t| t.syscall_frame = &f_call2 as *const _ as u64);
        assert_eq!(ep.send_head(), Some(1));

        // Thread 1's send wait ends on another edge; it re-parks into a
        // receive wait elsewhere — saved frame now decodes SYS_RECV —
        // while the endpoint send-queue link is left behind and a racing
        // write left the state field reading BlockedOnSend. Generation
        // and state alone cannot see it; only the frame does.
        let f_recv1 = FakeSavedFrame {
            rax: crate::syscall::abi::SYS_RECV,
        };
        tcb(1, |t| t.syscall_frame = &f_recv1 as *const _ as u64);

        // The pop loop must drop the stale head and reach thread 2 —
        // i.e. the receive proceeds past the zombie instead of failing
        // on a dead slot or misdelivering its residue.
        let peer =
            pop_live_sender(&mut ep).expect("valid sender behind stale head must be reached");
        assert_eq!(peer.idx, 2, "delivery must reach the live sender");
        assert_eq!(
            ep.send_head(),
            None,
            "stale head unlinked AND live tail consumed"
        );
        assert_eq!(links(1), (None, None), "dropped zombie's links cleared");
        assert_eq!(
            tcb(1, |t| t.state),
            ThreadState::BlockedOnSend,
            "the zombie's real wait state is untouched — it completes on its own edge"
        );
        // And the reply-pair gate never armed it to a server: a stale
        // SYS_RECV frame can never decode a CALL.
        assert!(!tcb(1, |t| sender_is_call(t)));
        assert!(tcb(2, |t| sender_is_call(t)));
    }

    /// Deliberate exception — the send-side twin of
    /// `faulted_queued_sender_still_delivers`, narrowed to the frame
    /// gate: a `Faulted` parked fault-report sender carries pre-fault
    /// frame residue (here: a SYS_RECV frame), which is NOT wait
    /// identity — the gate must not drop it, and the delivery must still
    /// never reply-pair it even when the residue decodes SYS_CALL.
    #[test]
    fn faulted_queued_sender_frame_residue_still_delivers_never_pairs() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();

        assert!(matches!(
            ep.send(0, MessageRegisters::one_word(2, 0xFA07), 0),
            SendResult::Blocked
        ));
        // handle_user_fault's Blocked arm parks the thread mid-queue;
        // its saved frame is whatever the last pre-fault syscall left —
        // here a SYS_RECV residue that would fail the BlockedOnSend gate.
        set_state(0, ThreadState::Faulted);
        let f_residue = FakeSavedFrame {
            rax: crate::syscall::abi::SYS_RECV,
        };
        tcb(0, |t| t.syscall_frame = &f_residue as *const _ as u64);

        let peer = pop_live_sender(&mut ep).expect("Faulted parked sender must still be reached");
        assert_eq!(peer.idx, 0);
        assert_eq!(ep.send_head(), None);
        // The frame gate's other half: a Faulted entry is never a CALL
        // client — even if its residue had decoded SYS_CALL, the state
        // half of the pair gate refuses the reply pairing.
        assert!(!tcb(0, |t| sender_is_call(t)));

        // Same pin with the strongest adversarial residue: a stale
        // SYS_CALL frame on the Faulted entry still must not pair.
        let mut ep2 = IpcEndpoint::new();
        assert!(matches!(
            ep2.send(3, MessageRegisters::one_word(2, 0xCA11), 0),
            SendResult::Blocked
        ));
        set_state(3, ThreadState::Faulted);
        let f_call_residue = FakeSavedFrame {
            rax: crate::syscall::abi::SYS_CALL,
        };
        tcb(3, |t| t.syscall_frame = &f_call_residue as *const _ as u64);
        let peer = pop_live_sender(&mut ep2).expect("Faulted sender reached");
        assert_eq!(peer.idx, 3);
        assert!(
            !tcb(3, |t| sender_is_call(t)),
            "a Faulted sender with a stale SYS_CALL frame must never be reply-paired"
        );
    }

    /// The send-queue requeue gate (replica of `requeue_ipc_sender`):
    /// a popped sender requeues only while generation, links, liveness
    /// AND the frame identity all still hold — a `BlockedOnSend` entry
    /// whose frame went stale is never re-linked (the requeue half of
    /// the residual-link poison).
    #[test]
    fn send_requeue_admits_live_frame_stale_refuses() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();

        let f_send = FakeSavedFrame {
            rax: crate::syscall::abi::SYS_SEND,
        };
        assert!(matches!(
            ep.send(1, MessageRegisters::one_word(4, 33), 0),
            SendResult::Blocked
        ));
        tcb(1, |t| t.syscall_frame = &f_send as *const _ as u64);

        // Replica of the requeue_ipc_sender gate — same predicates in
        // the same order under one TCB hold.
        let requeue_admits = |peer: PoppedPeer| -> bool {
            tcb(peer.idx, |t| {
                t.generation == peer.generation
                    && !t.dying
                    && !t.ipc_timed_out
                    && t.prev_blocked.is_none()
                    && t.next_blocked.is_none()
                    && sender_frame_live(t)
            })
        };

        let peer = ep.pop_send().expect("live sender pops");
        assert!(
            requeue_admits(peer),
            "still-live send waiter must pass the requeue gate"
        );
        assert!(ep.push_send_if_waiter(peer), "endpoint re-links it");
        assert_eq!(ep.send_head(), Some(1));

        // Pop again, shift the frame — wait ended on another edge, link
        // residue left — and the SAME gate must refuse the requeue.
        let peer = ep.pop_send().expect("sender pops again");
        let f_recv = FakeSavedFrame {
            rax: crate::syscall::abi::SYS_RECV,
        };
        tcb(1, |t| t.syscall_frame = &f_recv as *const _ as u64);
        assert!(
            !requeue_admits(peer),
            "frame-stale sender must fail the requeue gate — re-linking was the poison"
        );
    }

    /// The send-side wait-identity predicate itself, pinned against the
    /// real syscall-number constants.
    #[test]
    fn send_wait_frame_live_classifier() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use crate::placement::send_wait_frame_live as live;
        use crate::syscall::abi::{SYS_CALL, SYS_RECV, SYS_REPLY_RECV, SYS_SEND};

        assert!(live(Some(SYS_SEND), SYS_SEND, SYS_CALL));
        assert!(live(Some(SYS_CALL), SYS_SEND, SYS_CALL));
        assert!(
            live(Some(0), SYS_SEND, SYS_CALL),
            "rax=0 IS a live send wait — the SYS_SEND blocked arm \
             pre-writes the wake result over the queued frame (10.2)"
        );
        assert!(
            !live(Some(SYS_RECV), SYS_SEND, SYS_CALL),
            "a SYS_RECV frame is NOT this queue's send waiter"
        );
        assert!(
            !live(Some(SYS_REPLY_RECV), SYS_SEND, SYS_CALL),
            "a reply-recv wait frame is NOT a send waiter"
        );
        assert!(
            !live(None, SYS_SEND, SYS_CALL),
            "no saved frame => residual linkage, never a live wait"
        );
        assert!(
            !live(Some(0xDEAD_BEEF), SYS_SEND, SYS_CALL),
            "arbitrary residue => residual linkage, never a live wait"
        );
        // A genuinely queued sender mid-park is the positive pair: the
        // head-of-line test above composes both halves.
    }
}
