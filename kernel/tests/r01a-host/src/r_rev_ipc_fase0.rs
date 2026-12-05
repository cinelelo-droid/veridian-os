//! Review lane `rev-ipc-fase0` — hostile independent review pins for
//! lane `ipc-fase0` @`2d2783b8` (PR #91 — IPC Fase 0 of the evolution
//! program: the reduced executable state-machine + directed
//! interleaving harness; review doc
//! `docs/reviews/REVIEW_IPC_FASE0.md`). Read-only on production files
//! and on the lane's own pins: every committed claim was re-derived
//! first-hand — the `rev_*` legs below re-execute the races against
//! the mounted `endpoint.rs`/`notification.rs` and drive the
//! `veridian-ipc-model` crate directly, and the source pins assert the
//! reviewed shapes verbatim.
//!
//! Verdict REVISE — 0c/0M/3m/4n. Defect pins (`defect_*`) assert the
//! FIXED shape and are expected-red on this head:
//!
//! - F-IPC0-REV-1 (m): the model's commit window is unmarkable —
//!   `TimerFire` is enabled only on `Queued | Detached` waits
//!   (model.rs:606, mirrored at ~:773), so once `pop_wait` moves a
//!   wait to `Popped` no deadline can land inside the
//!   pop→revalidate→deposit→commit window — while production's drain
//!   consults only the THREAD (`state ∈ {BlockedOnSend,
//!   BlockedOnReceive}`, `ipc_deadline == evt.deadline`,
//!   `ipc_wait_seq == evt.wait_seq` — `timer_event_live`, all still
//!   true mid-window) and `ipc_deposit_commit_leg`'s
//!   `|| tcb.ipc_timed_out` arm (space.rs:10782) is the live refusal
//!   there. `revalidate`'s `!wait.marked_timeout` /
//!   `owner.flag_timeout.is_none()` consults are dead code — and the
//!   ADR's I6 mechanism ("`!ipc_timed_out` é revalidado no commit") is
//!   never exercised: the I6 check is vacuous wherever a mark could
//!   only land mid-window. `Suspend` DOES land mid-window (gated on
//!   run + the thread lock, not wait state) — the asymmetry is
//!   unforced.
//! - F-IPC0-REV-2 (m): a CALL's reply wait is unarmed
//!   (`spawn_reply_wait` sets `armed: false`, `committed: true`;
//!   `call_reblock` keeps `committed`) — `TimerFire`'s `!committed`
//!   gate excludes it, while production re-arms
//!   `arm_ipc_timeout_from_frame` before the reply-wait block
//!   (syscall/mod.rs:3681) so a lapsed reply wait returns
//!   `SYS_ERR_IPC_TIMEOUT`. Compounded: a failed `reply_deliver`
//!   recheck clears `reply_owed` and leaves the wait Detached with no
//!   enabled resolution — a permanent wedge production resolves via
//!   the deadline.
//! - F-IPC0-REV-3 (m): `dead_link` (model.rs:407) treats
//!   `marked_timeout`/`flag_cancelled`/`run != Blocked` as unpoppable
//!   — mark→pop is unexpressible; production `pop_recv`/`pop_send`
//!   consult `is_bound_here` + `is_dying` ONLY, handing a marked
//!   waiter out once (the lane's own
//!   `directed_delivery_pop_before_timeout_purge_hands_out_once`
//!   proves `Delivered` + single-shot `take_last_delivered` on real
//!   endpoint.rs). The sender's observable stream diverges; the
//!   `dead_link` comment ("production pops consult `state` +
//!   `dying`") misdescribes the real gate — `blocked_on` survives a
//!   Suspended mark until the deferred unlink.
//! - F-IPC0-REV-4 (n): `consume` resolves an error-wake
//!   (`pending_err.is_some()`) as `WaitState::Delivered` — a failed
//!   send's terminal is labeled with the delivery-committed name;
//!   production returns the typed `pending_send_error`.
//! - F-IPC0-REV-5 (n): `docs/tracku/IPC_FASE0.md` Kani cell claims
//!   "unwind 96" + names an "I1..I6 sob passos nondet" proof — actual
//!   `#[kani::unwind(24)]` on three `is_enabled` truth-tables; the
//!   file's own header admits multi-step `step()` under CBMC is
//!   infeasible.
//! - F-IPC0-REV-6 (n): TRACK-U `| ipc-fase0 |` pins cell claims "7
//!   interleavings dirigidos … 9 testes" + "unwind 96" — actual 12
//!   `#[test]` fns (9 directed), unwind 24. Same class as
//!   F-W6GLM-REV-1.
//! - F-IPC0-REV-7 (n): dead arms — `fire_purge`'s
//!   `p.seq == u64::MAX` seq-blind consult is never constructed
//!   (suspend's unlink goes via `unlinks`/`UnlinkWaiter`);
//!   `enabled()`'s `(waits.len() < MAX_WAITS || true)` tautology.

