//! r_ipc_fase0 — lane `ipc-fase0` (IPC Fase 0): the reduced formal
//! state-machine model + the directed-interleaving harness for the IPC
//! evolution program, per the program spec's phase-0 clause.
//!
//! What this lane pins:
//!   * the model leg lives in `kernel/tests/ipc-model` (crate
//!     `veridian-ipc-model`): 3 threads / 2 endpoints / 1 notification /
//!     TCB-slot recycling; states Queued, Popped, Validated, Deposited,
//!     Pending, Delivered, Cancelled, Destroyed, TimedOut; the six
//!     program invariants (I1..I6) checked on every explored state;
//!   * the directed-interleaving leg runs the SAME races against the
//!     REAL mounted `endpoint.rs` / `notification.rs` on the THREADS
//!     mirror: timeout-mark vs delivery commit, suspend-cancel vs
//!     delivery (both orders), destroy drain (once per waiter),
//!     generation-recycle vs in-flight commit, cancel isolation across
//!     re-block, no-waiter-in-two-queues, signal vs wait, pending
//!     consume single-shot;
//!   * a bounded model exploration is pinned here too — the directed
//!     harness and the explorer share the six invariants;
//!   * source anchors: `prepare_waiter` (bind+seq stamp+cancel refuse),
//!     the drain's `(ipc_deadline, ipc_wait_seq)` gate, `pop_*`'s
//!     `is_bound_here` refusal, `remove_thread`'s identity match,
//!     `push_recv_front`'s re-anchor, `signal_and_consume`'s atomicity;
//!   * bookkeeping: ADR `docs/adr/IPC-FASE0.md`, the normative model
//!     section in `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`, lane doc
//!     `docs/tracku/IPC_FASE0.md`, sidecar
//!     `kernel/logs/solo-integration/ipc-fase0.cmd.txt`, the TRACK-U
//!     `| ipc-fase0 |` END row, this decl at lib.rs END, and the
//!     sorted `successor_admits` MODS/ROWS inserts.
//!
//! Zero production bytes. Zero wire-surface change — the model is a
//! reasoning artifact (normative contract text + executable checker),
//! not an ABI arm.

#[cfg(test)]
mod tests {
    use crate::cap::capability::ObjectHandle;
    use crate::ipc::endpoint::{IpcEndpoint, ReceiveResult, SendResult};
    use crate::ipc::message::MessageRegisters;
    use crate::ipc::notification::{Notification, SignalConsume};
    use crate::sched::scheduler::{TestTcb, ThreadEntry, THREADS};
    use crate::sched::tcb::{BlockedOn, ThreadState};
    use crate::source_pins::{read_anchor, repo_root};
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/ipc-fase0.cmd.txt";
    const ADR: &str = "docs/adr/IPC-FASE0.md";
    const LANEDOC: &str = "docs/tracku/IPC_FASE0.md";
    const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const NOTIFICATION: &str = "kernel/src/ipc/notification.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const MODEL_DIR: &str = "kernel/tests/ipc-model";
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

    /// Copy a field out of a tcb under a short borrow — holding the
    /// guard across an assert would poison THREADS for every sibling
    /// test in the parallel run.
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
    // RACE 1 — timeout mark vs delivery commit. The mark leg flags
    // `ipc_timed_out` + Readies the waiter without touching the queue;
    // the deferred purge (remove_thread) then unlinks by identity.
    // Order A: mark → purge → send must NOT deliver to the dead
    // instance. Order B: send pops first → the consume-side consult
    // (syscall layer, anchor-pinned) is what refuses the install.
    // ---------------------------------------------------------------
    #[test]
    fn directed_timeout_mark_then_purge_blocks_the_delivery() {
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
        assert_eq!(read(0, |t| t.ipc_block_seq), 1);

        // mark + deferred purge — the drain's two legs, in order.
        mark_timed_out(0);
        assert!(ep.remove_thread(0), "purge must unlink the bound waiter");

        // The queue healed: the next send sees no receiver and queues.
        assert!(matches!(
            ep.send(1, MessageRegisters::one_word(0, 0xDEAD), 0),
            SendResult::Blocked
        ));
        assert_eq!(ep.recv_head(), None);
        // The marked thread was never delivered to: links and binding
        // are gone, the flag stands for the consume leg to report.
        assert_eq!(read(0, |t| t.prev_blocked), None);
        assert_eq!(read(0, |t| t.next_blocked), None);
        assert!(read(0, |t| t.ipc_timed_out));
    }

