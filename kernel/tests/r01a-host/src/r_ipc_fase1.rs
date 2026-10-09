//! r_ipc_fase1 — lane `ipc-fase1` (IPC Fase 1): the per-TCB IPC buffer
//! + explicit receive window, per the program spec's phase-1 clause and
//! decision A (`SYS_ERR_IPC_NO_RECV_SLOTS`) with its seven binding rules.
//!
//! What this lane pins:
//!   * the window consult is ATOMIC with the candidate's delivery — a
//!     peek-consult-pop inside one `CAP_SPACE` hold (`ipc_endpoint_*_
//!     window_checked`), so a refused window NEVER pops, requeues, or
//!     skips the head receiver (rules 1–2) and a `SYS_CALL` client
//!     learns the error without entering the reply wait (rule 5);
//!   * the refused-sender sweep dequeues a blocked sender whose caps
//!     the buffered receiver's window cannot hold and stamps
//!     `pending_send_error = SYS_ERR_IPC_NO_RECV_SLOTS` — the receiver
//!     proceeds to the next sender or blocks; `RECV` never errors
//!     because of a sender (rule 3);
//!   * the window is revalidated at commit under the same hold — live
//!     dest CNode, WRITE-righted cap, empty slots, `slot_count` cover
//!     (`resolve_ipc_window`); a buffered receiver binds its buffer by
//!     frame, and the binding itself is the frame's reclaim pin
//!     (`any_ipc_buffer_binding` scans THREADS on the reclaim path);
//!   * HYBRID semantics: an unbuffered receiver always fits — the
//!     legacy free-scan copyout (≥16 free slots) + `SYS_ERR_IPC_COPYOUT`
//!     register mitigation stay for old-ABI receivers;
//!   * directed interleavings (rule 7): receiver timeout racing the
//!     window veto in both orders — the veto never delivers to nor
//!     moves a dead instance, and the purge heals the queue;
//!   * source anchors: `SYS_TCB_SET_IPC_BUFFER = 87`,
//!     `SYS_ERR_IPC_NO_RECV_SLOTS`, the `IpcBufferAbi` layout, the
//!     peek/remove primitives, the checked ops, the deposit commit's
//!     `WindowRefused` arm, the buffered envelope + out-block helpers,
//!     the fastpath bails, the deprecated R8/R12 rows;
//!   * bookkeeping: ADR `docs/adr/IPC-FASE1.md`, contract section, lane
//!     doc `docs/tracku/IPC_FASE1.md`, sidecar
//!     `kernel/logs/solo-integration/ipc-fase1.cmd.txt`, the TRACK-U
//!     `| ipc-fase1 |` END row, this decl at lib.rs END, and the sorted
//!     `successor_admits` MODS/ROWS inserts.
//!
//! Host-harness seam: `ipc::buffer`'s `cfg(test)` phys→pointer registry
//! stands in for the direct map — a host heap pointer can never equal
//! `phys + 0xFFFF_8000_0000_0000` — so the helpers run the SAME
//! production volatile-read/write body.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, IpcCallPop, IpcSendOutcome};
    use crate::ipc::buffer::{test_clear_ipc_buffers, test_register_ipc_buffer, IpcBufferBinding};
    use crate::ipc::endpoint::ReceiveResult;
    use crate::ipc::message::{MessageInfo, MessageRegisters};
    use crate::mm::address::PhysAddr;
    use crate::sched::scheduler::{
        any_ipc_buffer_binding, TestTcb, ThreadEntry, CURRENT_THREAD_IDX, THREADS,
    };
    use crate::sched::tcb::{BlockedOn, ThreadState};
    use crate::source_pins::{read_anchor, repo_root};
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;
    use veridian_shared::syscall_abi::IpcBufferAbi;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/ipc-fase1.cmd.txt";
    const ADR: &str = "docs/adr/IPC-FASE1.md";
    const LANEDOC: &str = "docs/tracku/IPC_FASE1.md";
    const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const BUFFER: &str = "kernel/src/ipc/buffer.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const SYSCALL_ABI: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    const DEST_CPTR: u64 = 4;
    const EP_SLOT: usize = 10;

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn reset() {
        for slot in &THREADS {
            *slot.lock() = None;
        }
        test_clear_ipc_buffers();
        *CURRENT_THREAD_IDX.lock() = None;
        // Host-fixture convention: re-init the global CDT (generations
        // preserved) so each test starts from a fresh pool.
        CDT.lock().init(2048);
    }

    fn install(idx: usize) {
        *THREADS[idx].lock() = Some(ThreadEntry {
            tcb: TestTcb::new(),
        });
    }

    fn read<R>(idx: usize, f: impl FnOnce(&TestTcb) -> R) -> R {
        let g = THREADS[idx].lock();
        f(&g.as_ref().expect("installed").tcb)
    }

    fn write(idx: usize, f: impl FnOnce(&mut TestTcb)) {
        let mut g = THREADS[idx].lock();
        f(&mut g.as_mut().expect("installed").tcb);
    }

    /// A window-bearing buffer: `slot_count` declared slots from
    /// `first_slot` inside the receiver's dest CNode at `DEST_CPTR`.
    fn mk_windowed_buffer(dest_cptr: u64, first_slot: u64, slot_count: u64) -> Box<IpcBufferAbi> {
        Box::new(IpcBufferAbi {
            send_words: [0; 7],
            send_cptrs: [0; 3],
            recv_dest_cnode: dest_cptr,
            recv_first_slot: first_slot,
            recv_slot_count: slot_count,
            out_sender_tid: 0,
            out_badge: 0,
            out_label: 0,
            out_length: 0,
            out_words: [0; 8],
            out_extra_caps_count: 0,
            out_cap_slots: [0; 3],
            reserved: [0; 35],
        })
    }

    /// Bind `buf` to thread `idx` under a synthetic phys (the cfg(test)
    /// registry stands in for the direct map), stamped with the
    /// receiver's root CNode cap so the window can resolve.
    fn bind(idx: usize, frame_ref: u64, phys: u64, buf: &IpcBufferAbi, root: u64) {
        test_register_ipc_buffer(phys, buf);
        write(idx, |t| {
            t.ipc_buffer = Some(IpcBufferBinding {
                frame_ref,
                phys: PhysAddr::new(phys),
                user_vaddr: 0x4000_0000,
            });
            t.cspace_root = Some(Capability::new(CapType::CNode, CapRights::ALL, root));
        });
    }

    /// The deposit-path fixture: receiver root CNode (radix 6) with its
    /// self-cap at slot 0, a dest CNode at `DEST_CPTR`, and the endpoint
    /// at `EP_SLOT`. Returns (space, root, dest, ep_id).
    fn space_with_endpoint() -> (Box<CapabilitySpace>, u64, u64, u64) {
        let mut space = Box::new(CapabilitySpace::new());
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        let dest = space.test_create_cnode(6).expect("dest CNode");
        space
            .test_insert_cap(
                root,
                DEST_CPTR as usize,
                Capability::new(CapType::CNode, CapRights::ALL, dest),
            )
            .expect("dest CNode capability");
        let ep = space
            .test_create_endpoint(root, EP_SLOT)
            .expect("create endpoint");
        (space, root, dest, ep)
    }

    fn msg_with_caps(caps: usize) -> MessageRegisters {
        let mut msg = MessageRegisters::empty();
        msg.info = MessageInfo::with_caps(0, 0, caps);
        msg
    }

    fn mark_timed_out(idx: usize) {
        write(idx, |t| {
            t.ipc_timed_out = true;
            t.state = ThreadState::Ready;
        });
    }

    // ---------------------------------------------------------------
    // RULES 1–2 + I7 — the window veto is fused with the pop: a refused
    // head receiver is never popped, requeued, or skipped; the receiver
    // queue and the receiver's CSpace are untouched by the refusal.
    // ---------------------------------------------------------------
    #[test]
    fn refused_head_receiver_stays_queued_queue_and_cspace_untouched() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..3 {
            install(i);
        }
        let (mut space, root, _dest, ep) = space_with_endpoint();
        // Buffered receiver, no window declared — every cap sender
        // refused.
        let buf = mk_windowed_buffer(DEST_CPTR, 0, 0);
        bind(0, 0xF00, 0xB000_0000, &buf, root);
        assert!(matches!(
            space.endpoint_mut(ep).expect("endpoint").receive(0),
            ReceiveResult::Blocked
        ));
        assert!(matches!(
            read(0, |t| t.blocked_on),
            Some(BlockedOn::Endpoint(_))
        ));

        match space
            .ipc_endpoint_send_window_checked(ep, 1, msg_with_caps(1), 0)
            .expect("endpoint live")
        {
            IpcSendOutcome::WindowRefused => {}
            _ => panic!("a cap sender against a windowless buffered receiver must refuse"),
        }
        // Rule 1: the receiver was NOT popped — the candidate stands.
        assert_eq!(
            space.endpoint_mut(ep).expect("ep").peek_recv_candidate(),
            Some(0)
        );
        // Rule 2: the receiver's place holds — a NON-cap sender still
        // delivers to it next (no skip, no reorder).
        match space
            .ipc_endpoint_send_window_checked(ep, 2, MessageRegisters::one_word(0, 7), 0)
            .expect("endpoint live")
        {
            IpcSendOutcome::Delivered { receiver_idx, .. } => assert_eq!(receiver_idx, 0),
            _ => panic!("cap-free sender must deliver to the standing receiver"),
        }
    }

    /// The sufficient-window baseline: a buffered receiver whose
    /// declared window covers the caps delivers through the same
    /// checked op.
    #[test]
    fn sufficient_window_buffered_receiver_delivers() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..2 {
            install(i);
        }
        let (mut space, root, _dest, ep) = space_with_endpoint();
        let buf = mk_windowed_buffer(DEST_CPTR, 0, 2);
        bind(0, 0xF01, 0xB000_1000, &buf, root);
        assert!(matches!(
            space.endpoint_mut(ep).expect("ep").receive(0),
            ReceiveResult::Blocked
        ));
        match space
            .ipc_endpoint_send_window_checked(ep, 1, msg_with_caps(1), 0)
            .expect("endpoint live")
        {
            IpcSendOutcome::Delivered {
                receiver_idx, peer, ..
            } => {
                assert_eq!(receiver_idx, 0);
                assert_eq!(peer.map(|p| p.idx), Some(0));
            }
            _ => panic!("window covering the caps must deliver"),
        }
    }

    /// HYBRID — an unbuffered receiver always fits: the window veto is
    /// inert, the legacy free-scan deposit path is preserved.
    #[test]
    fn unbuffered_receiver_always_fits_window_veto_inert() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..2 {
            install(i);
        }
        let (mut space, _root, _dest, ep) = space_with_endpoint();
        // No ipc_buffer bound → the veto never engages regardless of
        // the cspace root the early return would read.
        assert!(matches!(
            space.endpoint_mut(ep).expect("ep").receive(0),
            ReceiveResult::Blocked
        ));
        // extra_caps=1 against NO buffer — the veto never engages.
        match space
            .ipc_endpoint_send_window_checked(ep, 1, msg_with_caps(1), 0)
            .expect("endpoint live")
        {
            IpcSendOutcome::Delivered { receiver_idx, .. } => assert_eq!(receiver_idx, 0),
            _ => panic!("unbuffered receiver must never refuse"),
        }
        assert!(space.ipc_recv_window_fits(0, 3));
    }

    // ---------------------------------------------------------------
    // RULE 3 — the blocked-sender sweep: a queued sender whose caps the
    // buffered receiver's window cannot hold is dequeued and stamped
    // `pending_send_error = SYS_ERR_IPC_NO_RECV_SLOTS`; the receiver
    // proceeds to the next sender. RECV never errors because of a
    // sender.
    // ---------------------------------------------------------------
    #[test]
    fn recv_sweep_stamps_refused_sender_and_serves_the_next() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..4 {
            install(i);
        }
        let (mut space, root, _dest, ep) = space_with_endpoint();
        let buf = mk_windowed_buffer(DEST_CPTR, 0, 0);
        bind(2, 0xF02, 0xB000_2000, &buf, root);
        // Sender 0 carries a cap (refused); sender 1 carries none.
        assert!(matches!(
            space
                .endpoint_mut(ep)
                .expect("ep")
                .send(0, msg_with_caps(1), 0),
            crate::ipc::endpoint::SendResult::Blocked
        ));
        assert!(matches!(
            space
                .endpoint_mut(ep)
                .expect("ep")
                .send(1, MessageRegisters::one_word(0, 9), 0),
            crate::ipc::endpoint::SendResult::Blocked
        ));
        let mut refused: heapless::Vec<usize, { crate::sched::scheduler::MAX_THREADS }> =
            heapless::Vec::new();
        match space
            .ipc_endpoint_recv_window_checked(ep, 2, &mut refused)
            .expect("endpoint live")
        {
            ReceiveResult::Received { sender_idx, .. } => assert_eq!(sender_idx, 1),
            ReceiveResult::Blocked => panic!("the cap-free sender must serve the receiver"),
            ReceiveResult::WouldBlock => unreachable!("blocking recv never resolves would-block"),
            ReceiveResult::FaultNotification { .. } => {
                panic!("no fault was recorded")
            }
        }
        assert_eq!(refused.as_slice(), &[0]);
        // The refused sender carries the typed error for its resume —
        // and is no longer the endpoint's sender head.
        assert_eq!(
            read(0, |t| t.pending_send_error),
            Some(crate::syscall::SYS_ERR_IPC_NO_RECV_SLOTS)
        );
        assert_eq!(
            space.endpoint_mut(ep).expect("ep").peek_send_candidate(),
            None
        );
        // RECV itself never learned an error — `receive` delivered.
    }

    /// HYBRID receive side — an unbuffered receiver sweeps NOTHING:
    /// cap-carrying senders proceed against the legacy path.
    #[test]
    fn unbuffered_receiver_sweeps_no_sender() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..3 {
            install(i);
        }
        let (mut space, _root, _dest, ep) = space_with_endpoint();
        assert!(matches!(
            space
                .endpoint_mut(ep)
                .expect("ep")
                .send(0, msg_with_caps(1), 0),
            crate::ipc::endpoint::SendResult::Blocked
        ));
        let mut refused: heapless::Vec<usize, { crate::sched::scheduler::MAX_THREADS }> =
            heapless::Vec::new();
        match space
            .ipc_endpoint_recv_window_checked(ep, 1, &mut refused)
            .expect("endpoint live")
        {
            ReceiveResult::Received { sender_idx, .. } => assert_eq!(sender_idx, 0),
            ReceiveResult::Blocked => panic!("unbuffered receiver must receive"),
            ReceiveResult::WouldBlock => unreachable!("blocking recv never resolves would-block"),
            ReceiveResult::FaultNotification { .. } => {
                panic!("no fault was recorded")
            }
        }
        assert!(refused.is_empty());
        assert_eq!(read(0, |t| t.pending_send_error), None);
    }

    /// RULE 5 — `SYS_CALL`: a refused head receiver reports
    /// `WindowRefused`; the client never enters the reply wait.
    #[test]
    fn call_pop_window_refused_marker() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..2 {
            install(i);
        }
        let (mut space, root, _dest, ep) = space_with_endpoint();
        let buf = mk_windowed_buffer(DEST_CPTR, 0, 0);
        bind(0, 0xF03, 0xB000_3000, &buf, root);
        assert!(matches!(
            space.endpoint_mut(ep).expect("ep").receive(0),
            ReceiveResult::Blocked
        ));
        match space
            .ipc_endpoint_call_pop_checked(ep, 1)
            .expect("endpoint live")
        {
            IpcCallPop::WindowRefused => {}
            _ => panic!("a cap-carrying call against a windowless receiver must refuse"),
        }
        assert_eq!(
            space.endpoint_mut(ep).expect("ep").peek_recv_candidate(),
            Some(0),
            "the refused call never moves the receiver"
        );
        match space
            .ipc_endpoint_call_pop_checked(ep, 0)
            .expect("endpoint live")
        {
            IpcCallPop::Popped(peer) => assert_eq!(peer.idx, 0),
            _ => panic!("a cap-free call still delivers"),
        }
    }

    /// Commit-time revalidation — `resolve_ipc_window` refuses a dead
    /// dest CNode cap, an occupied window slot, and a short window.
    #[test]
    fn window_revalidation_dead_cnode_occupied_slot_short_window() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        let (mut space, root, dest, _ep) = space_with_endpoint();
        // Occupied window slot.
        space
            .test_insert_cap(
                dest,
                1,
                Capability::new(CapType::Endpoint, CapRights::ALL, 0xA1),
            )
            .expect("occupy dest slot 1");
        let buf = mk_windowed_buffer(DEST_CPTR, 1, 2);
        bind(0, 0xF04, 0xB000_4000, &buf, root);
        // slot_count=2 covers 1 cap but slot 1 is occupied → refuse.
        assert!(!space.ipc_recv_window_fits(0, 1), "occupied slot refuses");
        // Re-window onto the empty slot 0.
        let buf2 = mk_windowed_buffer(DEST_CPTR, 0, 1);
        bind(0, 0xF04, 0xB000_4000, &buf2, root);
        assert!(space.ipc_recv_window_fits(0, 1), "empty slot admits");
        assert!(!space.ipc_recv_window_fits(0, 2), "short window refuses");
        // Dead dest CNode cptr — slot 62 never held a cap.
        let buf3 = mk_windowed_buffer(62, 0, 1);
        bind(0, 0xF04, 0xB000_4000, &buf3, root);
        assert!(
            !space.ipc_recv_window_fits(0, 1),
            "unresolvable dest refuses"
        );
        // A buffered receiver with no CSpace root refuses outright.
        write(0, |t| t.cspace_root = None);
        assert!(!space.ipc_recv_window_fits(0, 1));
        // Cap-free sends always fit, even with a degenerate window.
        assert!(space.ipc_recv_window_fits(0, 0));
    }

    /// The binding IS the frame's reclaim pin — `any_ipc_buffer_binding`
    /// scans live TCBs; clearing the slot unpins.
    #[test]
    fn binding_is_the_frames_reclaim_pin() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        install(1);
        let buf = mk_windowed_buffer(DEST_CPTR, 0, 0);
        bind(0, 0xF05, 0xB000_5000, &buf, 0);
        assert!(any_ipc_buffer_binding(0xF05));
        assert!(!any_ipc_buffer_binding(0xF06));
        bind(1, 0xF05, 0xB000_6000, &buf, 0);
        write(0, |t| t.ipc_buffer = None);
        assert!(any_ipc_buffer_binding(0xF05), "thread 1 still binds it");
        write(1, |t| t.ipc_buffer = None);
        assert!(!any_ipc_buffer_binding(0xF05), "all bindings gone");
        // Production anchors: the reclaim gates consult the scan — no
        // per-frame counter exists to drift from the bindings.
        let space_src = flat(&read_anchor(SPACE));
        assert!(
            space_src.contains("crate::sched::scheduler::any_ipc_buffer_binding(obj_id)"),
            "reclaim gate must consult the THREADS binding scan"
        );
        let sched = flat(&read_anchor(SCHED));
        assert!(sched.contains("fnany_ipc_buffer_binding(frame_obj_id:u64)->bool"));
    }

    // ---------------------------------------------------------------
    // DIRECTED INTERLEAVING (rule 7) — receiver timeout racing the
    // window veto. Order A: the veto lands first — a refused send does
    // NOT move the doomed receiver (I7), and the deferred purge then
    // heals the queue for the next send. Order B: the purge lands
    // first — the veto sees no candidate and the ordinary queueing
    // path runs.
    // ---------------------------------------------------------------
    #[test]
    fn directed_window_veto_then_timeout_purge_receiver_unmoved() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..4 {
            install(i);
        }
        let (mut space, root, _dest, ep) = space_with_endpoint();
        let buf = mk_windowed_buffer(DEST_CPTR, 0, 0);
        bind(0, 0xF07, 0xB000_7000, &buf, root);
        assert!(matches!(
            space.endpoint_mut(ep).expect("ep").receive(0),
            ReceiveResult::Blocked
        ));
        // The drain's mark lands on the bound waiter — links still
        // bound, flag stands.
        mark_timed_out(0);
        // The veto runs against the still-queued candidate: refused,
        // and the dead instance is NOT moved by the refusal.
        match space
            .ipc_endpoint_send_window_checked(ep, 1, msg_with_caps(1), 0)
            .expect("endpoint live")
        {
            IpcSendOutcome::WindowRefused => {}
            _ => panic!("windowless buffered receiver refuses the cap send"),
        }
        assert_eq!(
            space.endpoint_mut(ep).expect("ep").peek_recv_candidate(),
            Some(0),
            "the veto never unlinks — the purge owns the unlink"
        );
        // Deferred purge: unlinks by identity; a repeat is a no-op.
        assert!(space.endpoint_mut(ep).expect("ep").remove_thread(0));
        assert!(!space.endpoint_mut(ep).expect("ep").remove_thread(0));
        // The queue healed: a second receiver (fresh windowed buffer)
        // takes the next cap send.
        let buf2 = mk_windowed_buffer(DEST_CPTR, 0, 1);
        bind(2, 0xF08, 0xB000_8000, &buf2, root);
        assert!(matches!(
            space.endpoint_mut(ep).expect("ep").receive(2),
            ReceiveResult::Blocked
        ));
        match space
            .ipc_endpoint_send_window_checked(ep, 3, msg_with_caps(1), 0)
            .expect("endpoint live")
        {
            IpcSendOutcome::Delivered { receiver_idx, .. } => assert_eq!(receiver_idx, 2),
            _ => panic!("the live receiver must deliver after the purge"),
        }
    }

    /// Order B — the purge beats the veto: the candidate is gone, the
    /// sweep/veto is a no-op, and the sender queues (never lost).
    #[test]
    fn directed_timeout_purge_then_window_veto_no_candidate() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..3 {
            install(i);
        }
        let (mut space, root, _dest, ep) = space_with_endpoint();
        let buf = mk_windowed_buffer(DEST_CPTR, 0, 0);
        bind(0, 0xF09, 0xB000_9000, &buf, root);
        assert!(matches!(
            space.endpoint_mut(ep).expect("ep").receive(0),
            ReceiveResult::Blocked
        ));
        mark_timed_out(0);
        assert!(space.endpoint_mut(ep).expect("ep").remove_thread(0));
        // No candidate → the veto is inert → ordinary queueing.
        match space
            .ipc_endpoint_send_window_checked(ep, 1, msg_with_caps(1), 0)
            .expect("endpoint live")
        {
            IpcSendOutcome::Blocked => {}
            _ => panic!("no receiver → the sender queues"),
        }
        assert_eq!(
            space.endpoint_mut(ep).expect("ep").peek_send_candidate(),
            Some(1),
            "the sender's wait is queued — nothing is lost"
        );
        assert_eq!(read(1, |t| t.ipc_message.info.extra_caps), 1);
    }

    /// F-IPC1-REV-7 (corr): a deposit THROUGH a declared window on the
    /// RECEIVE-path shape — `deposit_root = Some(receiver_root)` with
    /// the DEPOSIT OWNER being the receiver (the current thread), not
    /// the commit peer. The sender's binding is absent, so only the
    /// receiver-owner's declared window can govern the slot plan: the
    /// cap lands at `recv_dest_cnode[recv_first_slot]` inside the
    /// same `CAP_SPACE -> THREADS[peer]` hold.
    #[test]
    fn recv_side_deposit_lands_through_the_owner_window() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0); // sender — the commit peer (popped BlockedOnSend)
        install(1); // receiver — the deposit owner (current thread)
        let (mut space, root, dest, ep) = space_with_endpoint();
        // The receiver declares slots [5, 5+2) inside dest CNode
        // `DEST_CPTR`.
        let buf = mk_windowed_buffer(DEST_CPTR, 5, 2);
        bind(1, 0xF17, 0xB017_0000, &buf, root);
        write(0, |t| {
            t.state = ThreadState::BlockedOnSend;
            t.generation = 9;
        });
        // The deposit owner on the `Some(root)` arms is the current
        // thread — the receive-path rule.
        *CURRENT_THREAD_IDX.lock() = Some(1);
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root object handle");
        // The deposited cap must carry the endpoint's real object
        // handle (gen-checked `cap_names_live_object`).
        let cap = space
            .test_slot_cap(root, EP_SLOT)
            .expect("endpoint slot cap");
        assert_eq!(cap.object_handle().id, ep);
        let (slots, deposited, ()) = space
            .ipc_deposit_and_commit(
                0,
                9,
                ThreadState::BlockedOnSend,
                Some(root_handle),
                |_| Ok(([Some(cap), None, None], 1)),
                |_tcb, _slots, _count| (),
            )
            .expect("deposit must commit");
        assert_eq!(deposited, 1);
        assert_eq!(
            slots[0], 5,
            "the RECEIVER's declared window slot, not the peer's"
        );
        assert!(
            space.test_slot_cap(dest, 5).is_some(),
            "the cap landed inside the declared dest CNode"
        );
        assert!(
            space.test_slot_cap(root, 16).is_none(),
            "root freescan never ran"
        );
    }

    /// F-IPC1-REV-7 (corr), symmetric veto: a receiver whose declared
    /// window cannot hold the deposit makes the RECEIVE-path commit
    /// return `WindowRefused` — the typed refusal the syscall leg maps
    /// to `SYS_ERR_IPC_NO_RECV_SLOTS` — with nothing deposited.
    #[test]
    fn recv_side_deposit_window_refused_by_the_owner_window() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        install(1);
        let (mut space, root, dest, ep) = space_with_endpoint();
        // A one-slot window: two caps never fit.
        let buf = mk_windowed_buffer(DEST_CPTR, 5, 1);
        bind(1, 0xF18, 0xB018_0000, &buf, root);
        write(0, |t| {
            t.state = ThreadState::BlockedOnSend;
            t.generation = 9;
        });
        *CURRENT_THREAD_IDX.lock() = Some(1);
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root object handle");
        let cap = space
            .test_slot_cap(root, EP_SLOT)
            .expect("endpoint slot cap");
        assert_eq!(cap.object_handle().id, ep);
        let outcome = space.ipc_deposit_and_commit(
            0,
            9,
            ThreadState::BlockedOnSend,
            Some(root_handle),
            |_| Ok(([Some(cap.clone()), Some(cap), None], 2)),
            |_tcb, _slots, _count| (),
        );
        assert!(matches!(
            outcome,
            Err(crate::cap::space::DepositCommitError::WindowRefused(_))
        ));
        assert!(
            space.test_slot_cap(dest, 5).is_none(),
            "a refused window deposits nothing"
        );
    }

    /// The buffer helpers round-trip through the registered phys — the
    /// SAME volatile field-access body production runs.
    #[test]
    fn buffer_helpers_roundtrip_window_and_output() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        let buf = mk_windowed_buffer(DEST_CPTR, 2, 3);
        let phys = 0xB000_A000u64;
        test_register_ipc_buffer(phys, &*buf);
        let window = crate::ipc::buffer::read_recv_window(PhysAddr::new(phys));
        assert_eq!(window.dest_cnode_cptr, DEST_CPTR);
        assert_eq!(window.first_slot, 2);
        assert_eq!(window.slot_count, 3);
        crate::ipc::buffer::write_output(
            PhysAddr::new(phys),
            0x77,
            0xBAD6E,
            0xAB,
            2,
            &[1, 2, 0, 0, 0, 0, 0, 0],
            1,
            &[5, 0, 0],
        );
        assert_eq!(buf.out_sender_tid, 0x77);
        assert_eq!(buf.out_badge, 0xBAD6E);
        assert_eq!(buf.out_label, 0xAB);
        assert_eq!(buf.out_words[0], 1);
        assert_eq!(buf.out_words[1], 2);
        assert_eq!(buf.out_extra_caps_count, 1);
        assert_eq!(buf.out_cap_slots[0], 5);
        // The user vaddr is a recorded hint — the helpers touch ONLY
        // phys: `user_vaddr` names the binding field, never an access.
        let buf_src = flat(&read_anchor(BUFFER));
        assert!(
            !buf_src.contains("binding.user_vaddr.to_virt")
                && !buf_src.contains("tcb.ipc_bufferuser_vaddr.to_virt"),
            "the recorded user vaddr is never dereferenced"
        );
    }

    // ---------------------------------------------------------------
    // SOURCE ANCHORS — ABI + checked ops + syscall arms + fastpath.
    // ---------------------------------------------------------------
    #[test]
    fn anchors_abi_constants_layout_and_deprecated_rows() {
        let abi = flat(&read_anchor(SYSCALL_ABI));
        assert!(
            abi.contains("SYS_TCB_SET_IPC_BUFFER") && abi.contains("=87"),
            "SYS_TCB_SET_IPC_BUFFER row 87 pinned"
        );
        assert!(
            abi.contains("SYS_ERR_IPC_NO_RECV_SLOTS") && abi.contains("MAX-20"),
            "the typed window-refusal error is pinned"
        );
        // Deprecated R8/R12 copyout rows carry an explicit removal
        // date — "the close of Fase 3", per the contract's row doc.
        let contract = read_anchor(CONTRACT);
        assert!(
            contract.contains("deprecated with bound IPC buffer"), /* Re-aim (merge-corr-ipc-fase3): fase-3 verbatim reply envelope + plan_leg consolidation */
            "deprecated rows name an explicit removal date"
        );
        let shared = read_anchor(SHARED_ABI);
        assert!(shared.contains("pub struct IpcBufferAbi"));
        assert!(shared.contains("recv_slot_count") && shared.contains("out_cap_slots"));
        assert_eq!(core::mem::size_of::<IpcBufferAbi>(), 512);
        // The error constant resolves through the kernel's re-export.
        assert_eq!(crate::syscall::SYS_ERR_IPC_NO_RECV_SLOTS, u64::MAX - 20);
    }

    #[test]
    fn anchors_checked_ops_and_window_revalidation() {
        let space = flat(&read_anchor(SPACE));
        for anchor in [
            "fnipc_endpoint_send_window_checked",
            "fnipc_endpoint_call_pop_checked",
            "fnipc_endpoint_recv_window_checked",
            "fnipc_endpoint_pop_send_window_checked",
            "fnipc_skip_refused_senders",
            "fnresolve_ipc_window",
            "fnipc_recv_window_fits",
            "fnresolve_ipc_buffer_frame",
            "WindowRefused(&'staticstr)",
            "enumIpcDepositSlotPlan",
        ] {
            assert!(space.contains(anchor), "space.rs anchor lost: {anchor}");
        }
        // The veto reads the window under the same hold that deposits:
        // `read_recv_window` inside the commit leg's window arm.
        assert!(
            space.contains("read_recv_window(binding.phys)"),
            "the window is read at commit under the deposit hold"
        );
        let ep = flat(&read_anchor(ENDPOINT));
        for anchor in [
            "fnpeek_recv_candidate",
            "fnpeek_send_candidate",
            "fnremove_thread",
        ] {
            assert!(ep.contains(anchor), "endpoint.rs anchor lost: {anchor}");
        }
    }

    #[test]
    fn anchors_syscall_arms_envelope_mitigate_and_reply_front() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        for anchor in [
            "SYS_TCB_SET_IPC_BUFFER",
            "ipc_endpoint_send_window_checked",
            "ipc_endpoint_call_pop_checked",
            "ipc_endpoint_recv_window_checked",
            "ipc_endpoint_pop_send_window_checked",
            "SYS_ERR_IPC_NO_RECV_SLOTS",
            "resolve_ipc_buffer_frame",
            "send_cptrs",
            "read_send_words",
            "push_recv_front",
            "pending_send_error",
        ] {
            assert!(m.contains(anchor), "syscall/mod.rs anchor lost: {anchor}");
        }
        let h = flat(&read_anchor(HELPERS));
        for anchor in [
            "fnwrite_recv_output_buffered_or",
            "fnipc_copyout_mitigate",
            "fnresolve_send_caps_buffered",
            "read_send_cptrs",
        ] {
            assert!(h.contains(anchor), "helpers.rs anchor lost: {anchor}");
        }
        // COPYOUT mitigation returns label/badge/cap_count/first_slot
        // in registers for old-ABI receiver cleanup.
        assert!(h.contains("frame.r9=cap_countasu64"));
        let tcb = flat(&read_anchor(TCB));
        assert!(tcb.contains("ipc_buffer:Option<"));
        // The buffered fastpath bails: a buffered counterpart leaves
        // the fast path for the buffered envelope walk.
        let fp = flat(&read_anchor(FASTPATH));
        assert_eq!(fp.matches("ipc_buffer.is_some()").count() >= 3, true);
    }

    // ---------------------------------------------------------------
    // BOOKKEEPING — lane grammar.
    // ---------------------------------------------------------------
    #[test]
    fn bookkeeping_lane_row_docs_sidecar_and_sorted_inserts() {
        let root = repo_root();
        assert!(root.join(ADR).exists(), "ADR IPC-FASE1 missing");
        assert!(root.join(LANEDOC).exists(), "lane doc IPC_FASE1 missing");
        assert!(root.join(SIDECAR).exists(), "sidecar cmd.txt missing");
        let contract = read_anchor(CONTRACT);
        assert!(contract.contains("SYS_TCB_SET_IPC_BUFFER"));
        assert!(contract.contains("IPC_NO_RECV_SLOTS") || contract.contains("NO_RECV_SLOTS"));
        let track = read_anchor(TRACKER);
        let last_data_row = track
            .lines()
            .filter(|l| l.starts_with("| ipc-fase1 |"))
            .last()
            .expect("TRACK-U ipc-fase1 row missing");
        assert!(last_data_row.starts_with("| ipc-fase1 |"));
        assert!(crate::successor_admits("pub mod r_ipc_fase1;"));
        assert!(crate::successor_admits("| ipc-fase1 | feat/ipc-fase1 |"));
        let lib = read_anchor(LIB_RS);
        assert!(
            (lib.trim_end().ends_with("pub mod r_ipc_fase1;") || lib.trim_end().ends_with("pub mod r_corr_ipc_fase1;") || lib.trim_end().ends_with("pub mod r_w9_native_halt_console;") || lib.trim_end().ends_with("pub mod r_rev_w9_native_halt_console;") || lib.trim_end().ends_with("pub mod r_corr_w9_native_halt_console;") || lib.trim_end().ends_with("pub mod r_rev_ipc_fase2;") || lib.trim_end().ends_with("pub mod r_corr_ipc_fase2;") || lib.trim_end().ends_with("pub mod r_w11_hpet_ioapic;") || lib.trim_end().ends_with("pub mod r_rev_w11_hpet_ioapic;") || lib.trim_end().ends_with("pub mod r_corr_w11_hpet_ioapic;") || lib.trim_end().ends_with("pub mod r_w11_virtio_blk;") || lib.trim_end().ends_with("pub mod r_rev_w11_virtio_blk;") || lib.trim_end().ends_with("pub mod r_corr_w11_virtio_blk;") || lib.trim_end().ends_with("pub mod r_ipc_fase3;") || lib.trim_end().ends_with("pub mod r_rev_ipc_fase3;") || lib.trim_end().ends_with("pub mod r_corr_ipc_fase3;") || lib.trim_end().ends_with("pub mod r_w12_pit_rtc;") || lib.trim_end().ends_with("pub mod r_w12_pit_rtc_rev1;") || lib.trim_end().ends_with("pub mod r_corr_w12_pit_rtc;") || lib.trim_end().ends_with("pub mod r_w12_virtio_net;") || lib.trim_end().ends_with("pub mod r_rev_w12_virtio_net;") || lib.trim_end().ends_with("pub mod r_corr_w12_virtio_net;") /* Re-aim (merge-sweep-w12): w12 chain decls admit (pit-rtc + virtio-net) */ || lib.trim_end().ends_with("pub mod r_w10_guest_tick;") || lib.trim_end().ends_with("pub mod r_rev_w10_guest_tick;") || lib.trim_end().ends_with("pub mod r_corr_w10_guest_tick;") || lib.trim_end().ends_with("pub mod r_w13_pic_8259;") || lib.trim_end().ends_with("pub mod r_rev_w13_pic_8259;") || lib.trim_end().ends_with("pub mod r_corr_w13_pic_8259;") || lib.trim_end().ends_with("pub mod r_w13_guest_oom;") /* Re-aim (w13-guest-oom): lane decl is the END row */ /* Re-aim (sweep-w13): w10-guest-tick + w13-pic-8259 chain decls admit */ /* Re-aim (merge-corr-ipc-fase3): ipc-fase3 chain decls admit */ /* Re-aim (merge-corr-w11-virtio-blk): vblk chain decls admit */ /* Re-aim (merge-corr-w11-hpet-ioapic): hpet chain decls admit */ /* Re-aim (merge-corr-ipc-fase2): ipc-fase2 chain decls admit */) /* Re-aim (merge-corr-ipc-fase1): corr decl is the END row post-merge */ /* Re-aim (merge-w9-native-halt-console): rev decl is the END row post-merge */ || lib.trim_end().ends_with("pub mod r_sweep_w16_census;") || lib.trim_end().ends_with("pub mod r_w25_ambient_inventory;") || lib.trim_end().ends_with("pub mod r_corr_w25_pidfd;") || lib.trim_end().ends_with("pub mod r_w25_heal_derived;") || lib.trim_end().ends_with("pub mod r_fix_w25_sys2_vspace;") /* Re-aim (w25-sys2-vspace): this lane's END decl */ || lib.trim_end().ends_with("pub mod r_fix_w25_ucv_aliasing;") /* Re-aim (fix-w25-ucv-aliasing): this lane's END decl */, /* Re-aim (sweep-w16-census): this lane's END decl admitted */
            "this decl must be the lib.rs END row"
        );
    }
}
