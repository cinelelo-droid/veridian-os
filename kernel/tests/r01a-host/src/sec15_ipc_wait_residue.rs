//! Lane 15 (`sec-syscall-ipc`) — wait-instance residue hygiene.
//!
//! The permanent-wedge class: a `BlockedOnReceive` waiter that is live,
//! valid-generation, non-dying, non-timed-out yet reads STALE at every
//! `SYS_CALL` pop — pinned here as two executable facts against the REAL
//! `ipc::endpoint` / `ipc::notification` code (mounted by `#[path]`):
//!
//!   1. PARK-ENTRY DRAIN (`Tcb::begin_ipc_wait`): a running thread must
//!      never carry a dead intrusive link or an unconsumed wait outcome
//!      into a fresh block — residue either refuses the `push_*`
//!      eligibility gate (linkless block, the wedge) or fails the
//!      delivery gate at every later pop (`pending_ipc.is_some()`).
//!   2. REPLY PAIRING (`ipc::reply_wait`): both halves of the reply
//!      authority move together; a dead pairing is dropped, never
//!      re-published onto the server.
//!
//! The resume-edge drains and the dispatch-site gate/ordering contracts
//! are pinned by source assertions (`kernel_src`) — the scheduler and
//! `dispatch` itself are not part of the host facade.
//!
//! GLOBAL STATE: every test serialises on `TEST_LOCK` and installs a
//! fresh thread table up front.

#[cfg(test)]
mod tests {
    use crate::ipc::endpoint::{IpcEndpoint, ReceiveResult, SendResult};
    use crate::ipc::message::MessageRegisters;
    use crate::ipc::notification::Notification;
    use crate::ipc::reply_wait;
    use crate::sched::scheduler::{TestTcb, ThreadEntry, MAX_THREADS, THREADS};
    use crate::sched::tcb::ThreadState;

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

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

    /// A running thread carrying every residue shape the pre-fix paths
    /// could leave behind: dead intrusive links, an abandoned delivery
    /// receipt, a staged send error, notification bits, a stale
    /// deadline/timeout pair — plus a live reply pin that must SURVIVE.
    fn poison(idx: usize) {
        tcb(idx, |t| {
            t.prev_blocked = Some(7);
            t.next_blocked = Some(6);
            t.pending_ipc = Some(crate::sched::scheduler::TestPendingIpc {
                sender_idx: 3,
                sender_tid: 30,
            });
            t.pending_send_error = Some(u64::MAX);
            t.notification_bits = 0xDEAD;
            t.ipc_deadline = 0xFFFF;
            t.ipc_timed_out = true;
            // Lane-07 (reply-pin split): `reply_thread` is the
            // server-side obligation — a LIVE pin that must survive
            // (the thread owes thread 5 a reply). `reply_server` is the
            // caller-side wait pin — always residue on a running thread.
            t.reply_thread = Some(5);
            t.reply_server = Some(9);
        });
    }

    fn assert_drained(idx: usize) {
        tcb(idx, |t| {
            assert_eq!(t.prev_blocked, None, "dead prev link drained");
            assert_eq!(t.next_blocked, None, "dead next link drained");
            assert!(t.pending_ipc.is_none(), "abandoned receipt drained");
            assert!(t.pending_send_error.is_none(), "staged send error drained");
            assert_eq!(t.notification_bits, 0, "notification bits drained");
            assert_eq!(t.ipc_deadline, 0, "stale deadline drained");
            assert!(!t.ipc_timed_out, "stale timeout flag drained");
            assert_eq!(t.reply_server, None, "caller-side reply pin drained");
        });
    }

    // ─── Executable pins (real endpoint / notification code) ────────────