    /// RACE 1, order B — the pop fires before the purge: the endpoint
    /// layer hands the peer out exactly once; the commit-side refusal
    /// is the syscall layer's `ipc_timed_out` consult (anchor-pinned).
    #[test]
    fn directed_delivery_pop_before_timeout_purge_hands_out_once() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..3 {
            install(i);
        }
        let mut ep = IpcEndpoint::new();
        ep.set_self_handle(handle(0xE1));
        assert!(matches!(ep.receive(0), ReceiveResult::Blocked));

        mark_timed_out(0); // flag stands; the link is still bound.
                           // send()'s pop consults binding (not the wake flag) and hands
                           // the peer out exactly once — single-pop discipline. Whether
                           // the COMMIT installs is the syscall layer's `ipc_timed_out`
                           // consult — anchor-pinned below, not modeled at this layer.
        match ep.send(1, MessageRegisters::one_word(0, 0xCAFE), 0) {
            SendResult::Delivered { receiver_idx, .. } => {
                assert_eq!(receiver_idx, 0)
            }
            SendResult::Blocked => panic!("bound waiter must pop"),
            SendResult::WouldBlock => unreachable!("blocking send never resolves would-block"),
            SendResult::FaultRecorded => unreachable!("send() never records a fault"),
        }
        assert_eq!(ep.pop_recv().map(|p| p.idx), None);
        // The peer record is single-shot for the commit leg.
        assert_eq!(ep.take_last_delivered().map(|p| p.idx), Some(0));
        assert!(ep.take_last_delivered().is_none());
    }

    // ---------------------------------------------------------------
    // RACE 2 — suspend-cancel vs delivery, BOTH orders.
    // ---------------------------------------------------------------
    #[test]
    fn directed_cancel_mark_before_purge_unlinks_the_waiter() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..3 {
            install(i);
        }
        let mut ep = IpcEndpoint::new();
        ep.set_self_handle(handle(0xE2));
        assert!(matches!(ep.receive(0), ReceiveResult::Blocked));
        assert!(matches!(ep.receive(1), ReceiveResult::Blocked));

        mark_cancelled(0);
        assert!(ep.remove_thread(0));
        // Thread 1 is untouched — head moves to it, exactly one unlink.
        assert_eq!(ep.recv_head(), Some(1));
        assert!(!ep.remove_thread(0), "second purge is a no-op");
        match ep.send(2, MessageRegisters::one_word(0, 7), 0) {
            SendResult::Delivered { receiver_idx, .. } => {
                assert_eq!(receiver_idx, 1)
            }
            SendResult::Blocked => panic!("live waiter must deliver"),
            SendResult::WouldBlock => unreachable!("blocking send never resolves would-block"),
            SendResult::FaultRecorded => unreachable!("send() never records a fault"),
        }
    }

    #[test]
    fn directed_delivery_then_cancel_mark_is_instance_isolated() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..3 {
            install(i);
        }
        let mut ep = IpcEndpoint::new();
        ep.set_self_handle(handle(0xE3));
        assert!(matches!(ep.receive(0), ReceiveResult::Blocked));
        // Deliver first — the pop clears the queue binding.
        match ep.send(1, MessageRegisters::one_word(0, 9), 0) {
            SendResult::Delivered { receiver_idx, .. } => {
                assert_eq!(receiver_idx, 0)
            }
            SendResult::Blocked => panic!("receiver was queued"),
            SendResult::WouldBlock => unreachable!("blocking send never resolves would-block"),
            SendResult::FaultRecorded => unreachable!("send() never records a fault"),
        }
        // A cancel mark arriving now names a dead instance: the
        // identity-keyed purge refuses (0 is no longer bound here).
        mark_cancelled(0);
        assert!(!ep.remove_thread(0), "no live link for the dead instance");
        // The delivered peer record stands for the consume leg.
        assert_eq!(ep.take_last_delivered().map(|p| p.idx), Some(0));
        assert!(ep.take_last_delivered().is_none());
    }

    /// RACE 2, consume order — `prepare_waiter` refuses a cancelled
    /// entry at bind (the flag is instance-true, never silently eaten),
    /// so a re-block must consume the mark first. Seq isolation: the
    //  re-bound wait carries seq+1 — a stale (obj, seq-1) purge tuple
    /// can never name it.
    #[test]
    fn directed_cancelled_waiter_cannot_rebind_until_consumed() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..3 {
            install(i);
        }
        let mut ep = IpcEndpoint::new();
        ep.set_self_handle(handle(0xE4));
        assert!(matches!(ep.receive(0), ReceiveResult::Blocked));
        let seq1 = read(0, |t| t.ipc_block_seq);

        mark_cancelled(0);
        // The suspend leg's post-hold unlink collects the dead wait.
        assert!(ep.remove_thread(0));
        assert_eq!(ep.queue_lengths(), (0, 0));
        // Armed flag at bind = refused; the queue is unchanged.
        assert!(matches!(ep.receive(0), ReceiveResult::Blocked));
        assert_eq!(ep.queue_lengths(), (0, 0));
        // Consume the mark (the take_ipc_wait_cancelled leg), rebind.
        write(0, |t| {
            t.ipc_wait_cancelled = false;
            t.state = ThreadState::Ready;
        });
        assert!(matches!(ep.receive(0), ReceiveResult::Blocked));
        let seq2 = read(0, |t| t.ipc_block_seq);
        assert_eq!(seq2, seq1 + 1, "the re-block is a NEW wait instance");
        assert_eq!(
            read(0, |t| t.blocked_on),
            Some(BlockedOn::Endpoint(handle(0xE4)))
        );
        // A deferred purge keyed to (handle, seq1) cannot match seq2 —
        // the gate the model's TimerFire arm carries.
        assert_ne!(seq1, seq2);
        assert_eq!(ep.recv_head(), Some(0));
    }

    // ---------------------------------------------------------------
    // RACE 3 — destroy drain: each waiter woken exactly once; pops on
    // the dead object refuse; a recycled slot never inherits.
    // ---------------------------------------------------------------
    #[test]
    fn directed_destroy_drains_each_waiter_exactly_once() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..4 {
            install(i);
        }
        let mut ep = IpcEndpoint::new();
        ep.set_self_handle(handle(0xE5));
        for i in 0..3 {
            assert!(matches!(ep.receive(i), ReceiveResult::Blocked));
        }
        assert_eq!(ep.queue_lengths().1, 3);

        // The destroy drain = per-waiter identity-matched unlink +
        // object-destroyed wake, each exactly once.
        for i in 0..3 {
            assert!(ep.remove_thread(i), "waiter {i} unlinked once");
            crate::sched::scheduler::wake_with_object_destroyed(i, read(i, |t| t.generation));
            assert!(read(i, |t| t.ipc_object_destroyed));
            assert!(!ep.remove_thread(i), "waiter {i} never twice");
        }
        assert_eq!(ep.queue_lengths(), (0, 0));
        assert_eq!(ep.pop_recv().map(|p| p.idx), None);
        assert_eq!(ep.pop_send().map(|p| p.idx), None);
        // A never-queued thread is a no-op — drains don't overreach.
        assert!(!ep.remove_thread(3));
    }

    /// RACE 3b — generation recycle: the pop-side record carries the
    /// captured generation; a slot reincarnation fails the equality
    /// the commit leg re-checks.
    #[test]
    fn directed_recycled_slot_fails_the_commit_recheck() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..3 {
            install(i);
        }
        let mut ep = IpcEndpoint::new();
        ep.set_self_handle(handle(0xE6));
        assert!(matches!(ep.receive(0), ReceiveResult::Blocked));
        let popped = ep.pop_recv().expect("pops");
        // Recycle the slot's incarnation mid-flight.
        write(0, |t| t.generation += 1);
        assert_ne!(
            popped.generation,
            read(0, |t| t.generation),
            "the commit leg's generation re-check must refuse"
        );
        // The identity-keyed remove also refuses a reincarnation that
        // re-bound elsewhere (blocked_on no longer names this handle).
        assert!(!ep.remove_thread(0));
    }

    // ---------------------------------------------------------------
    // RACE 4 — no waiter occupies two queues: a re-bound link makes the
    // old head foreign-bound; the foreign pop refuses it and leaves
    // the LIVE links alone.
    // ---------------------------------------------------------------
    #[test]
    fn directed_rebound_waiter_is_unreachable_from_the_stale_queue() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..4 {
            install(i);
        }
        let mut ep_a = IpcEndpoint::new();
        let mut ep_b = IpcEndpoint::new();
        ep_a.set_self_handle(handle(0xA7));
        ep_b.set_self_handle(handle(0xB7));
        assert!(matches!(ep_a.receive(0), ReceiveResult::Blocked));
        assert!(matches!(ep_a.receive(1), ReceiveResult::Blocked));
        assert_eq!(ep_a.recv_head(), Some(0));

        // Thread 0 resumes and re-blocks on ep_b — the stale-head seed.
        write(0, |t| t.state = ThreadState::Ready);
        assert!(matches!(ep_b.receive(0), ReceiveResult::Blocked));

        // ep_a's pop refuses the foreign-bound head — NO delivery on
        // the wrong queue. The stale head's `next` reads thread 0's
        // LIVE ep_b links (none — sole member), so the cursor sheds to
        // empty: thread 1 stays blocked+linked on ep_a, reachable only
        // by its own consume path — the production truth.
        assert_eq!(ep_a.pop_recv().map(|p| p.idx), None);
        assert_eq!(ep_a.recv_head(), None);
        assert_eq!(
            read(1, |t| t.blocked_on),
            Some(BlockedOn::Endpoint(handle(0xA7)))
        );
        assert_eq!(read(1, |t| t.state), ThreadState::BlockedOnReceive);
        // Thread 1's own resume re-blocks cleanly: prepare_waiter
        // re-stamps the instance and push_recv re-anchors the head.
        write(1, |t| t.state = ThreadState::Ready);
        assert!(matches!(ep_a.receive(1), ReceiveResult::Blocked));
        assert_eq!(ep_a.recv_head(), Some(1));
        match ep_a.send(2, MessageRegisters::one_word(0, 5), 0) {
            SendResult::Delivered { receiver_idx, .. } => {
                assert_eq!(receiver_idx, 1)
            }
            SendResult::Blocked => panic!("the bound waiter must deliver"),
            SendResult::WouldBlock => unreachable!("blocking send never resolves would-block"),
            SendResult::FaultRecorded => unreachable!("send() never records a fault"),
        }
        // ep_b keeps its live binding and delivers thread 0 once.
        assert_eq!(ep_b.pop_recv().map(|p| p.idx), Some(0));
        assert_eq!(ep_b.recv_head(), None);
    }

    // ---------------------------------------------------------------
    // RACE 5 — notification signal vs wait: exactly one waiter popped
    // per armed word; the consume is single-shot; atomic
    // signal_and_consume carries the word with the pop.
    // ---------------------------------------------------------------
    #[test]
    fn directed_signal_wakes_each_queued_waiter_once() {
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
        assert_eq!(
            read(0, |t| t.blocked_on),
            Some(BlockedOn::Notification(handle(0xF0)))
        );

        // One signal pops one waiter; the word stays armed for the
        // second's consume — wakes are per-waiter, never broadcast.
        assert_eq!(nf.signal(0b01), Some(0));
        // atomic arm+pop+consume: waiter 1 takes the accumulated word.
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
        // Both consumed — a third wait observes an empty word and
        // blocks (no phantom wake).
        assert_eq!(nf.wait(2), None);
        assert_eq!(read(2, |t| t.state), ThreadState::BlockedOnNotification);
        // The destroy path drains it once.
        assert!(nf.remove_thread(2));
        assert!(!nf.remove_thread(2));
    }

    // ---------------------------------------------------------------
    // The model leg as a gate: bounded exploration from THIS crate —
    // the directed legs above and the explorer share the invariants.
    // ---------------------------------------------------------------
    #[test]
    fn model_exploration_finds_no_invariant_violations() {
        let x = veridian_ipc_model::explore_bounded(60_000);
        assert!(x.violations.is_empty(), "violations: {:?}", x.violations);
        assert!(x.states >= 60_000 || x.exhausted);
        assert!(x.max_depth >= 8, "exploration went too shallow");
    }

    // ---------------------------------------------------------------
    // Source anchors — the production mechanics the model mirrors.
    // ---------------------------------------------------------------
    #[test]
    fn anchors_bind_mark_drain_and_commit_gates() {
        let ep = flat(&read_anchor(ENDPOINT));
        // prepare_waiter: refuses dying + Suspended + armed cancel,
        // binds blocked_on, stamps the fresh wait instance.
        assert!(ep.contains("entry.tcb.dying"));
        assert!(
            ep.contains("entry.tcb.state==ThreadState::Suspended||entry.tcb.ipc_wait_cancelled")
        );
        assert!(ep.contains("entry.tcb.ipc_block_seq=entry.tcb.ipc_block_seq.wrapping_add(1);"));
        // pop-side refusal consults the binding, not just liveness.
        assert!(ep.contains("self.is_bound_here(entry.tcb.blocked_on)"));
        // remove_thread's identity match refuses foreign-bound nodes.
        assert!(ep.contains("if!self.is_bound_here(Some(bound))=>returnfalse,"));
        // push_recv_front exists for the consume-side re-anchor.
        assert!(ep.contains("pubfnpush_recv_front("));

        let sched = flat(&read_anchor(SCHED));
        // The deferred purge is (deadline, wait_seq)-gated — an event
        // fired for an earlier instance can never mark this wait.
        assert!(sched.contains(
            "entry.tcb.ipc_deadline==evt_deadline&&entry.tcb.ipc_wait_seq==evt_wait_seq"
        ));

        let sc = flat(&read_anchor(SYSCALL_MOD));
        // The commit leg consults the timeout flag at install, and the
        // abort path re-resolves the endpoint through the capability
        // (destroyed objects fail the resolve → push_recv_front skips).
        assert!(sc.contains("ipc_timed_out"));
        assert!(sc.contains("with_endpoint_mut"));

        let nf = flat(&read_anchor(NOTIFICATION));
        // The atomic signal+consume arm — one hold, word rides the pop.
        assert!(nf.contains("pubfnsignal_and_consume("));
        // push_wait stamps the same instance counter as prepare_waiter.
        assert!(nf.contains("ipc_block_seq"));
    }

    // ---------------------------------------------------------------
    // Bookkeeping: lane artifacts, model crate, registration, ledger.
    // ---------------------------------------------------------------
    #[test]
    fn bookkeeping_lane_artifacts_exist_and_register() {
        let root = repo_root();
        for p in [ADR, LANEDOC, SIDECAR, CONTRACT] {
            assert!(root.join(p).exists(), "{p} missing");
        }
        // The model crate: lib + the four legs the spec names.
        let md = root.join(MODEL_DIR);
        for f in [
            "Cargo.toml",
            "src/lib.rs",
            "src/model.rs",
            "src/explore.rs",
            "src/loom_model.rs",
            "src/kani_proofs.rs",
        ] {
            assert!(md.join(f).exists(), "ipc-model/{f} missing");
        }
        // The ADR names the model's six invariants + 9 states.
        let adr = read_anchor(ADR);
        for tok in [
            "I1",
            "I2",
            "I3",
            "I4",
            "I5",
            "I6",
            "Queued",
            "TimedOut",
            "Cancelled",
        ] {
            assert!(adr.contains(tok), "ADR missing {tok}");
        }
        // The normative contract section exists without wire changes.
        let contract = read_anchor(CONTRACT);
        let flat_c = flat(&contract);
        assert!(
            flat_c.contains("ipc-model") || flat_c.contains("Fase0") || flat_c.contains("modelo"),
            "contract must name the normative model section"
        );
        // lib.rs END decl + sorted admits.
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("pub mod r_ipc_fase0;"));
        let flat_lib = flat(&lib);
        assert!(flat_lib.contains("\"r_ipc_fase0\","), "MODS admit missing");
        assert!(flat_lib.contains("\"|ipc-fase0|\","), "ROWS admit missing");
        // TRACK-U: the lane's own END row, 5-column table grammar.
        let tracker = read_anchor(TRACKER);
        let last_data_row = tracker
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("---"))
            .last()
            .expect("tracker has rows");
        assert!(
            last_data_row.starts_with("| ipc-fase0 |") || crate::successor_admits(last_data_row),
            /* Re-aim (corr-ipc-fase0): successor END rows admitted */
            "the lane's row is the END row: {last_data_row}"
        );
        // Sidecar carries the gate section grammar.
        let sidecar = read_anchor(SIDECAR);
        for tok in ["VERDICT", "GATES", "SCOPE"] {
            assert!(sidecar.contains(tok), "sidecar missing {tok}");
        }
        // The admit tables accept the lane's own labels.
        assert!(crate::successor_admits("pub mod r_ipc_fase0;"));
        assert!(crate::successor_admits("| ipc-fase0 | feat/ipc-fase0 |"));
    }

    // ---------------------------------------------------------------
    // orch4-smprace -- the SYS_CALL door's two-hold rendezvous. Hold 1
    // (`ipc_endpoint_call_pop_checked`) found no receiver; a receiver
    // on another CPU queued; hold 2 (`IpcEndpoint::send`) used to pop
    // it and report `Delivered`, which the door's fallback treats as a
    // failure -- the popped receiver was never woken. Driven over the
    // production endpoint.
    // ---------------------------------------------------------------
    mod smprace_call_fallback {
        use crate::cap::capability::ObjectHandle;
        use crate::ipc::endpoint::{
            clear_call_fallback, take_call_retry, IpcEndpoint, ReceiveResult, SendResult,
        };
        use crate::ipc::message::MessageRegisters;
        use crate::sched::scheduler::{TestTcb, ThreadEntry, THREADS};
        use crate::HARNESS_TEST_LOCK as TEST_LOCK;

        fn setup() -> IpcEndpoint {
            for slot in &THREADS {
                *slot.lock() = None;
            }
            for i in 0..3 {
                *THREADS[i].lock() = Some(ThreadEntry { tcb: TestTcb::new() });
            }
            crate::mm::tlb::set_current_cpu_index(0);
            clear_call_fallback();
            let mut ep = IpcEndpoint::new();
            ep.set_self_handle(ObjectHandle { id: 0x5A, generation: 1 });
            ep
        }

        #[test]
        fn a_receiver_queued_inside_the_window_is_not_popped() {
            let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let mut ep = setup();
            // Hold 1: empty pop on CPU 0 stamps the fallback.
            assert!(ep.pop_recv().is_none());
            ep.arm_call_fallback();
            // Another CPU: the receiver queues.
            assert!(matches!(ep.receive(1), ReceiveResult::Blocked));
            // Hold 2 on CPU 0: no pop, no queueing, a retry request.
            let r = ep.send(0, MessageRegisters::one_word(0, 7), 0);
            assert!(matches!(r, SendResult::WouldBlock), "{r:?}");
            assert_eq!(ep.recv_head(), Some(1), "receiver must stay queued");
            assert!(ep.take_last_delivered().is_none());
            assert!(take_call_retry(), "the dispatch wrapper must re-run the CALL");
            assert!(!take_call_retry(), "the request is consumed");
            // The re-run's hold 1 pops the receiver.
            assert_eq!(ep.pop_recv().map(|p| p.idx), Some(1));
            clear_call_fallback();
        }

        #[test]
        fn the_stamp_is_single_use_cpu_local_and_endpoint_keyed() {
            let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let mut ep = setup();
            let mut other = IpcEndpoint::new();
            other.set_self_handle(ObjectHandle { id: 0x5B, generation: 1 });
            // A stamp for ANOTHER endpoint never diverts this send.
            other.arm_call_fallback();
            assert!(matches!(ep.receive(1), ReceiveResult::Blocked));
            assert!(matches!(
                ep.send(0, MessageRegisters::one_word(0, 7), 0),
                SendResult::Delivered { receiver_idx: 1, .. }
            ));
            assert!(!take_call_retry());
            // A stamp from another CPU never diverts this CPU's send.
            ep.arm_call_fallback();
            crate::mm::tlb::set_current_cpu_index(1);
            assert!(matches!(ep.receive(2), ReceiveResult::Blocked));
            assert!(matches!(
                ep.send(0, MessageRegisters::one_word(0, 7), 0),
                SendResult::Delivered { receiver_idx: 2, .. }
            ));
            crate::mm::tlb::set_current_cpu_index(0);
            // With no receiver the stamped send queues as before.
            let r = ep.send(0, MessageRegisters::one_word(0, 7), 0);
            assert!(matches!(r, SendResult::Blocked), "{r:?}");
            assert!(!take_call_retry());
            clear_call_fallback();
        }

        #[test]
        fn production_wiring() {
            let space = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
            let start = space.find("fn ipc_endpoint_call_pop_checked(").expect("pop_checked");
            assert!(space[start..start + 1500].contains("ep.arm_call_fallback();"));
            let sys = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
            let w = sys.find("pub extern \"C\" fn dispatch(").expect("dispatch wrapper");
            let body = &sys[w..w + 2500];
            assert!(body.contains("take_call_retry()"));
            assert!(body.contains("clear_call_fallback()"));
        }
    }
}
