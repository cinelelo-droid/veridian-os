//! Lane-07 (services) — endpoint revoke-drain for parked waiters.
//!
//! THE SYMMETRIC GAP the lane closed: `SYS_CNODE_REVOKE` removes the
//! last capability to an endpoint (or notification) while threads are
//! still parked on the OBJECT. Parked waiters reference the object
//! through the intrusive queue links, not through a capability — so
//! `object_referenced` does not count them, the reclaim pass frees the
//! endpoint, and (before the fix) every parked waiter stayed blocked on
//! a dead letter forever: no cap can resolve to a freed object, so no
//! send/recv/signal could ever arrive. That is the revoke-side twin of
//! the dead-server wedge the lane already fixed for `SYS_TCB_DELETE`
//! (`fail_dead_server_endpoints` / `dead_server_drain`).
//!
//! The fix reuses the same machinery and discipline:
//!   * `IpcEndpoint::object_dead_drain` — invoked by
//!     `free_residual_object` when an endpoint's last live cap is gone —
//!     latches `server_dead`, unlinks EVERY queued sender and parked
//!     receiver, and stamps `SYS_ERR_IPC_PEER_DEAD` where each resume
//!     shape reads it (`pending_send_error` + saved-frame `rax` for
//!     senders, saved-frame `rax` for receivers — the `SYS_RECV` resume
//!     reads the frame when `take_pending_ipc` returns empty).
//!   * `Notification::object_dead_drain` — same unlink+wake for
//!     `BlockedOnNotification` waiters (they arm no timeout, so the
//!     wedge there was strictly unbounded).
//!   * `PENDING_IPC_WAKES` + `drain_ipc_wakes()` — collect-then-unblock:
//!     stamping runs under CAP_SPACE, the generation-gated
//!     `unblock_thread_at_gen` runs only after the lock drops, on every
//!     reclaim entry point (`revoke_cap_in_slot`, `destroy_cspace`,
//!     `destroy_cspace_self_exit`, `destroy_cspace_handle`,
//!     `drain_pending_reclaim`) — error paths included.
//!
//! Two halves, same convention as `lane07_service_lifecycle`:
//!   1. Model/policy tests over the production endpoint, notification,
//!      and cap-space code mounted by `#[path]` — real queues, real
//!      reclaim pass, real drain.
//!   2. Source pins proving the production wiring (the drain call sites
//!      and the post-lock wake) cannot drift.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, CAP_SPACE};
    use crate::ipc::endpoint::{IpcEndpoint, PoppedPeer, ReceiveResult, SendResult};
    use crate::ipc::message::MessageRegisters;
    use crate::mm::pmm::PMM;
    use crate::sched::scheduler::{self, TestTcb, ThreadEntry, MAX_THREADS, THREADS};
    use crate::sched::tcb::ThreadState;
    use crate::syscall::abi::{SyscallFrame, SYS_ERR_IPC_PEER_DEAD};

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

    fn read_src(rel: &str) -> String {
        std::fs::read_to_string(format!("{}/../../../{}", env!("CARGO_MANIFEST_DIR"), rel))
            .unwrap_or_else(|e| panic!("read {rel}: {e}"))
            .replace("\r\n", "\n")
    }

    /// Whitespace-insensitive source pin: strips all whitespace so
    /// formatting drift cannot false-fail a semantic assertion.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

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

    /// Fresh thread table — every slot a live `TestTcb` (Ready, not
    /// dying, generation 0). Same convention as lane03_ipc_stale_queue.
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

    fn links(idx: usize) -> (Option<usize>, Option<usize>) {
        tcb(idx, |t| (t.prev_blocked, t.next_blocked))
    }

    /// Install a saved syscall frame for a parked waiter — the drain
    /// stamps `rax` through this raw pointer exactly as production does
    /// on the real kernel stack.
    fn install_frame(idx: usize, syscall_num: u64) -> *mut SyscallFrame {
        let frame = Box::new(SyscallFrame {
            rax: syscall_num,
            rdx: 0,
            rsi: 0,
            rdi: 0,
            rbx: 0,
            rbp: 0,
            r8: 0,
            r9: 0,
            r10: 0,
            r12: 0,
            r13: 0,
            r14: 0,
            r15: 0,
            user_rsp: 0,
            user_rflags: 0,
            user_rip: 0,
        });
        let ptr = Box::into_raw(frame);
        tcb(idx, |t| t.syscall_frame = ptr as u64);
        ptr
    }

    fn frame_rax(ptr: *mut SyscallFrame) -> u64 {
        unsafe { (*ptr).rax }
    }

    /// Reset the global CAP_SPACE to a fresh root CNode (radix 6) with
    /// its self-cap at slot 0 — the lane03 fixture shape. The global
    /// static is used deliberately: `CapabilitySpace` is ~2.5 MB, so a
    /// `Box::new(EMPTY)` temporary would overflow the test thread's
    /// stack; `*space = EMPTY` on the static memcpys from rodata.
    /// NOTE: the caller must not hold CAP_SPACE while invoking this.
    fn fresh_global_space() -> u64 {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        scheduler::reset_pending_exits();
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        // Wakes queued by an earlier test must not bleed into this one.
        crate::cap::space::drain_ipc_wakes();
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
        root
    }

    /// Install an endpoint cap at `slot` naming endpoint object id 1 —
    /// `test_insert_cap` materializes the object and stamps the live
    /// generation + a CDT root edge, so the cap is revocable through the
    /// real `revoke_cap_in_slot` path.
    fn install_endpoint_cap(space: &mut CapabilitySpace, root: u64, slot: usize) -> u64 {
        space
            .test_insert_cap(
                root,
                slot,
                Capability::new(CapType::Endpoint, CapRights::ALL, 1),
            )
            .expect("endpoint cap insert");
        1
    }

    /// Park `idxs` as queued senders on `ep`, each with a syscall frame
    /// the drain's `rax` stamp lands in.
    fn park_senders(ep: &mut IpcEndpoint, send_idxs: &[usize]) {
        for &idx in send_idxs {
            install_frame(idx, crate::syscall::abi::SYS_SEND);
            assert!(matches!(
                ep.send(idx, MessageRegisters::one_word(7, idx as u64), 0),
                SendResult::Blocked
            ));
        }
    }

    /// Park `idx` as the lone receiver on `ep` (a send queue and a recv
    /// queue never coexist on a live endpoint — `send` delivers to a
    /// parked receiver and `receive` consumes a queued sender).
    fn park_receiver(ep: &mut IpcEndpoint, idx: usize) {
        install_frame(idx, crate::syscall::abi::SYS_RECV);
        assert!(matches!(ep.receive(idx), ReceiveResult::Blocked));
    }

    // ── Real-endpoint drain semantics ───────────────────────────────────

    /// The wedge fix: `object_dead_drain` fails EVERY queued sender with
    /// the typed peer-dead error (both resume shapes — `pending_send_error`
    /// AND the saved frame `rax`), unlinks them all, and latches the
    /// endpoint dead so a later send fails fast instead of queueing onto
    /// a dead letter.
    #[test]
    fn object_dead_drain_fails_parked_senders() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();
        park_senders(&mut ep, &[2, 3]);
        let send_frame2 = tcb(2, |t| t.syscall_frame) as *mut SyscallFrame;
        let send_frame3 = tcb(3, |t| t.syscall_frame) as *mut SyscallFrame;

        let mut woken: heapless::Vec<PoppedPeer, MAX_THREADS> = heapless::Vec::new();
        // Lane-07 (reply-pin split): seed a stale caller-side reply pin
        // on waiter 2 — the drain must consume it (wait-instance
        // residue), while a server-side `reply_thread` obligation is
        // left untouched.
        tcb(2, |t| t.reply_server = Some(9));
        tcb(3, |t| t.reply_thread = Some(9));

        let n = ep.object_dead_drain(SYS_ERR_IPC_PEER_DEAD, &mut woken);
        assert_eq!(n, 2, "both senders collected for wake");
        assert_eq!(woken.len(), 2);
        let woken_idxs: Vec<usize> = woken.iter().map(|p| p.idx).collect();
        for idx in [2, 3] {
            assert!(woken_idxs.contains(&idx), "waiter {idx} must be queued for wake");
        }

        // Typed error lands where each resume shape reads it.
        assert_eq!(tcb(2, |t| t.pending_send_error), Some(SYS_ERR_IPC_PEER_DEAD));
        assert_eq!(tcb(3, |t| t.pending_send_error), Some(SYS_ERR_IPC_PEER_DEAD));
        assert_eq!(frame_rax(send_frame2), SYS_ERR_IPC_PEER_DEAD);
        assert_eq!(frame_rax(send_frame3), SYS_ERR_IPC_PEER_DEAD);
        assert_eq!(tcb(2, |t| t.reply_server), None, "wait-instance pin drained");
        assert_eq!(
            tcb(3, |t| t.reply_thread),
            Some(9),
            "owed-reply obligation survives the unrelated endpoint's drain"
        );

        // Queues die with the object — no link survives.
        assert_eq!(ep.send_head(), None);
        assert_eq!(ep.recv_head(), None);
        for idx in [2, 3] {
            assert_eq!(links(idx), (None, None), "waiter {idx} links cleared");
        }
        assert!(ep.server_dead(), "endpoint latched dead");

        // The post-lock wake is generation-gated through the same
        // unblock helper fail_dead_server_endpoints uses.
        for peer in woken.iter() {
            scheduler::unblock_thread_at_gen(peer.idx, Some(peer.generation));
        }
        for idx in [2, 3] {
            assert_eq!(tcb(idx, |t| t.state), ThreadState::Ready);
        }

        // New sends to the dead-latched endpoint fail fast.
        assert!(matches!(
            ep.send(4, MessageRegisters::one_word(1, 1), 0),
            SendResult::PeerDead
        ));
        assert_eq!(ep.send_head(), None);
    }

    /// The symmetric shape: a lone parked RECEIVER — the headline wedge,
    /// a server parked in `SYS_RECV`/`SYS_REPLY_RECV` on an endpoint
    /// whose last cap was revoked while it slept. The drain stamps the
    /// saved frame `rax` (the recv resume reads the frame when
    /// `take_pending_ipc` returns empty) but never `pending_send_error`
    /// — a stale send error would leak into its next unrelated send.
    #[test]
    fn object_dead_drain_fails_parked_receiver() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();
        park_receiver(&mut ep, 1);
        assert_eq!(ep.last_receiver(), Some(1));
        let recv_frame = tcb(1, |t| t.syscall_frame) as *mut SyscallFrame;

        let mut woken: heapless::Vec<PoppedPeer, MAX_THREADS> = heapless::Vec::new();
        let n = ep.object_dead_drain(SYS_ERR_IPC_PEER_DEAD, &mut woken);
        assert_eq!(n, 1, "the parked receiver is collected");
        assert_eq!(woken[0].idx, 1);

        assert_eq!(frame_rax(recv_frame), SYS_ERR_IPC_PEER_DEAD);
        assert_eq!(tcb(1, |t| t.pending_send_error), None);
        assert_eq!(tcb(1, |t| t.reply_server), None);
        assert_eq!(ep.recv_head(), None);
        assert_eq!(links(1), (None, None));
        assert_eq!(ep.last_receiver(), None, "server mark cleared with the object");
        assert!(ep.server_dead());

        scheduler::unblock_thread_at_gen(woken[0].idx, Some(woken[0].generation));
        assert_eq!(tcb(1, |t| t.state), ThreadState::Ready);
    }

    /// A stale (dying / timed-out) entry mid-queue is still unlinked —
    /// the queue dies with the object, so no link may survive — but it
    /// is NOT stamped or queued for wake: its own delete/timeout path
    /// owns it.
    #[test]
    fn object_dead_drain_unlinks_stale_entries_without_wake() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();
        park_senders(&mut ep, &[0, 1, 2]);
        // Sender 1 is dying mid-drain (the delete path marks `dying`
        // before the IPC-queue purge runs).
        tcb(1, |t| t.dying = true);

        let mut woken: heapless::Vec<PoppedPeer, MAX_THREADS> = heapless::Vec::new();
        let n = ep.object_dead_drain(SYS_ERR_IPC_PEER_DEAD, &mut woken);
        assert_eq!(n, 2, "only live waiters collected");
        let woken_idxs: Vec<usize> = woken.iter().map(|p| p.idx).collect();
        assert!(!woken_idxs.contains(&1), "dying waiter must not be woken");
        assert_eq!(tcb(1, |t| t.pending_send_error), None, "no stamp on dead waiter");
        // But its links were still cleared — the queue cannot outlive
        // the object.
        assert_eq!(links(1), (None, None));
        assert_eq!(ep.send_head(), None);
        assert_eq!(ep.recv_head(), None);
    }

    /// In-flight rendezvous (task case 3): a receiver whose delivery
    /// already committed is OFF the endpoint queue when the object dies
    /// — `send` popped it and the syscall layer staged `pending_ipc`.
    /// The drain neither stamps nor wakes it: its committed delivery
    /// completes normally, and the queued CALL sender it would reply to
    /// waits on `reply_thread` (thread-to-thread), which the receiver's
    /// own death sweep (`fail_dead_ipc_peers`) — not this drain — owns.
    /// What the drain must do here is fail the still-QUEUED waiter.
    #[test]
    fn object_dead_drain_leaves_inflight_delivery_alone() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();
        park_receiver(&mut ep, 1);

        // Sender 2's delivery pops receiver 1 — the rendezvous commits.
        match ep.send(2, MessageRegisters::one_word(9, 0xAB), 0) {
            SendResult::Delivered { receiver_idx, .. } => assert_eq!(receiver_idx, 1),
            _ => panic!("expected delivery to the parked receiver"),
        }
        assert_eq!(
            ep.take_last_delivered().map(|p| p.idx),
            Some(1),
            "the committed pop receipt names the delivered receiver"
        );
        assert_eq!(ep.recv_head(), None, "delivered receiver off the queue");

        // The object dies mid-rendezvous: receiver 1 holds a committed
        // delivery and is not on any queue of this endpoint.
        let mut woken: heapless::Vec<PoppedPeer, MAX_THREADS> = heapless::Vec::new();
        let n = ep.object_dead_drain(SYS_ERR_IPC_PEER_DEAD, &mut woken);
        assert_eq!(n, 0, "no still-queued waiter to fail");
        assert!(woken.is_empty(), "in-flight receiver is never re-failed");
        assert_eq!(tcb(1, |t| t.pending_send_error), None);

        // A waiter that re-parks on the dying object still wedges without
        // the drain — park a fresh receiver and prove the drain finds it.
        park_receiver(&mut ep, 3);
        let mut woken: heapless::Vec<PoppedPeer, MAX_THREADS> = heapless::Vec::new();
        let n = ep.object_dead_drain(SYS_ERR_IPC_PEER_DEAD, &mut woken);
        assert_eq!(n, 1);
        assert_eq!(woken[0].idx, 3);
    }

    // ── Reclaim-path integration (real CAP_SPACE revoke + free) ────────

    /// `revoke_cap_in_slot` on the LAST cap of an endpoint frees the
    /// object AND drains the parked receiver — the headline wedge: a
    /// server parked in `SYS_RECV` on an endpoint whose last cap is
    /// revoked has no sender to lose and no deadline armed; without the
    /// drain it parks forever. The saved frame `rax` is stamped with the
    /// typed error and `drain_ipc_wakes` (generation-gated) flips it
    /// Ready.
    #[test]
    fn revoke_last_cap_drains_parked_receiver() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let root = fresh_global_space();
        {
            let mut space = CAP_SPACE.lock();
            let ep_id = install_endpoint_cap(&mut space, root, 2);
            park_receiver(space.endpoint_mut(ep_id).expect("endpoint object"), 1);
        }
        let recv_frame = tcb(1, |t| t.syscall_frame) as *mut SyscallFrame;

        // The method path stamps + queues the wakes; drain_ipc_wakes is
        // the post-lock half every public entry point runs.
        {
            let mut space = CAP_SPACE.lock();
            assert!(space.revoke_cap_in_slot(root, 2).is_ok());
            assert!(
                !space.test_endpoint_exists(1),
                "last-cap revoke must free the endpoint object"
            );
        }
        assert_eq!(frame_rax(recv_frame), SYS_ERR_IPC_PEER_DEAD);
        assert_eq!(tcb(1, |t| t.pending_send_error), None);
        assert_eq!(links(1), (None, None), "receiver unlinked from dead object");

        crate::cap::space::drain_ipc_wakes();
        assert_eq!(
            tcb(1, |t| t.state),
            ThreadState::Ready,
            "parked receiver must wake with the typed error, never wedge"
        );
    }

    /// Queued senders die with the object too: a sender blocked in
    /// `SYS_SEND`/`SYS_CALL` on a revoked endpoint wakes with
    /// `SYS_ERR_IPC_PEER_DEAD` in both resume slots.
    #[test]
    fn revoke_last_cap_drains_queued_senders() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let root = fresh_global_space();
        {
            let mut space = CAP_SPACE.lock();
            let ep_id = install_endpoint_cap(&mut space, root, 2);
            park_senders(space.endpoint_mut(ep_id).expect("endpoint object"), &[2, 3]);
        }
        let send_frame = tcb(2, |t| t.syscall_frame) as *mut SyscallFrame;

        {
            let mut space = CAP_SPACE.lock();
            assert!(space.revoke_cap_in_slot(root, 2).is_ok());
            assert!(!space.test_endpoint_exists(1));
        }
        assert_eq!(tcb(2, |t| t.pending_send_error), Some(SYS_ERR_IPC_PEER_DEAD));
        assert_eq!(tcb(3, |t| t.pending_send_error), Some(SYS_ERR_IPC_PEER_DEAD));
        assert_eq!(frame_rax(send_frame), SYS_ERR_IPC_PEER_DEAD);
        for idx in [2, 3] {
            assert_eq!(links(idx), (None, None));
        }

        crate::cap::space::drain_ipc_wakes();
        for idx in [2, 3] {
            assert_eq!(
                tcb(idx, |t| t.state),
                ThreadState::Ready,
                "queued sender {idx} must wake, never wedge"
            );
        }
    }

    /// CDT subtree revoke: a derived (copied) endpoint cap dies with its
    /// parent — the object loses its last authority and a queued sender
    /// is still drained. The drain is keyed on OBJECT death, not on
    /// which slot was named.
    #[test]
    fn revoke_parent_subtree_drains_endpoint() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let root = fresh_global_space();
        {
            let mut space = CAP_SPACE.lock();
            let ep_id = install_endpoint_cap(&mut space, root, 2);
            // Derive a child cap into slot 3 — same object, child CDT edge.
            space
                .test_copy_cap(root, 2, 0, 3)
                .expect("copy endpoint cap to slot 3");
            park_senders(space.endpoint_mut(ep_id).expect("endpoint object"), &[4]);
        }

        // Revoking the PARENT kills the whole subtree — slot 3's edge
        // dies too, the endpoint loses its last authority.
        {
            let mut space = CAP_SPACE.lock();
            assert!(space.revoke_cap_in_slot(root, 2).is_ok());
            assert!(
                !space.test_endpoint_exists(1),
                "subtree revoke must free the endpoint (both edges dead)"
            );
            assert!(space.test_slot_cap(root, 3).is_none(), "child cap swept");
        }
        crate::cap::space::drain_ipc_wakes();
        assert_eq!(tcb(4, |t| t.state), ThreadState::Ready);
        assert_eq!(tcb(4, |t| t.pending_send_error), Some(SYS_ERR_IPC_PEER_DEAD));
        assert_eq!(links(4), (None, None));
    }

    /// Non-last revoke: a second INDEPENDENT cap (its own CDT root edge
    /// in a foreign CNode) keeps the object alive — authority removal
    /// must NOT drain a waiter that a surviving cap can still serve.
    #[test]
    fn revoke_non_last_cap_leaves_waiter_parked() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let root = fresh_global_space();
        let foreign;
        {
            let mut space = CAP_SPACE.lock();
            let ep_id = install_endpoint_cap(&mut space, root, 2);
            foreign = space.test_create_cnode(4).expect("foreign CNode");
            let handle = space
                .test_handle_for(CapType::Endpoint, ep_id)
                .expect("live endpoint handle");
            space
                .test_insert_cap(
                    foreign,
                    0,
                    Capability::for_object(CapType::Endpoint, CapRights::ALL, handle),
                )
                .expect("independent foreign endpoint cap");
            park_receiver(space.endpoint_mut(ep_id).expect("endpoint object"), 4);
        }

        // Revoking one of two live edges frees nothing — the parked
        // waiter stays queued and unserved-but-alive (a bounded block,
        // not a wedge: the foreign cap can still reach the object).
        {
            let mut space = CAP_SPACE.lock();
            assert!(space.revoke_cap_in_slot(root, 2).is_ok());
            assert!(
                space.test_endpoint_exists(1),
                "non-last revoke retains the object"
            );
        }
        crate::cap::space::drain_ipc_wakes();
        assert_eq!(tcb(4, |t| t.state), ThreadState::BlockedOnReceive);
        assert_eq!(tcb(4, |t| t.pending_send_error), None);
        {
            let mut space = CAP_SPACE.lock();
            assert_eq!(
                space.endpoint_mut(1).expect("endpoint object").recv_head(),
                Some(4)
            );
        }

        // Now revoke the foreign edge — the LAST authority — and the
        // drain fires.
        {
            let mut space = CAP_SPACE.lock();
            assert!(space.revoke_cap_in_slot(foreign, 0).is_ok());
            assert!(!space.test_endpoint_exists(1));
        }
        crate::cap::space::drain_ipc_wakes();
        assert_eq!(tcb(4, |t| t.state), ThreadState::Ready);
    }

    /// The wake is generation-gated end to end: a waiter whose TCB slot
    /// turned over between the stamp (under CAP_SPACE) and the wake
    /// (after the drop) is refused — `unblock_thread_at_gen` will not
    /// resurrect a recycled slot.
    #[test]
    fn drain_ipc_wakes_is_generation_gated() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let root = fresh_global_space();
        {
            let mut space = CAP_SPACE.lock();
            let ep_id = install_endpoint_cap(&mut space, root, 2);
            park_senders(space.endpoint_mut(ep_id).expect("endpoint object"), &[2, 3]);
            assert!(space.revoke_cap_in_slot(root, 2).is_ok());
        }

        // Slot turnover before the post-lock drain runs: idx 2 is
        // re-bound (new generation, still blocked-looking).
        tcb(2, |t| t.generation = 9);
        crate::cap::space::drain_ipc_wakes();

        assert_eq!(
            tcb(2, |t| t.state),
            ThreadState::BlockedOnSend,
            "stale-generation waiter must not be woken"
        );
        assert_eq!(
            tcb(3, |t| t.state),
            ThreadState::Ready,
            "same-generation waiter wakes"
        );
    }

    /// The public free-fn path — `cap::space::revoke_cap_in_slot(&cap,
    /// cptr)` on the global CAP_SPACE — drains the wakes itself (the
    /// syscall arm needs nothing more). Regression pin for the wiring.
    #[test]
    fn public_revoke_free_fn_wakes_waiters() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let root = fresh_global_space();
        let root_cap = {
            let mut space = CAP_SPACE.lock();
            install_endpoint_cap(&mut space, root, 2);
            {
                let ep = space.endpoint_mut(1).expect("endpoint object");
                park_senders(ep, &[1, 2]);
            }
            space.test_slot_cap(root, 0).expect("root cap")
        };

        assert!(crate::cap::space::revoke_cap_in_slot(&root_cap, 2).is_ok());
        // The free fn already ran drain_ipc_wakes — no second call needed.
        for idx in [1, 2] {
            assert_eq!(tcb(idx, |t| t.state), ThreadState::Ready);
        }
        assert_eq!(tcb(2, |t| t.pending_send_error), Some(SYS_ERR_IPC_PEER_DEAD));
        {
            let space = CAP_SPACE.lock();
            assert!(!space.test_endpoint_exists(1));
        }
    }

    /// The `SYS_PROCESS_EXIT` twin: `destroy_cspace_self_exit` funnels
    /// through the same `destroy_cspace_inner`/`orphan_sweep` frees — a
    /// component exiting while a foreign caller is parked on its
    /// endpoint must still fail that waiter with the typed error. The
    /// drain runs inside the free fn after CAP_SPACE drops, exactly
    /// like `destroy_cspace`/`revoke_cap_in_slot`.
    #[test]
    fn self_exit_destroy_drains_parked_waiters() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let root = fresh_global_space();
        let root_cap = {
            let mut space = CAP_SPACE.lock();
            install_endpoint_cap(&mut space, root, 2);
            {
                let ep = space.endpoint_mut(1).expect("endpoint object");
                park_receiver(ep, 1);
            }
            space.test_slot_cap(root, 0).expect("root cap")
        };
        let recv_frame = tcb(1, |t| t.syscall_frame) as *mut SyscallFrame;

        assert!(
            crate::cap::space::destroy_cspace_self_exit(&root_cap).is_ok(),
            "self-exit destroy of an owned root succeeds"
        );
        {
            let space = CAP_SPACE.lock();
            assert!(!space.test_endpoint_exists(1));
        }
        assert_eq!(frame_rax(recv_frame), SYS_ERR_IPC_PEER_DEAD);
        assert_eq!(
            tcb(1, |t| t.state),
            ThreadState::Ready,
            "self-exit destroy must wake the endpoint's parked receiver"
        );
    }

    /// Notification twin: a parked `SYS_WAIT` (no timeout is ever armed
    /// on this block) must be woken when the notification object dies —
    /// it resumes with an empty word and its next wait fails at lookup.
    #[test]
    fn revoke_notification_wakes_parked_waiter() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let root = fresh_global_space();
        {
            let mut space = CAP_SPACE.lock();
            let notif_id = space
                .test_create_notification(root, 3)
                .expect("create notification");
            {
                let notif = space.notification_mut(notif_id).expect("notification");
                assert_eq!(notif.wait(4), None, "empty word parks the waiter");
            }
            assert!(space.revoke_cap_in_slot(root, 3).is_ok());
            assert!(space.notification_mut(notif_id).is_none(), "object freed");
        }
        assert_eq!(tcb(4, |t| t.state), ThreadState::BlockedOnNotification);

        crate::cap::space::drain_ipc_wakes();
        assert_eq!(
            tcb(4, |t| t.state),
            ThreadState::Ready,
            "parked notification waiter must be woken, never wedged"
        );
        assert_eq!(links(4), (None, None));
    }

    // ── Policy model twin ────────────────────────────────────────────

    /// Model of the revoke-drain contract. `caps` counts LIVE capability
    /// edges naming the endpoint (independent CDT roots AND subtree
    /// children); `revoke_last` models the object-death free: every
    /// parked waiter — send and recv alike — is unlinked, stamped with
    /// the typed peer-dead result, and queued for a generation-gated
    /// wake; the endpoint is latched dead and later sends refuse fast.
    /// A non-last revoke touches nothing.
    #[derive(Default)]
    struct ModelEndpoint {
        live_caps: usize,
        server_dead: bool,
        senders: Vec<u64>,   // parked waiter tids (send queue)
        receivers: Vec<u64>, // parked waiter tids (recv queue)
    }

    const MODEL_PEER_DEAD: u64 = u64::MAX - 10;

    impl ModelEndpoint {
        fn park_send(&mut self, tid: u64) -> Option<u64> {
            if self.server_dead {
                Some(MODEL_PEER_DEAD)
            } else {
                self.senders.push(tid);
                None
            }
        }
        fn park_recv(&mut self, tid: u64) {
            self.receivers.push(tid);
            self.server_dead = false; // a receiver re-engages
        }
        /// Revoke removes `n` live caps; when the count reaches zero the
        /// object dies and EVERY parked waiter is failed — the drain
        /// returns (tid, result) pairs for the post-lock wake.
        fn revoke(&mut self, n: usize) -> Option<Vec<(u64, u64)>> {
            self.live_caps = self.live_caps.saturating_sub(n);
            if self.live_caps != 0 {
                return None; // object survives — waiters untouched
            }
            self.server_dead = true;
            let mut woken = Vec::new();
            for tid in self.senders.drain(..).chain(self.receivers.drain(..)) {
                woken.push((tid, MODEL_PEER_DEAD));
            }
            Some(woken)
        }
    }

    /// The contract the fixture observes in QEMU and the kernel code
    /// implements: drain fires exactly on last-authority removal; every
    /// waiter shape gets the same typed peer-dead result; the endpoint
    /// is permanently dead.
    #[test]
    fn model_revoke_drain_contract() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut ep = ModelEndpoint {
            live_caps: 2, // e.g. root slot + foreign mint
            ..Default::default()
        };
        assert_eq!(ep.park_send(11), None);
        ep.park_recv(12);
        assert_eq!(ep.park_send(13), None);

        // Non-last revoke: object survives, nobody is touched.
        assert!(ep.revoke(1).is_none());
        assert_eq!(ep.senders, vec![11, 13]);
        assert_eq!(ep.receivers, vec![12]);

        // Last revoke: the object dies — ALL waiters, both queues.
        let woken = ep.revoke(1).expect("last-cap revoke drains");
        assert_eq!(woken.len(), 3);
        for (_, result) in &woken {
            assert_eq!(*result, MODEL_PEER_DEAD);
        }
        assert!(ep.senders.is_empty() && ep.receivers.is_empty());
        assert!(ep.server_dead);

        // A later send on the dead-latched endpoint fails fast.
        assert_eq!(ep.park_send(14), Some(MODEL_PEER_DEAD));
    }

    /// A parked receiver on a never-served endpoint is the lone-waiter
    /// case — no server died, the object just vanished.
    #[test]
    fn model_revoke_drains_lone_receiver() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut ep = ModelEndpoint {
            live_caps: 1,
            ..Default::default()
        };
        ep.park_recv(7);
        let woken = ep.revoke(1).expect("object death drains");
        assert_eq!(woken, vec![(7, MODEL_PEER_DEAD)]);
    }

    // ── Source pins ──────────────────────────────────────────────────

    /// The endpoint carries the object-death drain: latches
    /// `server_dead`, walks BOTH queues, stamps `pending_send_error`
    /// (senders) and the saved frame `rax` (every resume shape), and
    /// returns gen-tagged peers for a post-lock wake. The existing
    /// `dead_server_drain` is unchanged (server-death remains gated on
    /// `last_receiver`/`first_live_recv_waiter` handoff).
    #[test]
    fn pin_endpoint_object_dead_drain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let src = flat(&read_src("kernel/src/ipc/endpoint.rs"));
        assert!(src.contains("pubfnobject_dead_drain("), "endpoint drain exists");
        assert!(src.contains("self.server_dead=true;"), "latch is set on object death");
        assert!(src.contains("drain_dead_queue(&mutself.send_head"), "send queue drained");
        assert!(src.contains("drain_dead_queue(&mutself.recv_head"), "recv queue drained");
        assert!(
            src.contains("entry.tcb.pending_send_error=Some(error);"),
            "senders get the SYS_SEND resume stamp"
        );
        assert!(
            src.contains("(*(fas*mutcrate::syscall::abi::SyscallFrame)).rax=error;"),
            "saved-frame rax stamp"
        );
        assert!(
            src.contains("woken.push(PoppedPeer{idx,generation"),
            "gen-tagged peers collected"
        );
        // The dead-server drain is still there and still hands off to a
        // surviving receiver — no regression of the delete path.
        assert!(src.contains("pubfndead_server_drain("), "dead-server drain intact");
        assert!(src.contains("first_live_recv_waiter()"), "handoff predicate intact");
    }

    /// The cap-space wiring: a deferred wake queue the reclaim pass
    /// fills under CAP_SPACE and drains after the lock — at EVERY entry
    /// point that can free an endpoint (revoke, both destroy shapes,
    /// the orphan-sweep drain) — and the free helper drives both
    /// object drains before clearing the slot.
    #[test]
    fn pin_capspace_revoke_drain_wiring() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let src = flat(&read_src("kernel/src/cap/space.rs"));
        assert!(src.contains("staticPENDING_IPC_WAKES:"), "deferred wake queue exists");
        assert!(src.contains("pubfndrain_ipc_wakes()"), "post-lock drain exists");
        assert!(
            src.contains("unblock_thread_at_gen(peer.idx,Some(peer.generation))"),
            "generation-gated wakes"
        );
        // The free hook: both endpoint and notification objects drain
        // their parked waiters before the registry slot clears.
        assert!(
            src.contains("endpoint.object_dead_drain(crate::syscall::abi::SYS_ERR_IPC_PEER_DEAD"),
            "endpoint teardown stamps PEER_DEAD"
        );
        assert!(
            src.contains("notification.object_dead_drain("),
            "notification teardown drains its waiters"
        );
        // Every public reclaim entry point drains the queue after its
        // CAP_SPACE hold — the wake can never hold CAP_SPACE. All three
        // destroy shapes count: `destroy_cspace`, the SYS_PROCESS_EXIT
        // `destroy_cspace_self_exit` (added on the merged LANE-03 base —
        // a caller parked on the dying component's endpoint is the same
        // dead-letter wedge), and `destroy_cspace_handle`.
        let revoke_fn = &src[src.find("pubfnrevoke_cap_in_slot(").expect("free revoke fn")..];
        assert!(
            revoke_fn.find("drain_ipc_wakes();").is_some()
                && revoke_fn.find("drain_ipc_wakes();").unwrap() < 1400,
            "revoke free fn drains wakes after the lock"
        );
        let destroy = &src[src.find("pubfndestroy_cspace(").expect("destroy fn")..];
        assert!(destroy.find("drain_ipc_wakes();").is_some(), "destroy_cspace drains wakes");
        let destroy_self = &src
            [src.find("pubfndestroy_cspace_self_exit(").expect("self-exit destroy fn")..];
        assert!(
            destroy_self.find("drain_ipc_wakes();").is_some(),
            "destroy_cspace_self_exit drains wakes — SYS_PROCESS_EXIT frees endpoints too"
        );
        let destroy_h = &src[src.find("pubfndestroy_cspace_handle(").expect("destroy handle fn")..];
        assert!(
            destroy_h.find("drain_ipc_wakes();").is_some(),
            "destroy_cspace_handle drains wakes"
        );
        // Sweep-side coverage too: the reclaim drain and its host mirror
        // wake waiters a swept endpoint freed.
        assert!(
            src.matches("drain_ipc_wakes();").count() >= 5,
            "drain_ipc_wakes called at every CAP_SPACE-release reclaim site"
        );
    }

    /// The notification drain exists and is live-gated the same way
    /// `pop_wait` is (BlockedOnNotification + !dying), collecting
    /// gen-tagged peers for the post-lock wake.
    #[test]
    fn pin_notification_object_dead_drain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let src = flat(&read_src("kernel/src/ipc/notification.rs"));
        assert!(src.contains("pubfnobject_dead_drain("), "notification drain exists");
        assert!(
            src.contains("state==ThreadState::BlockedOnNotification"),
            "only live waiters are woken"
        );
        assert!(src.contains("woken.push(PoppedPeer{idx,generation"), "gen-tagged peers");
        // The whole queue is unlinked — heads cleared up front.
        assert!(src.contains("self.head=None;"), "queue dies with the object");
    }

    /// The syscall arm needs nothing new — `SYS_CNODE_REVOKE` funnels
    /// through `cap::space::revoke_cap_in_slot`, which now owns the
    /// drain+wake; the pin proves the arm still routes there (the typed
    /// error `SYS_ERR_IPC_PEER_DEAD` is the shared-ABI value the stamp
    /// writes).
    #[test]
    fn pin_revoke_syscall_routes_through_space() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let src = flat(&read_src("kernel/src/syscall/mod.rs"));
        let arm = src
            .find("SYS_CNODE_REVOKE=>{")
            .expect("revoke dispatch arm");
        let arm_body = &src[arm..arm + 1200];
        assert!(
            arm_body.contains("cap::space::revoke_cap_in_slot(&root,frame.rdi)"),
            "the arm funnels through the drain-owning free fn"
        );
        let abi = flat(&read_src("kernel/src/syscall/abi.rs"));
        assert!(abi.contains("SYS_ERR_IPC_PEER_DEAD:u64=u64::MAX-10;"));
    }
}