    /// THE wedge pin: a receiver re-parking with residue must land in the
    /// recv queue with a usable link — the pre-fix code left the dead
    /// fields in place, so `push_recv` refused (`prev_blocked.is_some()`)
    /// and the thread blocked INVISIBLE: no queue link, no wake edge.
    #[test]
    fn recv_park_drains_residue_and_links_the_waiter() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();
        poison(1);
        let r = ep.receive(1);
        assert!(matches!(r, ReceiveResult::Blocked));
        tcb(1, |t| assert_eq!(t.state, ThreadState::BlockedOnReceive));
        assert_drained(1);
        // The SERVER-side reply pin survives: a mid-chain server still
        // owes thread 5 a reply — a live obligation, not wait residue.
        // (The caller-side `reply_server` pin was drained above.)
        tcb(1, |t| assert_eq!(t.reply_thread, Some(5)));
        // And it is actually linked — reachable by a later sender's pop.
        assert_eq!(ep.recv_head(), Some(1));
        // A sender can now pop it: the wedge is closed.
        let popped = ep.pop_recv().expect("waiter reachable by pop");
        assert_eq!(popped.idx, 1);
    }

    /// The send-queue twin: residue must not refuse a fresh send park.
    #[test]
    fn send_park_drains_residue_and_links_the_waiter() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();
        poison(2);
        let r = ep.send(2, MessageRegisters::empty(), 0);
        assert!(matches!(r, SendResult::Blocked));
        tcb(2, |t| assert_eq!(t.state, ThreadState::BlockedOnSend));
        assert_drained(2);
        assert_eq!(ep.send_head(), Some(2));
        let popped = ep.pop_send().expect("sender reachable by pop");
        assert_eq!(popped.idx, 2);
    }

    /// `pending_ipc` residue on a parked receiver is precisely the field
    /// that read STALE at every SYS_CALL pop — park-entry drain means a
    /// queued waiter can never carry it.
    #[test]
    fn parked_waiter_never_carries_pending_ipc_residue() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut ep = IpcEndpoint::new();
        // Stage residue as a completed-but-unconsumed delivery.
        tcb(3, |t| {
            t.pending_ipc = Some(crate::sched::scheduler::TestPendingIpc {
                sender_idx: 0,
                sender_tid: 1,
            });
        });
        assert!(matches!(ep.receive(3), ReceiveResult::Blocked));
        tcb(3, |t| assert!(t.pending_ipc.is_none()));
        assert_eq!(ep.recv_head(), Some(3));
    }

    /// Notification waits get the same repair: dead links are unlinked
    /// when reachable, then every residue field is drained before the
    /// state write and push — a refused park would strand the thread in
    /// BlockedOnNotification with no wake edge.
    #[test]
    fn notification_wait_drains_residue_and_parks_linked() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut n = Notification::new();
        poison(4);
        // wait() returns None when the thread was queued (no pending bits).
        assert_eq!(n.wait(4), None);
        tcb(4, |t| {
            assert_eq!(t.state, ThreadState::BlockedOnNotification)
        });
        assert_drained(4);
        // signal() must now reach it through the queue: the live waiter
        // is popped (links unlinked) and handed back for the caller's
        // wake — the facade leaves state/notification_bits to the
        // caller's consume path, as production does.
        assert_eq!(n.signal(0xAB).map(|p| p.idx), Some(4));
        tcb(4, |t| {
            assert_eq!(t.prev_blocked, None);
            assert_eq!(t.next_blocked, None);
        });
    }

    /// The dying-waiter refusal still holds — drain must never resurrect
    /// a thread already judged dead.
    #[test]
    fn notification_wait_still_refuses_dying_thread() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        install_threads();
        let mut n = Notification::new();
        tcb(5, |t| t.dying = true);
        assert_eq!(n.wait(5), Some(0));
        tcb(5, |t| {
            assert_ne!(t.state, ThreadState::BlockedOnNotification)
        });
    }

    /// Reply-pairing primitives: the caller-side authority exists only
    /// while state + pin agree, and `begin` publishes them together.
    #[test]
    fn reply_wait_begin_pairs_both_halves_atomically() {
        let mut state = ThreadState::BlockedOnSend;
        let mut peer = None;
        // Pre-pairing shape: state moved but pin unset — must NOT
        // authenticate (the pre-fix chained arm produced exactly this).
        state = ThreadState::BlockedOnReceive;
        assert!(!reply_wait::belongs_to(state, peer, 9));
        reply_wait::begin(&mut state, &mut peer, 9);
        assert!(reply_wait::belongs_to(state, peer, 9));
        assert!(!reply_wait::belongs_to(state, peer, 10));
        assert!(!reply_wait::belongs_to(ThreadState::Ready, peer, 9));
    }

    // ─── Source-level pins (scheduler/dispatch paths the facade cannot
    //     execute) ──────────────────────────────────────────────────────

    fn kernel_src(rel: &str) -> String {
        std::fs::read_to_string(format!("{}/../../src/{}", env!("CARGO_MANIFEST_DIR"), rel))
            .unwrap_or_else(|e| panic!("read {rel}: {e}"))
    }

    fn fn_body<'a>(src: &'a str, name: &str) -> &'a str {
        let at = src.find(name).unwrap_or_else(|| panic!("fn {name}"));
        let rest = &src[at..];
        let end = rest
            .find("\n}")
            .map(|i| at + i)
            .unwrap_or_else(|| panic!("fn {name} end"));
        &src[at..end]
    }

    /// The timeout early-return abandons the wait without consuming its
    /// outcomes — every field a delivery could have committed behind the
    /// flag's back must be drained, or the next wait inherits it.
    #[test]
    fn timeout_resume_drains_every_wait_instance_field() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let src = kernel_src("sched/scheduler.rs");
        let body = fn_body(&src, "pub fn take_ipc_timeout");
        for drain in [
            "entry.tcb.pending_ipc = None",
            "entry.tcb.pending_send_error = None",
            "entry.tcb.reply_server = None",
            "entry.tcb.notification_bits = 0",
        ] {
            assert!(body.contains(drain), "take_ipc_timeout must drain {drain}");
        }
        // Lane-07 (reply-pin split): the SERVER-side pin
        // `reply_thread` must NOT be drained — a thread whose nested
        // call timed out still owes its own caller the reply.
        assert!(
            !body.contains("entry.tcb.reply_thread = None"),
            "take_ipc_timeout must NOT drain the server-side reply pin"
        );
        // And the drain must live inside the timed-out edge — a
        // non-timeout resume keeps its fields for the normal consume
        // paths (reply_thread is a live obligation there).
        let flag = body.find("if timed_out").expect("timeout edge");
        let first_drain = body.find("entry.tcb.pending_ipc = None").unwrap();
        assert!(
            flag < first_drain,
            "drains run under the timeout verdict, not on every resume"
        );
    }

    /// Every BlockedOnSend resume edge must consume a peer-staged
    /// `pending_send_error` — returning `frame.rax` unread hands back the
    /// live syscall number AND strands the error for the next wait.
    #[test]
    fn blocked_send_resumes_consume_pending_send_error() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let src = kernel_src("syscall/mod.rs");
        // SYS_SEND's arm is the reference; SYS_CALL must carry the same
        // consume on BOTH of its BlockedOnSend resume sites.
        let call_arm_at = src.find("SYS_CALL =>").expect("SYS_CALL arm");
        let reply_arm_at = src.find("SYS_REPLY_RECV =>").expect("REPLY_RECV arm");
        let call_arm = &src[call_arm_at..reply_arm_at];
        let consumes = call_arm.matches("pending_send_error.take()").count();
        // The merged SYS_CALL reaches BlockedOnSend through exactly one
        // resume edge (the `ep.send` Blocked arm); lane15's tree carried a
        // second manual re-park site that does not exist here. The contract
        // is: every BlockedOnSend resume in this arm consumes the error.
        assert!(
            consumes >= 1,
            "SYS_CALL must consume pending_send_error on every BlockedOnSend resume (found {consumes})"
        );
    }

    /// A reply target that fails `belongs_to` is a DEAD pairing — the
    /// server's pin must be dropped (take() already consumed it), never
    /// re-published; the live-but-transient frame-miss case keeps the pin.
    #[test]
    fn reply_recv_drops_dead_pairing_and_keeps_live_one() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let src = kernel_src("syscall/mod.rs");
        let not_waiting = src
            .find("reply target {} not waiting for server")
            .expect("dead-pairing diagnostic");
        let window = &src[not_waiting..not_waiting + 2500];
        let ret = window.find("return u64::MAX").expect("error return");
        let dead_arm = &window[..ret];
        assert!(
            !dead_arm.contains("tcb.reply_thread = Some(tx_idx)"),
            "a failed belongs_to pairing must be dropped, not restored"
        );
        // The transient mid-transition case (frame moved, same live wait)
        // must still restore the pin for a later retry.
        let frame_moved = src.find("frame moved before write").expect("transient arm");
        let transient = &src[frame_moved..frame_moved + 900];
        assert!(
            transient.contains("tcb.reply_thread = Some(tx_idx)"),
            "a live wait mid-transition keeps the server's pin"
        );
        // And the slot-reuse verdict must NOT restore.
        let reused = src
            .find("slot reused before frame write")
            .expect("dead arm");
        let dead2 = &src[reused..reused + 900];
        assert!(
            !dead2.contains("tcb.reply_thread = Some(tx_idx)"),
            "a turned-over slot must drop the pairing"
        );
    }

    /// The reply authority is established on BOTH sides — caller-side pin
    /// + state via `reply_wait::begin`, server-side pin only after the
    /// caller's half provably exists.
    #[test]
    fn reply_waits_pair_caller_and_server_sides() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let src = kernel_src("syscall/mod.rs");
        let begins = src.matches("reply_wait::begin(").count();
        assert!(
            begins >= 3,
            "SYS_RECV conversion, SYS_REPLY_RECV conversion, and the \
             chained client must all pair via reply_wait::begin (found {begins})"
        );
        assert!(
            src.contains("reply_wait::belongs_to("),
            "reply-target validation must use belongs_to"
        );
    }

    /// A popped receiver that fails a delivery gate but is still the same
    /// live wait gets its link restored — dropped live waiters are the
    /// wedge. Every rejection path in the SYS_CALL delivery chain must
    //  route through `requeue_ipc_receiver`.
    #[test]
    fn syscall_dropped_receivers_are_relinked_not_orphaned() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let src = kernel_src("syscall/mod.rs");
        let call_arm_at = src.find("SYS_CALL =>").expect("SYS_CALL arm");
        let reply_arm_at = src.find("SYS_REPLY_RECV =>").expect("REPLY_RECV arm");
        let call_arm = &src[call_arm_at..reply_arm_at];
        let requeues = call_arm
            .matches("requeue_ipc_receiver(&endpoint_cap, receiver)")
            .count();
        assert!(
            requeues >= 6,
            "every SYS_CALL receiver-drop path must attempt relink (found {requeues})"
        );
        // And the wake-free contract: no unblock of a same-generation
        // blocked peer from the stale-pop repair path.
        assert!(
            call_arm.contains("wake-free"),
            "the repair must document/keep the wake-free constraint"
        );
    }

    /// The fastpath reply arm authenticates the caller-side pin
    /// (`reply_may_commit` = `belongs_to` + `!ipc_timed_out`), never
    /// delivers into a dead pairing, and drains residue before the
    /// server's own re-park.
    ///
    /// IPC-LR: a dead pairing is handed back to the slowpath in the SAME
    /// syscall (`return 0` with the pin restored) — the slowpath takes it,
    /// fails its own `reply_may_commit` gate, drops it for good (never
    /// re-published, `reply_recv_drops_dead_pairing_and_keeps_live_one`)
    /// and fails the server's SYS_REPLY_RECV. Dropping it on the fastpath
    /// made the slowpath take `None` and the server's reply vanished with
    /// no failure reported.
    #[test]
    fn fastpath_reply_validates_pairing_and_drains() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let src = kernel_src("arch/x86_64/syscall.rs");
        assert!(
            src.contains("reply_wait::reply_may_commit("),
            "fastpath must authenticate the caller-side pin, not bare state"
        );
        assert!(
            src.contains("begin_ipc_wait()"),
            "fastpath re-park must drain wait-instance residue"
        );
        let gate = src.find("reply_wait::reply_may_commit(").unwrap();
        let window = &src[gate..gate + 1800];
        let ret = window.find("return 0").expect("fastpath bail");
        let dead_arm = &window[..ret];
        assert!(
            dead_arm.contains("client_entry.tcb.ipc_timed_out"),
            "a timer-marked wait is dead on the fastpath too"
        );
        assert!(
            dead_arm.contains("current_entry.tcb.reply_thread = Some(reply_idx)"),
            "the dead pin goes back to the slowpath, which drops it and reports"
        );
        assert!(
            !dead_arm.contains("tx_frame"),
            "no reply is written into a dead pairing"
        );
    }

    /// `ipc_timed_out` is part of the live-wait identity at every
    /// delivery/commit gate — the pop->store window must consult it.
    #[test]
    fn delivery_gates_reject_timed_out_waiters() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let src = kernel_src("syscall/mod.rs");
        let gates = src.matches("tcb.ipc_timed_out").count();
        assert!(
            gates >= 8,
            "every commit/revalidation gate must reject ipc_timed_out (found {gates})"
        );
    }
}