#[cfg(test)]
mod tests {
    use crate::cap::capability::ObjectHandle;
    use crate::ipc::endpoint::{IpcEndpoint, ReceiveResult, SendResult};
    use crate::ipc::message::MessageRegisters;
    use crate::ipc::notification::{Notification, SignalConsume};
    use crate::sched::scheduler::{TestTcb, ThreadEntry, THREADS};
    use crate::sched::tcb::{BlockedOn, ThreadState};
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    use veridian_ipc_model::{Action, Dir, Model, Obj, WaitState};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-ipc-fase0.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_IPC_FASE0.md";
    const ADR: &str = "docs/adr/IPC-FASE0.md";
    const LANEDOC: &str = "docs/tracku/IPC_FASE0.md";
    const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const MODEL_RS: &str = "kernel/tests/ipc-model/src/model.rs";
    const KANI_LOG: &str = "kernel/logs/kani-fase0.log";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn handle(id: u64) -> ObjectHandle {
        ObjectHandle { id, generation: 1 }
    }

    fn reset() {
        for slot in &THREADS {
            *slot.lock() = None;
        }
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

    /// The drain's mark leg: flag the waiter's timeout and ready it,
    /// WITHOUT unlinking — the deferred queue purge is a second leg.
    fn mark_timed_out(idx: usize) {
        write(idx, |t| {
            t.ipc_timed_out = true;
            t.state = ThreadState::Ready;
        });
    }

    /// The suspend mark leg: `ipc_wait_cancelled` armed, thread parked.
    fn mark_cancelled(idx: usize) {
        write(idx, |t| {
            t.ipc_wait_cancelled = true;
            t.state = ThreadState::Suspended;
        });
    }

    // ---------------------------------------------------------------
    // Re-executed on production — the mount's pop/purge disciplines,
    // verified first-hand.
    // ---------------------------------------------------------------

    /// RACE-1A re-executed: mark → deferred purge → the send sees no
    /// receiver and queues.
    #[test]
    fn rev_mark_then_purge_blocks_delivery() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..3 {
            install(i);
        }
        let mut ep = IpcEndpoint::new();
        ep.set_self_handle(handle(0xE0));
        assert!(matches!(ep.receive(0), ReceiveResult::Blocked));
        assert_eq!(
            read(0, |t| t.blocked_on),
            Some(BlockedOn::Endpoint(handle(0xE0)))
        );

        mark_timed_out(0);
        assert!(ep.remove_thread(0), "purge must unlink the bound waiter");
        assert!(matches!(
            ep.send(1, MessageRegisters::one_word(0, 0xDEAD), 0),
            SendResult::Blocked
        ));
        assert_eq!(ep.recv_head(), None);
        assert_eq!(read(0, |t| t.prev_blocked), None);
        assert_eq!(read(0, |t| t.next_blocked), None);
        assert!(read(0, |t| t.ipc_timed_out));
    }

    /// RACE-1B re-executed — the production pop gate hands a marked
    /// waiter out exactly once (the commit-side refusal is the syscall
    /// layer's `ipc_timed_out` consult, not the pop's). This is the
    /// shape the model cannot produce — F-IPC0-REV-3.
    #[test]
    fn rev_pop_before_purge_hands_marked_waiter_out_once() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..3 {
            install(i);
        }
        let mut ep = IpcEndpoint::new();
        ep.set_self_handle(handle(0xE1));
        assert!(matches!(ep.receive(0), ReceiveResult::Blocked));

