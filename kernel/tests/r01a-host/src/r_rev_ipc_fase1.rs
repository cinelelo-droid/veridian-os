//! Review lane `rev-ipc-fase1` — hostile independent review pins for
//! lane `ipc-fase1` @`eabe49580` (PR #102 — IPC Fase 1 of the evolution
//! program: the per-TCB IPC buffer (`SYS_TCB_SET_IPC_BUFFER`, row 87)
//! + the explicit receive window + decision A semantics
//! (`SYS_ERR_IPC_NO_RECV_SLOTS = u64::MAX - 20`); review doc
//! `docs/reviews/REVIEW_IPC_FASE1.md`). Read-only on production files
//! and on the lane's own files: every committed claim was re-derived
//! first-hand — the `rev_*` legs re-execute the veto/sweep/
//! revalidation/reclaim disciplines against the mounted
//! `CapabilitySpace`/`IpcEndpoint`/`THREADS` mirror, drive
//! `veridian-ipc-model` directly, and the source pins assert the
//! reviewed shapes verbatim.
//!
//! Verdict REVISE — 0c/2M/3m/2n. Defect pins (`defect_*`) assert the
//! FIXED shape and are expected-red on this head:
//!
//! - F-IPC1-REV-1 (M): receive-path deposits consult the SENDER's
//!   buffer, never the receiver's. `ipc_deposit_commit_leg`'s slot
//!   plan reads `tcb.ipc_buffer` where `tcb` is the *peer* argument
//!   (space.rs — `THREADS[peer_idx]`), and every "popped sender →
//!   running receiver" call site passes `peer = sender` +
//!   `deposit_root = receiver's root` (syscall/mod.rs — the SYS_RECV
//!   arm and the three SYS_REPLY_RECV receive legs). (a) A buffered
//!   receiver's declared window is NEVER consulted for placement on
//!   those deliveries — `slot_plan` falls to `FreeScan`, caps land at
//!   the root free-scan (≥16), and `cap_slots` report root indices,
//!   not `recv_dest_cnode[recv_first_slot + i]` — the phase's central
//!   deposit-through-window semantics exist only on the send-side
//!   delivery arms. (b) A buffered sender's `recv_*` fields —
//!   arbitrary user bytes, never zeroed (F-IPC1-REV-4) — are resolved
//!   against the RECEIVER's root: a crafted pair steers the sender's
//!   caps into any insert-writable CNode of the receiver's space that
//!   has empty slots, and a non-resolving one makes the receiver's
//!   syscall error `u64::MAX` because of a sender's buffer state —
//!   the rule-3 break, compounded by the untyped stamp
//!   (F-IPC1-REV-3). (c) The spec's commit-time window revalidation
//!   (empty slots, live CNode, valid CDT under the same hold)
//!   consults the wrong party's window on this path entirely.
//! - F-IPC1-REV-2 (M): the reply-leg WindowRefused arm consumes
//!   `reply_owed` — taken by `.take()` before the deposit leg, the
//!   WindowRefused arm returns `SYS_ERR_IPC_NO_RECV_SLOTS` without
//!   restoring it (the generic arm right below DOES restore), while
//!   the ratified ADR says "restaura reply_owed" and the model's
//!   `reply_deliver` leaves it standing (the lane's own directed test
//!   asserts `reply_owed == Some(client)` after ReplyRefused). The
//!   server's reply authority is destroyed mid-flight; the client
//!   stays reply-waiting on a channel that can never deliver — only
//!   its own timeout resolves it.
//! - F-IPC1-REV-3 (m): commit-time WindowRefused is untyped on the
//!   send/receive legs — the SYS_SEND commit `Err(err)` catch-all
//!   requeues the receiver and returns `u64::MAX` to the sender; the
//!   SYS_RECV catch-all stamps the popped sender
//!   `pending_send_error = u64::MAX` (and the receiver returns MAX).
//!   Only the CALL and REPLY arms type it (`DepositCommitError::
//!   WindowRefused` → `SYS_ERR_IPC_NO_RECV_SLOTS`). Reachable: the
//!   pre-pop consult and the commit are separate `CAP_SPACE`
//!   acquisitions, and the buffer is a user-writable shared frame —
//!   the window bytes can change between them.
//! - F-IPC1-REV-4 (m): `zero_buffer` is dead code — the
//!   `SYS_TCB_SET_IPC_BUFFER` bind arm `core::mem::replace`s the
//!   binding without ever scrubbing the frame, so the ABI's
//!   "reserved must be zero on bind" contract is unenforced and a
//!   bound buffer's `recv_*` fields are arbitrary user bytes
//!   consulted as a window declaration (the REV-1 poison source).
//! - F-IPC1-REV-5 (m): `ipc_copyout_mitigate` writes
//!   `frame.rsi = message.info.label` — the frozen contract's
//!   mitigation table and the ADR both say `RDX = label`
//!   (RDX=label, RDI=badge, R9=cap_count, R12=first_slot). The lane
//!   doc's cell follows the code; the normative contract is the ABI
//!   authority — a receiver cleaning up per contract reads RDX and
//!   gets garbage.
//! - F-IPC1-REV-6 (n): stale mechanism claims — the ADR and
//!   `shared/src/syscall_abi.rs`'s row-87 doc claim a
//!   `FrameObject.ipc_buffer_ref_count` field "impede
//!   free_frame_object" / "pinned until unbind"; no such field
//!   exists — the shipped pin is the `any_ipc_buffer_binding` THREADS
//!   scan consulted inside `free_frame_object`.
//! - F-IPC1-REV-7 (n): the lane's own host pin corpus never exercises
//!   a deposit THROUGH a declared window — the `Window` slot plan and
//!   the receive-path consults (the REV-1 locus) carry zero
//!   behavioral coverage; every pin stops at the veto/sweep/
//!   revalidation surface, which is exactly how REV-1 shipped
//!   unnoticed.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, IpcCallPop, IpcSendOutcome};
    use crate::ipc::buffer::{test_clear_ipc_buffers, test_register_ipc_buffer, IpcBufferBinding};
    use crate::ipc::endpoint::ReceiveResult;
    use crate::ipc::message::{MessageInfo, MessageRegisters};
    use crate::mm::address::PhysAddr;
    use crate::sched::scheduler::{any_ipc_buffer_binding, TestTcb, ThreadEntry, THREADS};
    use crate::sched::tcb::{BlockedOn, ThreadState};
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;
    use veridian_ipc_model::{Action, Dir, Event, Model, Obj, WaitState};
    use veridian_shared::syscall_abi::IpcBufferAbi;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-ipc-fase1.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_IPC_FASE1.md";
    const ADR: &str = "docs/adr/IPC-FASE1.md";
    const LANEPIN: &str = "kernel/tests/r01a-host/src/r_ipc_fase1.rs";
    const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const BUFFER: &str = "kernel/src/ipc/buffer.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const SYSCALL_ABI: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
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

    // ---------------------------------------------------------------
    // Re-executed on the mounted machinery — the lane's claimed
    // disciplines, verified first-hand.
    // ---------------------------------------------------------------

    /// Rules 1–2 re-executed: a cap-carrying send against a buffered
    /// receiver whose window cannot hold it is refused BEFORE the pop
    /// — the head receiver is never popped, requeued, or skipped.
    #[test]
    fn rev_veto_never_moves_the_refused_head() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..3 {
            install(i);
        }
        let (mut space, root, _dest, ep) = space_with_endpoint();
        let buf = mk_windowed_buffer(DEST_CPTR, 0, 0);
        bind(0, 0xF10, 0xB010_0000, &buf, root);
        assert!(matches!(
            space.endpoint_mut(ep).expect("ep").receive(0),
            ReceiveResult::Blocked
        ));
        match space
            .ipc_endpoint_send_window_checked(ep, 1, msg_with_caps(1), 0)
            .expect("endpoint live")
        {
            IpcSendOutcome::WindowRefused => {}
            _ => panic!("cap send vs windowless buffered receiver must refuse"),
        }
        assert_eq!(
            space.endpoint_mut(ep).expect("ep").peek_recv_candidate(),
            Some(0),
            "the refused head receiver stays queued"
        );
        // No receiver-skipping: a cap-free send still delivers to it.
        match space
            .ipc_endpoint_send_window_checked(ep, 2, MessageRegisters::one_word(0, 3), 0)
            .expect("endpoint live")
        {
            IpcSendOutcome::Delivered { receiver_idx, .. } => assert_eq!(receiver_idx, 0),
            _ => panic!("cap-free sender must deliver to the standing receiver"),
        }
    }

    /// Rule 3 re-executed: the receive sweep dequeues a blocked sender
    /// whose caps the buffered receiver's window cannot hold, stamps
    /// the typed error for its resume, and serves the next sender.
    #[test]
    fn rev_sweep_evicts_and_stamps_refused_senders() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..4 {
            install(i);
        }
        let (mut space, root, _dest, ep) = space_with_endpoint();
        let buf = mk_windowed_buffer(DEST_CPTR, 0, 0);
        bind(2, 0xF11, 0xB011_0000, &buf, root);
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
                .send(1, MessageRegisters::one_word(0, 8), 0),
            crate::ipc::endpoint::SendResult::Blocked
        ));
        let mut refused: heapless::Vec<usize, { crate::sched::scheduler::MAX_THREADS }> =
            heapless::Vec::new();
        match space
            .ipc_endpoint_recv_window_checked(ep, 2, &mut refused)
            .expect("endpoint live")
        {
            ReceiveResult::Received { sender_idx, .. } => assert_eq!(sender_idx, 1),
            ReceiveResult::Blocked => panic!("the fitting sender must serve the receiver"),
            ReceiveResult::WouldBlock => unreachable!("blocking recv never resolves would-block"),
            ReceiveResult::FaultNotification { .. } => {
                panic!("no fault was recorded")
            }
        }
        assert_eq!(refused.as_slice(), &[0]);
        assert_eq!(
            read(0, |t| t.pending_send_error),
            Some(crate::syscall::SYS_ERR_IPC_NO_RECV_SLOTS),
            "the refused sender's resume reads the typed error"
        );
    }

    /// Rule 5 re-executed: a refused CALL pop reports WindowRefused —
    /// the client never enters the reply wait — while a cap-free call
    /// still delivers through the same checked op.
    #[test]
    fn rev_call_pop_refused_then_fitting_call_delivers() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..2 {
            install(i);
        }
        let (mut space, root, _dest, ep) = space_with_endpoint();
        let buf = mk_windowed_buffer(DEST_CPTR, 0, 0);
        bind(0, 0xF12, 0xB012_0000, &buf, root);
        assert!(matches!(
            space.endpoint_mut(ep).expect("ep").receive(0),
            ReceiveResult::Blocked
        ));
        match space
            .ipc_endpoint_call_pop_checked(ep, 2)
            .expect("endpoint live")
        {
            IpcCallPop::WindowRefused => {}
            _ => panic!("a cap-carrying call vs a windowless receiver refuses"),
        }
        assert_eq!(
            space.endpoint_mut(ep).expect("ep").peek_recv_candidate(),
            Some(0)
        );
        match space
            .ipc_endpoint_call_pop_checked(ep, 0)
            .expect("endpoint live")
        {
            IpcCallPop::Popped(peer) => assert_eq!(peer.idx, 0),
            _ => panic!("a cap-free call still delivers"),
        }
    }

    /// Commit-time revalidation re-executed: occupied slot, short
    /// window, unresolvable dest cptr, rootless buffered receiver all
    /// refuse; a cap-free consult always fits (HYBRID).
    #[test]
    fn rev_window_revalidation_battery() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        let (mut space, root, dest, _ep) = space_with_endpoint();
        space
            .test_insert_cap(
                dest,
                2,
                Capability::new(CapType::Endpoint, CapRights::ALL, 0xB1),
            )
            .expect("occupy dest slot 2");
        let buf = mk_windowed_buffer(DEST_CPTR, 2, 2);
        bind(0, 0xF13, 0xB013_0000, &buf, root);
        assert!(!space.ipc_recv_window_fits(0, 1), "occupied slot refuses");
        let buf2 = mk_windowed_buffer(DEST_CPTR, 0, 1);
        bind(0, 0xF13, 0xB013_0000, &buf2, root);
        assert!(space.ipc_recv_window_fits(0, 1), "empty window admits");
        assert!(!space.ipc_recv_window_fits(0, 2), "short window refuses");
        let buf3 = mk_windowed_buffer(62, 0, 1);
        bind(0, 0xF13, 0xB013_0000, &buf3, root);
        assert!(!space.ipc_recv_window_fits(0, 1), "dead dest cptr refuses");
        write(0, |t| t.cspace_root = None);
        assert!(
            !space.ipc_recv_window_fits(0, 1),
            "rootless receiver refuses"
        );
        assert!(space.ipc_recv_window_fits(0, 0), "cap-free consult fits");
    }

    /// The binding-as-pin re-executed: `any_ipc_buffer_binding` sees a
    /// bound frame while any TCB holds it and clears with the last
    /// unbind — the `free_frame_object` consult is the only gate.
    #[test]
    fn rev_binding_scan_is_the_frame_pin() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        install(1);
        let buf = mk_windowed_buffer(DEST_CPTR, 0, 0);
        bind(0, 0xF14, 0xB014_0000, &buf, 0);
        assert!(any_ipc_buffer_binding(0xF14));
        assert!(!any_ipc_buffer_binding(0xF15));
        bind(1, 0xF14, 0xB014_1000, &buf, 0);
        write(0, |t| t.ipc_buffer = None);
        assert!(any_ipc_buffer_binding(0xF14), "thread 1 still binds it");
        write(1, |t| t.ipc_buffer = None);
        assert!(!any_ipc_buffer_binding(0xF14));
        let sched = flat(&read_anchor(SCHED));
        assert!(sched.contains("fnany_ipc_buffer_binding(frame_obj_id:u64)->bool"));
        assert!(sched.contains("entry.tcb.ipc_buffer=None"));
    }

    /// The send-side window deposit re-executed: the one delivery
    /// shape where the commit peer IS the window owner — a queued
    /// buffered receiver's declared window governs the slot plan and
    /// the cap lands at `recv_dest_cnode[recv_first_slot + i]`. (The
    /// receive-side shape is F-IPC1-REV-1 — peer = sender there.)
    #[test]
    fn rev_send_side_deposit_lands_through_the_declared_window() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        install(1);
        let (mut space, root, dest, ep) = space_with_endpoint();
        // Receiver's window: dest CNode slots [5, 5+2).
        let buf = mk_windowed_buffer(DEST_CPTR, 5, 2);
        bind(0, 0xF16, 0xB016_0000, &buf, root);
        write(0, |t| {
            t.state = ThreadState::BlockedOnReceive;
            t.generation = 9;
        });
        // The root cap must carry the real (gen-checked) object handle —
        // `deposit_ipc_caps_plan_leg`'s `slot_matches_handle` refuses a
        // bare id.
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root object handle");
        write(0, |t| {
            t.cspace_root = Some(Capability::for_object(
                CapType::CNode,
                CapRights::ALL,
                root_handle,
            ));
        });
        // Peer = the receiver itself (the SYS_SEND arm's commit shape).
        // The deposited cap must carry the endpoint's real object
        // handle (gen-checked `cap_names_live_object`) — fetch the
        // stored slot cap (`CapRights::ALL` covers GRANT).
        let cap = space
            .test_slot_cap(root, EP_SLOT)
            .expect("endpoint slot cap");
        assert_eq!(cap.object_handle().id, ep);
        let (slots, deposited, ()) = space
            .ipc_deposit_and_commit(
                0,
                9,
                ThreadState::BlockedOnReceive,
                None,
                |_| Ok(([Some(cap), None, None], 1)),
                |_tcb, _slots, _count| (),
            )
            .expect("deposit must commit");
        assert_eq!(deposited, 1);
        assert_eq!(slots[0], 5, "the declared window slot, not root freescan");
        assert!(
            space.test_slot_cap(dest, 5).is_some(),
            "the cap landed inside the declared dest CNode"
        );
        assert!(
            space.test_slot_cap(root, 16).is_none(),
            "root freescan never ran"
        );
    }

    // ---------------------------------------------------------------
    // Model legs — `veridian-ipc-model` re-driven first-hand.
    // ---------------------------------------------------------------

    /// The model's send-side veto: a refused send resolves to the
    /// terminal `Erred` record — WindowRefused logged, the head
    /// receiver's queue place and `caps` ledger untouched (I7's field
    /// evidence).
    #[test]
    fn rev_model_veto_leaves_receiver_and_queue_untouched() {
        let mut m = Model::new();
        m.step(Action::SetWindow {
            t: 0,
            window: Some(0),
        });
        m.step(Action::Attempt {
            t: 0,
            obj: Obj::Endpoint(0),
            dir: Dir::Recv,
            deadline: None,
        });
        m.step(Action::Attempt {
            t: 1,
            obj: Obj::Endpoint(0),
            dir: Dir::Send,
            deadline: None,
        });
        assert!(
            m.log.iter().any(|e| matches!(
                e,
                Event::WindowRefused {
                    wait: 0,
                    receiver: 0,
                    queue_len: 1,
                    receiver_caps: 0
                }
            )),
            "the veto event records receiver/queue evidence"
        );
        // I7 field evidence: the receiver's queue place stands
        // (Queued+linked), and the refused SEND resolves to the
        // terminal `Erred` record — a wait that was never queued (the
        // sender never parked, the send queue gained nothing).
        assert_eq!(m.waits.len(), 2);
        assert_eq!(m.wait(0).unwrap().state, WaitState::Queued);
        assert!(m.wait(0).unwrap().linked);
        assert_eq!(m.wait(1).unwrap().state, WaitState::Erred);
        assert_eq!(m.threads[0].caps, 0, "no caps were deposited");
        // The receiver's own timeout still lapses the standing wait —
        // the veto did not consume or wedge it.
        m.step(Action::TimerFire { wait: 0 });
        m.step(Action::FirePurge { idx: 0 });
        assert!(!m.wait(0).unwrap().linked);
        m.step(Action::Consume { wait: 0 });
        assert_eq!(m.wait(0).unwrap().state, WaitState::TimedOut);
        // Unbind the window and re-receive: a later send delivers
        // normally (HYBRID — an unbuffered receiver consults no
        // window).
        m.step(Action::SetWindow { t: 0, window: None });
        m.step(Action::Attempt {
            t: 0,
            obj: Obj::Endpoint(0),
            dir: Dir::Recv,
            deadline: None,
        });
        m.step(Action::Attempt {
            t: 2,
            obj: Obj::Endpoint(0),
            dir: Dir::Send,
            deadline: None,
        });
        assert_eq!(m.wait(2).unwrap().state, WaitState::Popped);
    }

    /// The model's reply-leg veto consults the CALLER's window before
    /// touching the owed binding — `ReplyRefused` leaves `reply_owed`
    /// standing (the shape production's WindowRefused arm violates —
    /// F-IPC1-REV-2).
    #[test]
    fn rev_model_reply_refusal_keeps_reply_owed_standing() {
        let mut m = Model::new();
        m.step(Action::SetWindow {
            t: 1,
            window: Some(0),
        });
        m.step(Action::Attempt {
            t: 0,
            obj: Obj::Endpoint(0),
            dir: Dir::Recv,
            deadline: None,
        });
        m.step(Action::Attempt {
            t: 1,
            obj: Obj::Endpoint(0),
            dir: Dir::Call,
            deadline: None,
        });
        // The call's own delivery consults the RECEIVER's window (t0
        // is unbuffered → fits) and pops wait 0; the reply debt is
        // recorded only once the commit leg runs.
        assert_eq!(m.wait(0).unwrap().state, WaitState::Popped);
        m.step(Action::Revalidate { wait: 0 });
        m.step(Action::Deposit { wait: 0 });
        m.step(Action::Commit { wait: 0 });
        assert_eq!(
            m.threads[0].reply_owed,
            Some(1),
            "the delivered call owes the server a reply binding"
        );
        m.step(Action::ReplyDeliver { wait: 1 });
        assert!(
            m.log
                .iter()
                .any(|e| matches!(e, Event::ReplyRefused { wait: 1 })),
            "the caller's window refused the reply leg"
        );
        assert_eq!(
            m.threads[0].reply_owed,
            Some(1),
            "F-IPC1-REV-2 model evidence: the owed binding stands"
        );
    }

    /// The model's receive sweep: each queued sender whose caps the
    /// buffered receiver's window cannot hold is evicted with
    /// `pending_err = ERR_NO_RECV_SLOTS` + Ready; the receiver binds.
    #[test]
    fn rev_model_recv_sweep_evicts_nonfitting_senders() {
        let mut m = Model::new();
        m.step(Action::SetWindow {
            t: 2,
            window: Some(0),
        });
        m.step(Action::Attempt {
            t: 0,
            obj: Obj::Endpoint(0),
            dir: Dir::Send,
            deadline: None,
        });
        m.step(Action::Attempt {
            t: 1,
            obj: Obj::Endpoint(0),
            dir: Dir::Send,
            deadline: None,
        });
        m.step(Action::Attempt {
            t: 2,
            obj: Obj::Endpoint(0),
            dir: Dir::Recv,
            deadline: None,
        });
        for t in [0usize, 1] {
            assert_eq!(
                m.threads[t].pending_err,
                Some(veridian_ipc_model::ERR_NO_RECV_SLOTS),
                "swept sender carries the typed error"
            );
        }
        assert!(m
            .log
            .iter()
            .any(|e| matches!(e, Event::ErrorWake { wait: 0 })));
        // The receiver parked — RECV never erred because of a sender.
        assert!(m.threads[2].bound_wait.is_some());
    }

    // ---------------------------------------------------------------
    // Production anchors — the reviewed shapes, verbatim.
    // ---------------------------------------------------------------

    /// The row-87 bind door's real gate battery: Tcb cap + WRITE, the
    /// bound/isolation resolves, the `blocked_on` refusal stands
    /// before the frame resolve, and the binding is replaced under
    /// ONE `CAP_SPACE -> THREADS[t]` hold.
    #[test]
    fn rev_bind_door_gates_and_one_hold() {
        let sc = flat(&read_anchor(SYSCALL_MOD));
        // Locate the SYS_TCB_SET_IPC_BUFFER arm.
        let arm_at = sc
            .find("SYS_TCB_SET_IPC_BUFFER=>")
            .expect("row-87 dispatch arm");
        let arm = &sc[arm_at..arm_at + 6000];
        assert!(arm.contains("CapType::Tcb"), "Tcb typed cptr lookup");
        assert!(arm.contains("bound_tcb_thread_idx"), "bound-target resolve");
        assert!(
            arm.contains("ensure_tcb_target_isolation"),
            "target isolation gate"
        );
        assert!(
            arm.contains("tcb.blocked_on.is_some()"),
            "an IPC-blocked target refuses the rebind"
        );
        assert!(
            arm.contains("resolve_ipc_buffer_frame(target_root.id,frame.rsi)"),
            "the frame resolves in the TARGET's root"
        );
        assert!(
            arm.contains("core::mem::replace(&muttcb.ipc_buffer,binding)"),
            "the binding replaces under the single hold"
        );
        // resolve_ipc_buffer_frame's battery: Frame + R|W + live +
        // page-sized.
        let space = flat(&read_anchor(SPACE));
        let rf_at = space
            .find("fnresolve_ipc_buffer_frame")
            .expect("frame resolver");
        let rf = &space[rf_at..rf_at + 4000];
        for tok in [
            "CapType::Frame",
            "CapRights::READ",
            "CapRights::WRITE",
            "cap_names_live_object",
            "size_bits()<12",
        ] {
            assert!(rf.contains(tok), "frame gate missing: {tok}");
        }
    }

    /// The checked ops fuse consult+pop under one CAP_SPACE hold, and
    /// the sweep's consult reads the RECEIVER's binding (the
    /// REV-1-affected leg is only the deposit — the sweep itself
    /// consults `receiver_idx` correctly).
    #[test]
    fn rev_checked_ops_and_receiver_keyed_sweep() {
        let space = flat(&read_anchor(SPACE));
        for tok in [
            "fnipc_endpoint_send_window_checked",
            "fnipc_endpoint_call_pop_checked",
            "fnipc_endpoint_recv_window_checked",
            "fnipc_endpoint_pop_send_window_checked",
            "fnipc_skip_refused_senders",
            "fnipc_recv_window_fits",
            "fnresolve_ipc_window",
            "fnipc_deposit_commit_leg",
            "peek_recv_candidate",
            "peek_send_candidate",
        ] {
            assert!(space.contains(tok), "space.rs missing {tok}");
        }
        // The sweep's fit consult keys the RECEIVER's TCB — the
        // deposit leg's consult keys the peer's (the REV-1 defect).
        assert!(space.contains("tcb.ipc_buffer,"));
        // WindowRefused error variant exists and is typed.
        assert!(space.contains("WindowRefused(&'staticstr)"));
        // The reclaim funnel consults the binding scan.
        assert!(space.contains("crate::sched::scheduler::any_ipc_buffer_binding(obj_id)"));
        assert!(space.contains("PinReason::IpcBuffer"));
    }

    /// The structural witness for F-IPC1-REV-1: every receive-path
    /// deposit site passes the popped SENDER as the commit peer with
    /// the receiver's root as the deposit destination — while the
    /// leg's window consult reads `tcb.ipc_buffer` (the peer's).
    #[test]
    fn rev_recv_path_deposit_peer_is_the_sender() {
        let sc = flat(&read_anchor(SYSCALL_MOD));
        // SYS_RECV arm: peer = sender_idx, root = receiver's.
        assert!(sc.contains("ipc_deposit_and_commit(sender_idx,sender.generation,ThreadState::BlockedOnSend,Some(receiver_root),"));
        // SYS_REPLY_RECV next-client + receive legs: peer = the
        // popped client, root = the server's.
        assert!(
            sc.matches("ThreadState::BlockedOnSend,Some(server_root)")
                .count()
                >= 2,
            "the reply-recv receive legs deposit into the server root"
        );
        // The leg's window consult keys the peer's binding.
        let space = flat(&read_anchor(SPACE));
        let leg_at = space
            .find("fnipc_deposit_commit_leg")
            .expect("deposit commit leg");
        let leg = &space[leg_at..leg_at + 7000];
        assert!(
            leg.contains("tcb.ipc_buffer.as_ref().map(|b|b.phys)"),
            "the window is read off the commit peer's TCB"
        );
        assert!(leg.contains("read_recv_window"));
        // The sweep's consult — `ipc_recv_window_fits(receiver_idx)`
        // — keys the receiver's own TCB correctly.
        let fits_at = space
            .find("fnipc_recv_window_fits")
            .expect("window-fit consult");
        let fits = &space[fits_at..fits_at + 2500];
        assert!(fits.contains("with_tcb_mut(receiver_idx,"));
    }

    /// Phys-only buffer access: every helper resolves `phys` through
    /// `buffer_ptr`/`to_virt`; the recorded `user_vaddr` is never a
    /// dereference path.
    #[test]
    fn rev_buffer_access_is_phys_only() {
        let buf = flat(&read_anchor(BUFFER));
        assert!(buf.contains("fnbuffer_ptr(phys:PhysAddr)"));
        assert!(buf.contains("phys.to_virt()"));
        for helper in [
            "fnread_recv_window",
            "fnread_send_cptrs",
            "fnread_send_words",
            "fnwrite_output",
            "fnzero_buffer",
        ] {
            assert!(buf.contains(helper), "buffer.rs missing {helper}");
        }
        // `user_vaddr` only ever appears as the binding's recorded
        // field — never dereferenced (no `*`, no `->`, no `as *const`).
        let src = read_anchor(BUFFER);
        for line in src.lines() {
            let l = line.trim();
            if l.contains("user_vaddr") {
                assert!(
                    l.starts_with("pub user_vaddr")
                        || l.starts_with("///")
                        || l.starts_with("//!")
                        || l.starts_with("//"),
                    "user_vaddr used outside the field decl: {l}"
                );
            }
        }
    }

    /// Wire + contract surface: the typed error is MAX-20 with the
    /// lapse-band floor re-pointed; the contract carries the error
    /// table row + the R13-reserved wording; the manifest carries row
    /// 87, the arm row, and the census updates.
    #[test]
    fn rev_wire_surface_typed_error_and_manifest() {
        for abi in [SYSCALL_ABI, SHARED_ABI] {
            let s = flat(&read_anchor(abi));
            assert!(
                s.contains("SYS_ERR_IPC_NO_RECV_SLOTS"),
                "{abi} missing the typed error"
            );
        }
        let abi = flat(&read_anchor(SYSCALL_ABI));
        assert!(abi.contains("u64::MAX-20"), "error value = u64::MAX - 20");
        assert!(
            abi.contains("SYS_TCB_SET_IPC_BUFFER:u64=87"),
            "row 87 constant"
        );
        // The lapse-band floor rides the new lowest member — the
        // normative floor lives on the shared twin.
        let shared = flat(&read_anchor(SHARED_ABI));
        assert!(
            shared.contains("LAPSE_BAND_FLOOR:u64=SYS_ERR_IPC_REPLY_LOST")
                || shared.contains("LAPSE_BAND_FLOOR:u64=SYS_ERR_NOTIFICATION_UNBADGED")
                || shared.contains("LAPSE_BAND_FLOOR:u64=u64::MAX-25"), /* Re-aim (merge-corr-ipc-fase5): union keeps both armed-floor disjuncts */
            /* Re-aim (ipc-fase5): fase-4's UNBADGED (MAX-27) is the true lowest member */ /* Re-aim (merge-w13-guest-oom union): ipc-fase4 armed SYS_ERR_NOTIFICATION_UNBADGED (MAX-27) -- the floor re-points to the new lowest armed refusal */ /* Re-aim (merge-corr-ipc-fase2): floor re-points to WOULD_BLOCK — renumbered to MAX-25 at corr */
            "the error-band floor tracks the new member"
        );
        let manifest = flat(&read_anchor(MANIFEST));
        assert!(manifest.contains("SYS_TCB_SET_IPC_BUFFER:u64=87"));
        assert!(manifest.contains("armSYS_TCB_SET_IPC_BUFFER"));
        assert!(manifest.contains("tailSYS_TCB_SET_IPC_BUFFER->u64::MAX"));
        assert!(manifest.contains("SYS_ERR_IPC_NO_RECV_SLOTS:u64=u64::MAX-20"));
        assert!(
            (manifest.contains("arms=89") && manifest.contains("members=91")
                || manifest.contains("arms=88") && manifest.contains("members=90")) /* Re-aim (merge-corr-ipc-fase2): +NBSEND arm +2 members at fused tip */ /* Re-aim (ipc-fase2): +2 arms/members — NBSEND/NBRECV */
        ); /* Re-aim (corr-ipc-fase1): merged-tip census re-derived — A-D1-12 + A-D1-9 arms fused + IPC row renumbered 86→87 */
        assert!(manifest.contains("IpcBufferAbirepr(C)"));
        // The contract carries the typed error + the row-87 shape +
        // the deprecated-with-buffer wording + the mitigation table.
        let contract = flat(&read_anchor(CONTRACT));
        assert!(contract.contains("SYS_ERR_IPC_NO_RECV_SLOTS"));
        assert!(contract.contains("SYS_TCB_SET_IPC_BUFFER"));
        assert!(contract.contains("IpcBufferAbi"));
        // R13 is the reserved receive-window row now — pass 0.
        let fp = flat(&read_anchor(FASTPATH));
        assert!(fp.contains("rx_frame.r13=0"));
        assert_eq!(
            fp.matches("ipc_buffer.is_some()").count(),
            3,
            "the three fastpath bails: bound receiver, bound server, bound client"
        );
    }

    /// The buffered-envelope helpers exist and the SYS_SEND/SYS_CALL
    /// arms consult the caller's binding for `send_words`/`send_cptrs`.
    #[test]
    fn rev_buffered_envelope_helpers_wired() {
        let helpers = flat(&read_anchor(HELPERS));
        for tok in [
            "fnwrite_recv_output_buffered_or",
            "fnwrite_recv_output_to_vspace_buffered_or",
            "fnresolve_send_caps_buffered",
            "fnipc_copyout_mitigate",
            "read_send_cptrs",
        ] {
            assert!(helpers.contains(tok), "helpers.rs missing {tok}");
        }
        let sc = flat(&read_anchor(SYSCALL_MOD));
        assert_eq!(
            sc.matches("read_send_words(binding.phys").count(),
            4, /* Re-aim (merge-corr-ipc-fase3): fase-3 verbatim reply envelope + plan_leg consolidation */
            "SYS_SEND + SYS_CALL read buffered extra words"
        );
        assert!(
            sc.matches("resolve_send_caps_buffered(&root,extra_caps,binding.phys)")
                .count()
                >= 3,
            "SYS_SEND/CALL/REPLY_RECV resolve buffered send cptrs"
        );
        assert!(sc.contains("write_recv_output_buffered_or"));
        let tcb = flat(&read_anchor(TCB));
        assert!(
            tcb.contains("ipc_buffer:Option<crate::ipc::buffer::IpcBufferBinding>"),
            "the TCB carries the binding"
        );
    }

    // ---------------------------------------------------------------
    // Defect pins — assert the FIXED shape; expected-red on this head.
    // ---------------------------------------------------------------

    /// F-IPC1-REV-1 (M): the deposit leg's window consult must key
    /// the deposit OWNER (the receiver whose root takes the caps),
    /// not the commit peer. The receive-path arms pass
    /// `peer = sender` + `deposit_root = receiver's root`, so the
    /// leg needs a window source distinct from `tcb.ipc_buffer`.
    /// Asserts the fixed shape: the deposit commit carries a window
    /// source parameter for the deposit owner.
    #[test]
    fn defect_M_ipc1_rev1_recv_deposit_consults_receiver_window() {
        let space = flat(&read_anchor(SPACE));
        let leg_at = space
            .find("fnipc_deposit_commit_leg")
            .expect("deposit commit leg");
        // The signature must carry a window source for the deposit
        // owner (any name — `window_phys` / `window_owner` /
        // `recv_window`) — today the slot plan can only read the
        // peer's `tcb.ipc_buffer`.
        let sig_end = space[leg_at..]
            .find("->Result")
            .map(|i| leg_at + i)
            .expect("leg signature");
        let sig = &space[leg_at..sig_end.min(leg_at + 2500)];
        assert!(
            sig.contains("window"),
            "F-IPC1-REV-1: `ipc_deposit_commit_leg` has no window \
             source for the deposit owner — the leg reads the commit \
             PEER's `tcb.ipc_buffer`, so every receive-path deposit \
             (peer = popped sender, root = receiver's) consults the \
             sender's buffer or free-scans, never the receiver's \
             declared window"
        );
    }

    /// F-IPC1-REV-2 (M): the reply-leg WindowRefused arm must restore
    /// `reply_owed` — the ADR says "restaura reply_owed" and the
    /// model's `reply_deliver` leaves it standing; the generic arm
    /// right below already restores. Asserts the restore inside the
    /// WindowRefused arm.
    #[test]
    fn defect_M_ipc1_rev2_reply_refusal_restores_reply_owed() {
        let sc = flat(&read_anchor(SYSCALL_MOD));
        let arm_at = sc
            .find("Err(crate::cap::space::DepositCommitError::WindowRefused(err))=>{" /* Re-aim (merge-corr-ipc-fase3): fase-3 verbatim reply envelope + plan_leg consolidation */)
            .expect("reply-leg WindowRefused arm");
        let arm_end = sc[arm_at..]
            .find("returnSYS_ERR_IPC_NO_RECV_SLOTS")
            .map(|i| arm_at + i)
            .expect("typed refusal return");
        let arm = &sc[arm_at..arm_end + 60];
        assert!(
            arm.contains("reply_owed=Some(tx_idx)"),
            "F-IPC1-REV-2: the reply-leg WindowRefused arm consumes \
             reply_owed — the owed binding must be restored so the \
             refused reply can be re-attempted (ADR rule 6 + the \
             model's standing `reply_owed`)"
        );
    }

    /// F-IPC1-REV-3 (m): commit-time WindowRefused must carry the
    /// typed error on every leg — today only the CALL and REPLY
    /// commit arms discriminate it; SYS_SEND's `Err(err)` catch-all
    /// returns `u64::MAX` and SYS_RECV's stamps the sender
    /// `pending_send_error = u64::MAX`. Asserts the typed arm count
    /// covers the send/receive commit sites.
    #[test]
    fn defect_m_ipc1_rev3_commit_window_refusal_is_typed() {
        let sc = flat(&read_anchor(SYSCALL_MOD));
        let typed = sc.matches("DepositCommitError::WindowRefused").count();
        assert!(
            typed >= 4,
            "F-IPC1-REV-3: only {typed} typed WindowRefused commit \
             arms — the SEND/RECV commit legs still collapse the \
             refusal to u64::MAX (a sender refused at commit reads a \
             generic failure, not SYS_ERR_IPC_NO_RECV_SLOTS)"
        );
    }

    /// F-IPC1-REV-4 (m): the bind must scrub the frame — the ABI's
    /// "reserved must be zero on bind" contract needs the shipped
    /// `zero_buffer` (or equivalent) actually invoked on the bind
    /// path, else a bound buffer's `recv_*` fields are stale user
    /// bytes consulted as declarations.
    #[test]
    fn defect_m_ipc1_rev4_bind_scrubs_the_buffer() {
        let sc = flat(&read_anchor(SYSCALL_MOD));
        let buf = flat(&read_anchor(BUFFER));
        assert!(buf.contains("fnzero_buffer"), "the scrub helper must exist");
        assert!(
            sc.contains("zero_buffer"),
            "F-IPC1-REV-4: `zero_buffer` has no call site — the bind \
             arm replaces the binding without zeroing the frame, so \
             `recv_dest_cnode`/`recv_first_slot`/`recv_slot_count` \
             are arbitrary user bytes at the window consult"
        );
    }

    /// F-IPC1-REV-5 (m): the COPYOUT mitigation's label goes to RDX —
    /// the frozen contract's mitigation table (and the ADR) say
    /// RDX=label, RDI=badge, R9=cap_count, R12=first_slot; the code
    /// writes RSI.
    #[test]
    fn defect_m_ipc1_rev5_mitigate_writes_label_to_rdx() {
        let helpers = flat(&read_anchor(HELPERS));
        assert!(
            helpers.contains("frame.rdx=message.info.label"),
            "F-IPC1-REV-5: `ipc_copyout_mitigate` writes the label to \
             RSI — the contract binds RDX (a per-contract cleanup \
             reads RDX and misses it)"
        );
    }

    /// F-IPC1-REV-6 (n): the refcount mechanism claims must go — the
    /// shipped pin is the `any_ipc_buffer_binding` THREADS scan, and
    /// no `FrameObject.ipc_buffer_ref_count` field exists.
    #[test]
    fn defect_n_ipc1_rev6_refcount_claims_removed() {
        let adr = read_anchor(ADR);
        let shared = read_anchor(SHARED_ABI);
        assert!(
            !adr.contains("ipc_buffer_ref_count"),
            "F-IPC1-REV-6: the ADR still claims a FrameObject refcount \
             field — the pin is the THREADS binding scan"
        );
        assert!(
            !shared.contains("ipc_buffer_ref_count"),
            "F-IPC1-REV-6: the shared ABI doc still claims a refcount \
             pin — name `any_ipc_buffer_binding` instead"
        );
    }

    /// F-IPC1-REV-7 (n): the pin corpus must cover a deposit THROUGH
    /// a declared window — the Window slot plan and the receive-path
    /// consults carry zero behavioral coverage today (the REV-1
    /// locus shipped untested).
    #[test]
    fn defect_n_ipc1_rev7_window_deposit_is_pinned() {
        let pin = flat(&read_anchor(LANEPIN));
        assert!(
            pin.contains("ipc_deposit_and_commit(")
                || pin.contains("deposit_ipc_caps_plan_leg(")
                || pin.contains("IpcDepositSlotPlan::Window"),
            "F-IPC1-REV-7: no host pin exercises a deposit through \
             the declared window — the veto/sweep surface is pinned \
             but the cap-landing leg is not (the REV-1 defect shipped \
             underneath it)"
        );
    }

    // ---------------------------------------------------------------
    // Bookkeeping — review-lane artifacts + registration.
    // ---------------------------------------------------------------
    #[test]
    fn bookkeeping_review_artifacts_exist_and_register() {
        let root = repo_root();
        for p in [REVIEW_DOC, SIDECAR] {
            assert!(root.join(p).exists(), "{p} missing");
        }
        // TRACK-U: this lane's row is the END row (or a successor's).
        let tracker = read_anchor(TRACKER);
        let last_row = tracker
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("---"))
            .last()
            .expect("tracker has rows");
        assert!(
            last_row.starts_with("| rev-ipc-fase1 |") || successor_admits(last_row),
            "the review row is the END row: {last_row}"
        );
        // lib.rs END decl + sorted MODS/ROWS admits.
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("pub mod r_rev_ipc_fase1;"));
        let flat_lib = flat(&lib);
        assert!(
            flat_lib.contains("\"r_rev_ipc_fase1\","),
            "MODS admit missing"
        );
        assert!(
            flat_lib.contains("\"|rev-ipc-fase1|\","),
            "ROWS admit missing"
        );
        assert!(crate::successor_admits("pub mod r_rev_ipc_fase1;"));
        assert!(crate::successor_admits("| rev-ipc-fase1 | rev/ipc-fase1 |"));
        // The reviewed lane's admits are still present (read-only).
        assert!(flat_lib.contains("\"r_ipc_fase1\","));
        assert!(flat_lib.contains("\"|ipc-fase1|\","));
        // Sidecar carries the gate section grammar.
        let sidecar = read_anchor(SIDECAR);
        for tok in ["VERDICT", "GATES", "SCOPE"] {
            assert!(sidecar.contains(tok), "sidecar missing {tok}");
        }
        // The review doc carries the verdict grammar.
        let review = read_anchor(REVIEW_DOC);
        assert!(review.contains("F-IPC1-REV-1"));
        assert!(review.contains("REVISE") || review.contains("SOUND"));
    }
}