        mark_timed_out(0); // flag stands; the link is still bound.
        match ep.send(1, MessageRegisters::one_word(0, 0xCAFE), 0) {
            SendResult::Delivered { receiver_idx, .. } => {
                assert_eq!(receiver_idx, 0)
            }
            SendResult::Blocked => panic!("bound waiter must pop"),
            SendResult::WouldBlock => unreachable!("blocking send never resolves would-block"),
            SendResult::FaultRecorded => unreachable!("send() never records a fault"),
        }
        assert_eq!(ep.pop_recv().map(|p| p.idx), None);
        assert_eq!(ep.take_last_delivered().map(|p| p.idx), Some(0));
        assert!(ep.take_last_delivered().is_none());
    }

    /// The pop gate consults `blocked_on` + `dying` — a Suspended
    /// mark leaves `blocked_on` bound until the deferred unlink runs,
    /// so a cancelled-suspended waiter is still handed out once.
    #[test]
    fn rev_pop_ignores_cancel_and_suspend_marks() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..3 {
            install(i);
        }
        let mut ep = IpcEndpoint::new();
        ep.set_self_handle(handle(0xE2));
        assert!(matches!(ep.receive(0), ReceiveResult::Blocked));

        mark_cancelled(0);
        assert_eq!(
            read(0, |t| t.blocked_on),
            Some(BlockedOn::Endpoint(handle(0xE2))),
            "the suspend mark does not clear the binding"
        );
        match ep.send(1, MessageRegisters::one_word(0, 7), 0) {
            SendResult::Delivered { receiver_idx, .. } => {
                assert_eq!(receiver_idx, 0)
            }
            SendResult::Blocked => panic!("a suspended waiter still pops"),
            SendResult::WouldBlock => unreachable!("blocking send never resolves would-block"),
            SendResult::FaultRecorded => unreachable!("send() never records a fault"),
        }
        assert_eq!(ep.take_last_delivered().map(|p| p.idx), Some(0));
    }

    /// Notification mount: one signal pops one waiter;
    /// `signal_and_consume` is atomic (word rides the pop); a drained
    /// waiter unlinks exactly once.
    #[test]
    fn rev_signal_wakes_once_and_drains_once() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..3 {
            install(i);
        }
        let mut nf = Notification::new();
        nf.set_self_handle(handle(0xF0));
        assert_eq!(nf.wait(0), None);
        assert_eq!(nf.wait(1), None);
        assert_eq!(read(0, |t| t.state), ThreadState::BlockedOnNotification);
        assert_eq!(nf.signal(0b01).map(|peer| peer.index), Some(0));
        assert_eq!(
            nf.signal_and_consume(0b10),
            // Re-aim (corr-ipc-fase4): F-IPC4-REV-2 -- the consulted
            // primitive returns the SignalConsume class; a queue pop
            // is QueueWaiter.
            SignalConsume::QueueWaiter {
                thread_idx: 1,
                // Re-aim (w25-ipc-signal-gen): F-IPC-1 -- the
                // delivery carries the generation pop_wait captured
                // under the same hold.
                generation: read(1, |t| t.generation),
                word: 0b11
            }
        );
        assert_eq!(nf.wait(2), None);
        assert!(nf.remove_thread(2));
        assert!(!nf.remove_thread(2));
    }

    // ---------------------------------------------------------------
    // Model-driven dispositions — the F-IPC0-REV-1/3 asymmetries,
    // verified on the executable model.
    // ---------------------------------------------------------------

    /// The model's SUSPEND mark DOES land inside the pop→revalidate
    /// window: a popped wait's owner is still `Blocked`, so Suspend
    /// enables, the cancel mark stands, and `revalidate` fails to
    /// Detached. TimerFire cannot land in the same window (next pin).
    #[test]
    fn rev_model_suspend_mark_lands_mid_window() {
        let mut m = Model::new();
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
        assert_eq!(m.wait(0).unwrap().state, WaitState::Popped);
        assert!(
            m.is_enabled(&Action::Suspend { t: 0 }),
            "the suspend mark must reach the pop→revalidate window"
        );
        m.step(Action::Suspend { t: 0 });
        m.step(Action::Revalidate { wait: 0 });
        assert_eq!(
            m.wait(0).unwrap().state,
            WaitState::Detached,
            "a suspend-marked waiter must fail the commit recheck"
        );
        assert!(m.threads[0].flag_cancelled.is_some());
    }

    /// Re-aim (corr-ipc-fase0): the gate now admits Popped waits —
    /// the drain's consult is on the THREAD, never the wait's queue
    /// position (F-IPC0-REV-1 closed). This leg re-derives the fixed
    /// shape on the model: the mark lands inside the commit window
    /// and the commit recheck refuses the doomed delivery.
    #[test]
    fn rev_model_timerfire_gate_marks_popped_waits() {
        let mut m = Model::new();
        /* Re-aim (ipc-fase5): waits arm only with a deadline —
        Some(1) arms; Tick brings now to the instant so the drain
        may fire it. */
        m.step(Action::Attempt {
            t: 0,
            obj: Obj::Endpoint(0),
            dir: Dir::Recv,
            deadline: Some(1),
        });
        m.step(Action::Attempt {
            t: 1,
            obj: Obj::Endpoint(0),
            dir: Dir::Send,
            deadline: None,
        });
        assert_eq!(m.wait(0).unwrap().state, WaitState::Popped);
        m.step(Action::Tick);
        assert!(
            m.is_enabled(&Action::TimerFire { wait: 0 }),
            "the commit window is markable — the drain consults the thread"
        );
        m.step(Action::TimerFire { wait: 0 });
        assert!(m.wait(0).unwrap().marked_timeout);
        m.step(Action::Revalidate { wait: 0 });
        assert_eq!(m.wait(0).unwrap().state, WaitState::Detached);
        m.step(Action::Consume { wait: 0 });
        assert_eq!(m.wait(0).unwrap().state, WaitState::TimedOut);
    }

    /// Re-aim (corr-ipc-fase0): `dead_link` consults the bound
    /// identity only, so mark→pop is expressible — the marked waiter
    /// is handed out once and the commit recheck refuses it
    /// (F-IPC0-REV-3 closed). Re-derived on the model.
    #[test]
    fn rev_model_marked_waiter_is_handed_out_once() {
        let mut m = Model::new();
        /* Re-aim (ipc-fase5): Some(1) arms; Tick reaches the instant. */
        m.step(Action::Attempt {
            t: 0,
            obj: Obj::Endpoint(0),
            dir: Dir::Recv,
            deadline: Some(1),
        });
        m.step(Action::Tick);
        assert!(m.is_enabled(&Action::TimerFire { wait: 0 }));
        m.step(Action::TimerFire { wait: 0 });
        m.step(Action::Attempt {
            t: 1,
            obj: Obj::Endpoint(0),
            dir: Dir::Send,
            deadline: None,
        });
        assert_eq!(
            m.wait(0).unwrap().state,
            WaitState::Popped,
            "the marked waiter pops once — the commit leg refuses it"
        );
        m.step(Action::Revalidate { wait: 0 });
        assert_eq!(m.wait(0).unwrap().state, WaitState::Detached);
        m.step(Action::Consume { wait: 0 });
        // A second send now binds — the doomed peer resolved, nothing
        // live left to pop.
        m.step(Action::Attempt {
            t: 2,
            obj: Obj::Endpoint(0),
            dir: Dir::Send,
            deadline: None,
        });
        assert_eq!(m.waits.len(), 2);
    }

    /// Re-aim (corr-ipc-fase0): a CALL's reply wait is born ARMED —
    /// production re-arms `arm_ipc_timeout_from_frame` before the
    /// reply-wait block — so it can lapse like production
    /// (F-IPC0-REV-2 closed). Re-derived on the model.
    #[test]
    fn rev_model_reply_wait_is_born_armed() {
        let mut m = Model::new();
        m.step(Action::Attempt {
            t: 0,
            obj: Obj::Endpoint(0),
            dir: Dir::Recv,
            deadline: None,
        });
        /* Re-aim (ipc-fase5): the reply wait inherits the call's
        instant via call_deadline — Some(1) arms it. */
        m.step(Action::Attempt {
            t: 1,
            obj: Obj::Endpoint(0),
            dir: Dir::Call,
            deadline: Some(1),
        });
        m.step(Action::Revalidate { wait: 0 });
        m.step(Action::Deposit { wait: 0 });
        m.step(Action::Commit { wait: 0 });
        assert_eq!(m.waits.len(), 2, "the call spawns one reply wait");
        assert!(m.wait(1).unwrap().armed);
        assert!(!m.wait(1).unwrap().committed);
        /* Re-aim (ipc-fase5): TimerFire is enabled only once now
        reaches the instant — Tick to 1. */
        m.step(Action::Tick);
        assert!(
            m.is_enabled(&Action::TimerFire { wait: 1 }),
            "the reply wait carries a deadline — it can lapse"
        );
    }

    // ---------------------------------------------------------------
    // Production anchors — the shapes the model claims to twin.
    // ---------------------------------------------------------------

    /// The drain consults only the THREAD — `state ∈ {BlockedOnSend,
    /// BlockedOnReceive}` + `(deadline, wait_seq)` — never the wait's
    /// queue position: a popped waiter is still markable (the
    /// F-IPC0-REV-1 counter-evidence), and the commit leg's
    /// `|| tcb.ipc_timed_out` is the live refusal there.
    #[test]
    fn rev_drain_consults_thread_state_not_queue_position() {
        let sched = flat(&read_anchor(SCHED));
        assert!(sched.contains(
            "matches!(entry.tcb.state,ThreadState::BlockedOnSend|ThreadState::BlockedOnReceive)"
        ));
        assert!(sched.contains(
            "entry.tcb.ipc_deadline==evt.deadline&&entry.tcb.ipc_wait_seq==evt.wait_seq"
        ));
        assert!(sched.contains(
            "entry.tcb.ipc_deadline==evt_deadline&&entry.tcb.ipc_wait_seq==evt_wait_seq"
        ));
        let space = flat(&read_anchor(SPACE));
        // The commit leg's recheck: generation + state + ipc_timed_out
        // — exactly the consults `revalidate` mirrors; the flag arms
        // are consults of the SAME thread state, inside the hold.
        assert!(space.contains(
            "iftcb.generation!=peer_generation||tcb.state!=expected_state||tcb.ipc_timed_out{"
        ));
        // The commit disarms the deadline inside the same hold.
        assert!(space.contains("tcb.ipc_deadline=0;"));
        // The commit leg never consults the cancel/destroyed flags —
        // a suspended/destroyed-marked peer is refused by the `state`
        // consult alone.
        assert!(!space.contains("||tcb.ipc_wait_cancelled"));
        assert!(!space.contains("||tcb.ipc_object_destroyed"));
    }

    /// Production arms the reply wait: after the SYS_CALL delivery
    /// installs `reply_thread`, the caller re-arms
    /// `arm_ipc_timeout_from_frame` before `block_current
    /// (BlockedOnReceive)` — the reply wait CAN lapse. The F-IPC0-REV-2
    /// counter-evidence.
    #[test]
    fn rev_reply_wait_is_armed_in_production() {
        let sc = flat(&read_anchor(SYSCALL_MOD));
        assert!(sc.contains("tcb.reply_thread=Some(rx_idx)"));
        let arm_recv =
            "arm_ipc_timeout_from_frame(frame,syscall_num){ipc_timed_out();returnSYS_ERR_IPC_TIMEOUT;}scheduler::block_current(ThreadState::BlockedOnReceive)";
        let sites = sc.matches(arm_recv).count();
        assert!(
            sites >= 2,
            "multiple armed BlockedOnReceive doors incl. the SYS_CALL reply arm (found {sites})"
        );
    }

    /// The mounted pop gate's verbatim consult set — `is_bound_here`
    /// + `dying` only, no wake-flag consults (the F-IPC0-REV-3
    /// counter-evidence).
    #[test]
    fn rev_pop_gate_consults_binding_and_dying_only() {
        let ep = flat(&read_anchor(ENDPOINT));
        assert!(ep.contains("self.is_bound_here(entry.tcb.blocked_on)"));
        assert!(ep.contains("entry.tcb.dying"));
        let pop = {
            let start = ep.find("pubfnpop_recv(&mutself)").expect("pop_recv");
            &ep[start..]
        };
        assert!(
            !pop.contains("ipc_timed_out"),
            "pop_recv never consults the timeout flag"
        );
        assert!(
            !pop.contains("ipc_wait_cancelled"),
            "pop_recv never consults the cancel flag"
        );
    }

    /// The committed kani log is the gate evidence — `cargo kani` is
    /// not installed on this box; the committed log records the run.
    #[test]
    fn rev_kani_log_records_three_successes() {
        let log = read_anchor(KANI_LOG);
        assert_eq!(log.matches("VERIFICATION:- SUCCESSFUL").count(), 3);
        assert!(log.contains("0 failures"));
        for proof in [
            "commit_window_is_order_gated",
            "timer_fire_gate_is_identity_keyed",
            "bound_thread_cannot_attempt_a_second_wait",
        ] {
            assert!(log.contains(proof), "kani log missing {proof}");
        }
    }

    /// Lane documents exist and carry the claimed grammar.
    #[test]
    fn rev_lane_documents_and_anchors_exist() {
        let root = repo_root();
        for p in [ADR, REVIEW_DOC, LANEDOC, CONTRACT, SIDECAR, KANI_LOG] {
            assert!(root.join(p).exists(), "{p} missing");
        }
        let adr = read_anchor(ADR);
        for tok in [
            "I1",
            "I2",
            "I3",
            "I4",
            "I5",
            "I6",
            "Queued",
            "Popped",
            "Validated",
            "Deposited",
            "Pending",
            "Delivered",
            "Cancelled",
            "Destroyed",
            "TimedOut",
        ] {
            assert!(adr.contains(tok), "ADR missing {tok}");
        }
        let contract = flat(&read_anchor(CONTRACT));
        assert!(
            contract.contains("ipc-model")
                || contract.contains("Fase0")
                || contract.contains("modelo"),
            "contract must name the normative model section"
        );
    }

    // ---------------------------------------------------------------
    // Defect pins — assert the FIXED shape; expected-red on this head.
    // ---------------------------------------------------------------

    /// F-IPC0-REV-1 (m): the commit window must be markable — after
    /// the pop, the wait is still armed/bound/Blocked in production,
    /// so `TimerFire` must enable on a `Popped` wait. Fails while the
    /// gate excludes Popped.
    #[test]
    fn defect_m_ipc0_rev1_timerfire_must_reach_popped_waits() {
        let mut m = Model::new();
        /* Re-aim (ipc-fase5): waits arm only with a deadline —
        Some(1) arms; Tick brings now to the instant so the drain
        may fire it. */
        m.step(Action::Attempt {
            t: 0,
            obj: Obj::Endpoint(0),
            dir: Dir::Recv,
            deadline: Some(1),
        });
        m.step(Action::Attempt {
            t: 1,
            obj: Obj::Endpoint(0),
            dir: Dir::Send,
            deadline: None,
        });
        assert_eq!(m.wait(0).unwrap().state, WaitState::Popped);
        m.step(Action::Tick);
        assert!(
            m.is_enabled(&Action::TimerFire { wait: 0 }),
            "F-IPC0-REV-1: production's drain consults the thread's \
             (deadline, wait_seq) — a popped wait is still markable \
             (space.rs `|| tcb.ipc_timed_out` is the live refusal)"
        );
    }

    /// F-IPC0-REV-2 (m): a CALL's reply wait must carry a deadline —
    /// production re-arms `arm_ipc_timeout_from_frame` before the
    /// reply-wait block (syscall/mod.rs:3681). Fails while the spawned
    /// reply wait is `armed: false` + committed-gated.
    #[test]
    fn defect_m_ipc0_rev2_reply_wait_must_arm_a_deadline() {
        let mut m = Model::new();
        m.step(Action::Attempt {
            t: 0,
            obj: Obj::Endpoint(0),
            dir: Dir::Recv,
            deadline: None,
        });
        /* Re-aim (ipc-fase5): the reply wait inherits the call's
        instant — Some(1) is what arms it now. */
        m.step(Action::Attempt {
            t: 1,
            obj: Obj::Endpoint(0),
            dir: Dir::Call,
            deadline: Some(1),
        });
        m.step(Action::Revalidate { wait: 0 });
        m.step(Action::Deposit { wait: 0 });
        m.step(Action::Commit { wait: 0 });
        assert_eq!(m.waits.len(), 2, "the call spawns one reply wait");
        assert!(
            m.wait(1).unwrap().armed,
            "F-IPC0-REV-2: the reply wait must arm a deadline — \
             production re-arms at the reply-wait block"
        );
    }

    /// F-IPC0-REV-3 (m): a marked waiter must still pop — production's
    /// pop consults `is_bound_here` + `dying` only and hands the
    /// doomed peer out once (the commit leg refuses it after). Fails
    /// while `dead_link` treats mark flags as unpoppable.
    #[test]
    fn defect_m_ipc0_rev3_marked_waiter_must_pop() {
        let mut m = Model::new();
        m.step(Action::Attempt {
            t: 0,
            obj: Obj::Endpoint(0),
            dir: Dir::Recv,
            deadline: None,
        });
        m.step(Action::TimerFire { wait: 0 });
        m.step(Action::Attempt {
            t: 1,
            obj: Obj::Endpoint(0),
            dir: Dir::Send,
            deadline: None,
        });
        assert_eq!(
            m.wait(0).unwrap().state,
            WaitState::Popped,
            "F-IPC0-REV-3: production's send pops the marked waiter and \
             the commit leg refuses it (the lane's own RACE-1B proves \
             `SendResult::Delivered` + single-shot `take_last_delivered`)"
        );
    }

    /// F-IPC0-REV-4 (n): an error-wake must not resolve to
    /// `Delivered` — production returns the typed `pending_send_error`;
    /// nothing was delivered.
    #[test]
    fn defect_n_ipc0_rev4_error_wake_is_not_delivered() {
        let model = flat(&read_anchor(MODEL_RS));
        assert!(
            !model.contains("th.pending_err.is_some(){WaitState::Delivered"),
            "F-IPC0-REV-4: the pending_err consume arm still resolves \
             Delivered — give the error wake its own terminal"
        );
    }

    /// F-IPC0-REV-5 (n): the lane doc's Kani cell must name the real
    /// proofs and the real bound — `#[kani::unwind(24)]` on three
    /// `is_enabled` truth-tables, not "unwind 96" on an
    /// I1..I6-under-nondet proof that does not exist.
    #[test]
    fn defect_n_ipc0_rev5_kani_cell_names_real_proofs() {
        let doc = read_anchor(LANEDOC);
        assert!(
            !doc.contains("unwind 96"),
            "F-IPC0-REV-5: lane doc still claims unwind 96 — actual 24"
        );
        assert!(
            doc.contains("commit_window_is_order_gated"),
            "F-IPC0-REV-5: lane doc must name the real proof set"
        );
    }

    /// F-IPC0-REV-6 (n): the TRACK-U `| ipc-fase0 |` pins cell must
    /// name the real census — 12 `#[test]` fns (9 directed) and
    /// unwind 24.
    #[test]
    fn defect_n_ipc0_rev6_tracku_cell_counts() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| ipc-fase0 |"))
            .expect("ipc-fase0 row");
        assert!(
            row.contains("12 testes"),
            "F-IPC0-REV-6: TRACK-U cell says '9 testes' — the module \
             has 12 #[test] fns"
        );
        assert!(
            row.contains("unwind 24"),
            "F-IPC0-REV-6: TRACK-U cell says 'unwind 96' — actual 24"
        );
    }

    /// F-IPC0-REV-7 (n): the seq-blind purge arm and the `|| true`
    /// attempt-gate tautology must go (or be wired).
    #[test]
    fn defect_n_ipc0_rev7_dead_arms_removed() {
        let model = flat(&read_anchor(MODEL_RS));
        assert!(
            !model.contains("p.seq==u64::MAX"),
            "F-IPC0-REV-7: the seq-blind purge consult is never \
             constructed — suspend's unlink goes via `unlinks`"
        );
        assert!(
            !model.contains("MAX_WAITS||true)"),
            "F-IPC0-REV-7: `waits.len() < MAX_WAITS || true` tautology"
        );
    }

    // ---------------------------------------------------------------
    // Bookkeeping — this lane's artifacts + registration.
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
            last_row.starts_with("| rev-ipc-fase0 |") || successor_admits(last_row),
            "the review row is the END row: {last_row}"
        );
        // lib.rs END decl + sorted MODS/ROWS admits.
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("pub mod r_rev_ipc_fase0;"));
        let flat_lib = flat(&lib);
        assert!(
            flat_lib.contains("\"r_rev_ipc_fase0\","),
            "MODS admit missing"
        );
        assert!(
            flat_lib.contains("\"|rev-ipc-fase0|\","),
            "ROWS admit missing"
        );
        // The admit tables accept this lane's own labels.
        assert!(crate::successor_admits("pub mod r_rev_ipc_fase0;"));
        assert!(crate::successor_admits("| rev-ipc-fase0 | rev/ipc-fase0 |"));
        // The reviewed lane's admits are still present (read-only).
        assert!(flat_lib.contains("\"r_ipc_fase0\","));
        assert!(flat_lib.contains("\"|ipc-fase0|\","));
        // Sidecar carries the gate section grammar.
        let sidecar = read_anchor(SIDECAR);
        for tok in ["VERDICT", "GATES", "SCOPE"] {
            assert!(sidecar.contains(tok), "sidecar missing {tok}");
        }
    }
}
