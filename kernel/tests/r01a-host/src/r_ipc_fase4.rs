//! r_ipc_fase4 — lane `ipc-fase4` (IPC Fase 4): BOUND NOTIFICATIONS +
//! AUTHENTICATED BADGE BITS. `SYS_TCB_BIND_NOTIFICATION` (row 92 —
//! bind arm pairs a TCB with a notification 1:1 generation-exact, unbind arm
//! with notif_cptr 0 tears both halves) installs `Tcb.bound_notification`
//! <-> `Notification.bound_tcb`. `SYS_SIGNAL` stops taking caller bits:
//! RSI is ignored and the used capability's own badge ORs the word —
//! a badge-0 cap refuses with the new typed
//! `SYS_ERR_NOTIFICATION_UNBADGED` (`u64::MAX-27`, the new
//! `LAPSE_BAND_FLOOR`). The signal's bound consult runs FIRST under
//! the one CAP_SPACE hold: a bound thread parked in
//! `BlockedOnReceive` on an endpoint is spliced out of the queue by
//! the standing identity-gated `remove_thread` machinery and wakes
//! `ipc_notified` with the word in `notification_bits` (output class
//! `out_sender_tid=u64::MAX`/`RAX=word`, label 0, length 1 — receiver
//! distinguishes signal from message). A pending bound word is also
//! consumed at `SYS_RECV` ENTRY inside the same hold before the
//! endpoint consult (no lost wakeup). NO wait-sets; the IRQ path was
//! already badge-authenticated at IRQ-bind time (rule 4). Suspend
//! preserves the pairing; delete + notification destroy clear both
//! halves. ADR `docs/adr/IPC-FASE4.md`.
//!
//! What this lane pins:
//!   * FUNCTIONAL (real `cap/space.rs` + mirror TestTcb): the bound
//!     consult inside `signal_notification_deliver` splices a parked
//!     bound waiter out of the endpoint queue and delivers the word
//!     (`SignalDelivery::BoundWaiter`); a bound-but-not-blocked
//!     pairing falls to the queue/idle legs; the word delivered is
//!     the USED CAP's badge verbatim; `consume_bound_notification_word`
//!     answers a pending word generation-exactly; unbind tears symmetrically
//!     and restores the queue leg; `clear_bound_notification_for_thread`
//!     (delete) and `clear_bound_pairing_of_notification` (destroy)
//!     each clear only their own exact-incarnation pairing;
//!   * source anchors: `SYS_TCB_BIND_NOTIFICATION = 92` /
//!     `SYS_ERR_NOTIFICATION_UNBADGED = u64::MAX-27` in BOTH abi twins,
//!     the `LAPSE_BAND_FLOOR` re-point, the dispatch arm + the
//!     `SignalDelivery`/`signal_notification_deliver` machinery, the
//!     `resolve_bound_notification` door + `bind_notification_to_tcb`/
//!     `unbind_notification_of_tcb`, the `ipc_notified`/`notification_bits`
//!     delivery mark + `take_ipc_notified`, `bound_tcb`/`bound_endpoint_wait`
//!     on the Notification + the `bound_notification` TCB field, the
//!     `SYS_RECV` entry consume + `SYS_SIGNAL` badge-only rewrite;
//!   * model anchors: `bound_tcb`, `bound_notif`, `notified`,
//!     `Action::{BindNotif, UnbindNotif}`, `Event::{BoundSignal,
//!     SignalRefused, ConsumeBoundWord}`, the I9 symmetry invariant;
//!   * userland anchors: `libveridian::signal(cptr)` one-arg +
//!     `tcb_bind_notification` wrapper, the slot-layout consts
//!     `CHILD_CSPACE_MBX_REQ_ACK_NOTIF_SLOT`/
//!     `CHILD_CSPACE_LLM_WORKER_DONE_SIGNAL_BASE_SLOT`;
//!   * bookkeeping: ADR `docs/adr/IPC-FASE4.md`, contract Fase-4
//!     disposition, lane doc `docs/tracku/IPC_FASE4.md`, sidecar
//!     `kernel/logs/solo-integration/ipc-fase4.cmd.txt`, the TRACK-U
//!     `| ipc-fase4-bound-notifications |` END row, this decl at
//!     lib.rs END, and the sorted `successor_admits` MODS/ROWS
//!     inserts.
//!
//! Sibling pins asserting the REVOKED signal shape (bits argument in
//! RSI / the LAPSE floor name) go expected-red by design — the
//! asserted shape is revoked wire semantics; classified in the
//! sidecar, not chased.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::space::{CapabilitySpace, SignalDelivery};
    use crate::sched::scheduler::{TestTcb, ThreadEntry, THREADS};
    use crate::sched::tcb::ThreadState;
    use crate::source_pins::{read_anchor, repo_root};
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/ipc-fase4.cmd.txt";
    const ADR: &str = "docs/adr/IPC-FASE4.md";
    const LANEDOC: &str = "docs/tracku/IPC_FASE4.md";
    const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const FREEZE: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const NOTIF: &str = "kernel/src/ipc/notification.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const SYSCALL_ABI: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const LIBVERIDIAN: &str = "libveridian/src/syscalls.rs";
    const SLOT_LAYOUT: &str = "shared/src/slot_layout.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MODEL: &str = "kernel/tests/ipc-model/src/model.rs";
    const EXPLORE: &str = "kernel/tests/ipc-model/src/explore.rs";

    const EP_SLOT: usize = 10;
    const NOTIF_SLOT: usize = 11;

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn reset() {
        for slot in &THREADS {
            *slot.lock() = None;
        }
        // Host-fixture convention: re-init the global CDT (generations
        // preserved) so each test starts from a fresh pool.
        crate::cap::cdt::CDT.lock().init(2048);
    }

    fn install(idx: usize) {
        *THREADS[idx].lock() = Some(ThreadEntry {
            tcb: TestTcb::new(),
        });
    }

    fn write(idx: usize, f: impl FnOnce(&mut TestTcb)) {
        let mut g = THREADS[idx].lock();
        f(&mut g.as_mut().expect("installed").tcb);
    }

    fn read<R>(idx: usize, f: impl FnOnce(&TestTcb) -> R) -> R {
        let g = THREADS[idx].lock();
        f(&g.as_ref().expect("installed").tcb)
    }

    /// The fixture: root CNode with self cap at 0, an endpoint at
    /// `EP_SLOT`, a notification at `NOTIF_SLOT`. Returns
    /// (space, root, ep_id, notif_id).
    fn space_with_ep_notif() -> (Box<CapabilitySpace>, u64, u64, u64) {
        let mut space = Box::new(CapabilitySpace::new());
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        let ep = space
            .test_create_endpoint(root, EP_SLOT)
            .expect("create endpoint");
        let notif = space
            .test_create_notification(root, NOTIF_SLOT)
            .expect("create notification");
        (space, root, ep, notif)
    }

    /// Park `idx` on `space`'s endpoint `ep_id` in BlockedOnReceive —
    /// the same queue node `signal`'s bound consult must splice.
    fn park_on_endpoint(space: &mut CapabilitySpace, ep_id: u64, idx: usize) {
        let res = space
            .endpoint_mut(ep_id)
            .expect("endpoint absent")
            .receive(idx);
        assert!(matches!(res, crate::ipc::endpoint::ReceiveResult::Blocked));
    }

    /// Install the pairing exactly as the row-92 arm does: the object
    /// half through `bind_notification_to_tcb`, the TCB half as the
    /// same hold writes it.
    fn bind_pairing(space: &mut CapabilitySpace, notif_id: u64, idx: usize, bound_gen: u64) {
        let notif_handle = space
            .test_handle_for(CapType::Notification, notif_id)
            .expect("notification handle");
        space
            .bind_notification_to_tcb(notif_id, idx, bound_gen)
            .expect("bind must commit");
        write(idx, |t| t.bound_notification = Some(notif_handle));
    }

    /// The signal cap at `NOTIF_SLOT` with a caller-installed badge —
    /// the shape the door hands `signal_notification_deliver`.
    fn badged_cap(space: &CapabilitySpace, root: u64, badge: u64) -> Capability {
        let mut cap = space
            .test_slot_cap(root, NOTIF_SLOT)
            .expect("notification cap");
        cap.badge = badge;
        cap
    }

    // ---------------------------------------------------------------
    // FUNCTIONAL — the bound consult, the 1:1 pairing, the consume.
    // ---------------------------------------------------------------

    /// The signature leg: a bound TCB parked on an endpoint is spliced
    /// out and delivered the USED CAP's badge as the word — the queue
    /// leg never runs for it.
    #[test]
    fn bound_signal_splices_endpoint_waiter_and_delivers_badge() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        let (mut space, root, ep, notif) = space_with_ep_notif();
        park_on_endpoint(&mut space, ep, 0);
        let bound_gen = read(0, |t| t.generation);
        bind_pairing(&mut space, notif, 0, bound_gen);

        let cap = badged_cap(&space, root, 0xA5);
        match space.signal_notification_deliver(&cap) {
            Some(SignalDelivery::BoundWaiter {
                thread_idx,
                generation,
                word,
            }) => {
                assert_eq!(thread_idx, 0);
                // Re-aim (w25-ipc-signal-gen): F-IPC-1 -- the
                // delivery carries the consult-validated bound
                // generation for the post-lock wake's incarnation
                // re-check.
                assert_eq!(generation, bound_gen);
                // The word is the used capability's badge — verbatim,
                // never caller-chosen bits.
                assert_eq!(word, 0xA5);
            }
            other => panic!(
                "a parked bound waiter must be BoundWaiter: {:?}",
                other.map(|_| 0)
            ),
        }
        // The endpoint queue no longer holds the waiter — the identity
        // splice ran inside the same hold.
        assert_eq!(
            space.endpoint_mut(ep).expect("ep").recv_head(),
            None,
            "the bound waiter was spliced out of the recv queue"
        );
        // The word left the object — delivery, not accumulation.
        assert_eq!(space.notification_mut(notif).expect("notif").word, 0);
        // The pairing stands (teardown is delete/destroy-only).
        assert_eq!(
            space.notification_mut(notif).expect("notif").bound_tcb(),
            Some((0, bound_gen))
        );
    }

    /// A bound thread that is NOT parked on an endpoint fails the
    /// bound consult — the word accrues and the wait-queue leg (or
    /// the idle arm) handles it untouched.
    #[test]
    fn bound_signal_misses_unblocked_tcb_word_accrues() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        let (mut space, root, _ep, notif) = space_with_ep_notif();
        let bound_gen = read(0, |t| t.generation);
        bind_pairing(&mut space, notif, 0, bound_gen);
        // t0 is Ready — the consult refuses silently.
        match space.signal_notification_deliver(&badged_cap(&space, root, 0x7)) {
            Some(SignalDelivery::Idle) => {}
            other => panic!(
                "bound consult must miss an unblocked TCB: {:?}",
                other.map(|_| 0)
            ),
        }
        assert_eq!(space.notification_mut(notif).expect("notif").word, 0x7);
        // The queue waiter's leg still works with a live pairing.
        // `wait()` consumes the accrued word (no queue); parking t1
        // takes a second call on the now-empty word — that one queues.
        install(1);
        assert_eq!(
            space.notification_mut(notif).expect("notif").wait(1),
            Some(0x7),
            "the accrued word claims the first wait"
        );
        assert_eq!(
            space.notification_mut(notif).expect("notif").wait(1),
            None,
            "an empty word blocks t1 on the wait queue"
        );
        let res = space.signal_notification_deliver(&badged_cap(&space, root, 0x2));
        match res {
            Some(SignalDelivery::QueueWaiter {
                thread_idx,
                generation,
                word,
            }) => {
                assert_eq!(thread_idx, 1);
                // Re-aim (w25-ipc-signal-gen): F-IPC-1 -- the
                // delivery carries the pop-captured generation.
                assert_eq!(generation, read(1, |t| t.generation));
                assert_eq!(word, 0x2, "the signal's badge delivers verbatim");
            }
            other => panic!(
                "queue leg must pop the notification waiter: {:?}",
                other.map(|_| 0)
            ),
        }
    }

    /// The consult is generation-exact: a pairing recorded under an
    /// older incarnation never delivers to the recycled TCB.
    #[test]
    fn bound_signal_refuses_stale_generation_pairing() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        let (mut space, root, ep, notif) = space_with_ep_notif();
        park_on_endpoint(&mut space, ep, 0);
        let bound_gen = read(0, |t| t.generation);
        bind_pairing(&mut space, notif, 0, bound_gen);
        // Recycle the slot: generation moves, `bound_notification`
        // dies with the TCB teardown — the residue object half cannot
        // deliver.
        write(0, |t| {
            t.generation = bound_gen + 1;
            t.bound_notification = None;
        });
        match space.signal_notification_deliver(&badged_cap(&space, root, 0x1)) {
            Some(SignalDelivery::BoundWaiter { .. }) => {
                panic!("a stale-generation pairing must never deliver")
            }
            _ => {}
        }
        assert_eq!(space.notification_mut(notif).expect("notif").word, 0x1);
    }

    /// 1:1 both directions: a second claimant of an already-bound
    /// notification refuses, and a second notification on a paired
    /// TCB is the arm's `bound_notification.is_some()` refusal.
    #[test]
    fn bind_is_one_to_one_both_directions() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        install(1);
        let (mut space, _root, _ep, notif) = space_with_ep_notif();
        let g0 = read(0, |t| t.generation);
        let g1 = read(1, |t| t.generation);
        space
            .bind_notification_to_tcb(notif, 0, g0)
            .expect("first bind");
        assert_eq!(
            space.bind_notification_to_tcb(notif, 1, g1),
            Err("notification is already bound to another TCB"),
            "a paired notification refuses a second TCB"
        );
        // The same (idx, bound_gen) re-bind is idempotent — a re-arm of the
        // same incarnation commits.
        space
            .bind_notification_to_tcb(notif, 0, g0)
            .expect("idempotent rebind");
        // ...but a re-incarnation through a stale pairing refuses too.
        assert_eq!(
            space.bind_notification_to_tcb(notif, 0, g0 + 1),
            Err("notification is already bound to another TCB"),
            "a pairing names an incarnation, not just a slot"
        );
    }

    /// `SYS_RECV` entry consume: a pending word on the caller's bound
    /// notification returns immediately — generation-exact, and a
    /// torn pairing answers None.
    #[test]
    fn recv_entry_consume_takes_pending_bound_word() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        let (mut space, root, _ep, notif) = space_with_ep_notif();
        let bound_gen = read(0, |t| t.generation);
        bind_pairing(&mut space, notif, 0, bound_gen);
        space.notification_mut(notif).expect("notif").word = 0xC4;
        assert_eq!(
            space.consume_bound_notification_word(0),
            Some(0xC4),
            "the entry consume delivers the bound word"
        );
        assert_eq!(space.notification_mut(notif).expect("notif").word, 0);
        // second consult finds nothing.
        assert_eq!(space.consume_bound_notification_word(0), None);
        // a stale handle on the TCB side never resolves foreign.
        write(0, |t| t.bound_notification = Some(ObjectHandle::NONE));
        space.notification_mut(notif).expect("notif").word = 0x9;
        assert_eq!(space.consume_bound_notification_word(0), None);
        let _ = root;
    }

    /// Unbind tears the pairing symmetrically: after it, the signal
    /// has no bound consult to hit and the word accrues on the object.
    #[test]
    fn unbind_tears_pairing_signal_falls_to_accumulate() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        let (mut space, root, ep, notif) = space_with_ep_notif();
        park_on_endpoint(&mut space, ep, 0);
        let bound_gen = read(0, |t| t.generation);
        bind_pairing(&mut space, notif, 0, bound_gen);
        // The row-92 unbind arm's order: object half through
        // `unbind_notification_of_tcb`, TCB half cleared beside it.
        space.unbind_notification_of_tcb(notif, 0, bound_gen);
        write(0, |t| t.bound_notification = None);
        assert_eq!(
            space.notification_mut(notif).expect("notif").bound_tcb(),
            None
        );
        // Signal now has no bound target — word accrues on the object.
        space.signal_notification_deliver(&badged_cap(&space, root, 0x3));
        assert_eq!(space.notification_mut(notif).expect("notif").word, 0x3);
        // The endpoint waiter was never spliced.
        assert_eq!(space.endpoint_mut(ep).expect("ep").recv_head(), Some(0));
    }

    /// Delete sweep (`clear_bound_notification_for_thread`): clears
    /// the TCB half plus every object half still naming this
    /// incarnation — a recycled pairing is left alone.
    #[test]
    fn delete_sweep_clears_both_pairing_halves() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        let (mut space, _root, _ep, notif) = space_with_ep_notif();
        let bound_gen = read(0, |t| t.generation);
        bind_pairing(&mut space, notif, 0, bound_gen);
        space.clear_bound_notification_for_thread(0, bound_gen);
        assert_eq!(read(0, |t| t.bound_notification), None);
        assert_eq!(
            space.notification_mut(notif).expect("notif").bound_tcb(),
            None
        );
        // A stale sweep (older generation naming a reused slot) must
        // not tear a live pairing: rebind a NEW incarnation and sweep
        // with the OLD generation — the pairing stands.
        write(0, |t| t.generation = bound_gen + 1);
        bind_pairing(&mut space, notif, 0, bound_gen + 1);
        space.clear_bound_notification_for_thread(0, bound_gen);
        assert_eq!(
            space.notification_mut(notif).expect("notif").bound_tcb(),
            Some((0, bound_gen + 1)),
            "a stale-generation sweep must not tear the live pairing"
        );
    }

    /// Destroy arm (`clear_bound_pairing_of_notification`): clears
    /// the TCB half iff it still names this object+incarnation.
    #[test]
    fn destroy_arm_clears_tcb_half_gen_exact() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        let (mut space, _root, _ep, notif) = space_with_ep_notif();
        let bound_gen = read(0, |t| t.generation);
        bind_pairing(&mut space, notif, 0, bound_gen);
        // Same-incarnation destroy: the TCB half clears.
        space.clear_bound_pairing_of_notification(notif);
        assert_eq!(read(0, |t| t.bound_notification), None);
        // A moved incarnation refuses the tear: release the dead
        // generation's residue the way the recycle sweep does, then
        // rebind under a new generation — the stale pairing under
        // `notif`'s OLD bound_tcb cannot reach it.
        space.unbind_notification_of_tcb(notif, 0, bound_gen);
        write(0, |t| t.generation = bound_gen + 1);
        bind_pairing(&mut space, notif, 0, bound_gen + 1);
        // Rewire the object half to a wrong bound_gen (a tombstone residue)
        // — the consult must refuse the TCB write.
        space
            .notification_mut(notif)
            .expect("notif")
            .set_bound_tcb(Some((0, bound_gen)));
        space.clear_bound_pairing_of_notification(notif);
        assert_eq!(
            read(0, |t| t.bound_notification.map(|h| h.id)),
            Some(notif),
            "a stale-generation destroy must not clear the live pairing"
        );
    }

    /// Suspend preserves the pairing — `clear_bound_notification_for_thread`
    /// is a DELETE/destroy sweep only; a suspended bound waiter keeps
    /// both halves (the consult then refuses on run-state, honestly
    /// recorded in the model's suspended test).
    #[test]
    fn suspend_preserves_pairing_consult_refuses() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        let (mut space, root, _ep, notif) = space_with_ep_notif();
        let bound_gen = read(0, |t| t.generation);
        bind_pairing(&mut space, notif, 0, bound_gen);
        // suspend: the thread is not BlockedOnReceive anymore — the
        // pairing is untouched (decision B.11).
        write(0, |t| t.state = ThreadState::Suspended);
        match space.signal_notification_deliver(&badged_cap(&space, root, 0x1)) {
            Some(SignalDelivery::BoundWaiter { .. }) => {
                panic!("a suspended bound TCB must fail the consult")
            }
            _ => {}
        }
        assert_eq!(space.notification_mut(notif).expect("notif").word, 0x1);
        assert_eq!(read(0, |t| t.bound_notification.map(|h| h.id)), Some(notif));
        assert_eq!(
            space.notification_mut(notif).expect("notif").bound_tcb(),
            Some((0, bound_gen))
        );
    }

    /// The notification's own consult (`bound_endpoint_wait`) is the
    /// bound leg's gate: it refuses every wake-flag/armed state and
    /// every pairing asymmetry — asserted through the public signal
    /// door above and pinned here verbatim.
    #[test]
    fn bound_endpoint_wait_consult_is_flag_and_symmetry_gated() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        let (mut space, _root, ep, notif) = space_with_ep_notif();
        park_on_endpoint(&mut space, ep, 0);
        let bound_gen = read(0, |t| t.generation);
        bind_pairing(&mut space, notif, 0, bound_gen);
        let notif_ref = space.notification_mut(notif).expect("notif");
        // Clean shape consults live.
        assert!(notif_ref.bound_endpoint_wait().is_some());
        // Each armed wake class refuses the bound leg.
        for f in [
            |t: &mut TestTcb| t.ipc_timed_out = true,
            |t: &mut TestTcb| t.ipc_wait_cancelled = true,
            |t: &mut TestTcb| t.ipc_object_destroyed = true,
            |t: &mut TestTcb| t.ipc_reply_lost = true,
            |t: &mut TestTcb| t.dying = true,
        ] {
            write(0, |t| {
                // reset all wake classes then arm exactly one.
                t.ipc_timed_out = false;
                t.ipc_wait_cancelled = false;
                t.ipc_object_destroyed = false;
                t.ipc_reply_lost = false;
                t.dying = false;
                f(t);
            });
            assert!(
                space
                    .notification_mut(notif)
                    .expect("notif")
                    .bound_endpoint_wait()
                    .is_none(),
                "an armed wake class must refuse the bound consult"
            );
        }
        write(0, |t| {
            t.ipc_timed_out = false;
            t.ipc_wait_cancelled = false;
            t.ipc_object_destroyed = false;
            t.ipc_reply_lost = false;
            t.dying = false;
        });
        assert!(space
            .notification_mut(notif)
            .expect("notif")
            .bound_endpoint_wait()
            .is_some());
        // Asymmetry refuses: the TCB half naming a different object
        // is not this notification's pairing.
        let foreign = ObjectHandle {
            id: 0xDEAD,
            generation: 1,
        };
        write(0, |t| t.bound_notification = Some(foreign));
        assert!(space
            .notification_mut(notif)
            .expect("notif")
            .bound_endpoint_wait()
            .is_none());
    }

    // ---------------------------------------------------------------
    // ANCHORS — the wire rows, the door + consult machinery, the
    // consume chain, the delete/destroy sweeps.
    // ---------------------------------------------------------------

    /// `SYS_TCB_BIND_NOTIFICATION = 92` and
    /// `SYS_ERR_NOTIFICATION_UNBADGED = u64::MAX-27` in BOTH abi twins;
    /// the floor re-points to the new lowest member.
    #[test]
    fn anchors_abi_row_92_and_unbadged_error() {
        for path in [SYSCALL_ABI, SHARED_ABI] {
            let abi = flat(&read_anchor(path));
            assert!(
                abi.contains("SYS_TCB_BIND_NOTIFICATION:u64=92"),
                "SYS_TCB_BIND_NOTIFICATION row 92 missing from {path}"
            );
            assert!(
                abi.contains("SYS_ERR_NOTIFICATION_UNBADGED:u64=u64::MAX-27"),
                "SYS_ERR_NOTIFICATION_UNBADGED missing from {path}"
            );
        }
        let shared = flat(&read_anchor(SHARED_ABI));
        assert!(
            shared.contains("LAPSE_BAND_FLOOR:u64=SYS_ERR_NOTIFICATION_UNBADGED"),
            "LAPSE_BAND_FLOOR must re-point to NOTIFICATION_UNBADGED"
        );
        assert_eq!(crate::syscall::SYS_ERR_NOTIFICATION_UNBADGED, u64::MAX - 27);
        assert_eq!(crate::syscall::SYS_TCB_BIND_NOTIFICATION, 92);
    }

    /// The dispatch arm + signal-side machinery: row 92 gates TCB
    /// WRITE + notif READ + no blocked_on on the target; SYS_SIGNAL
    /// ignores RSI and ORs the used cap's badge with the UNBADGED
    /// refusal on badge 0.
    #[test]
    fn anchors_dispatch_bind_arm_and_signal_rewrite() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        for anchor in [
            "SYS_TCB_BIND_NOTIFICATION=>{",
            "SYS_ERR_NOTIFICATION_UNBADGED",
            "signal_notification_deliver",
            "SignalDelivery::BoundWaiter",
            "SignalDelivery::QueueWaiter",
            "consume_bound_notification_word",
            "take_ipc_notified",
            "ipc_notified",
            "notification_bits",
            "resolve_bound_notification",
        ] {
            assert!(m.contains(anchor), "syscall/mod.rs anchor lost: {anchor}");
        }
        // The bound-signal wake stamps both marks on the target —
        // the receiver distinguishes signal from message.
        assert!(
            m.contains("ipc_notified=true"),
            "the bound-signal wake lost its ipc_notified stamp"
        );
    }

    /// The space.rs leg: the pairing install/teardown and the
    /// consult-first delivery order (bound -> queue -> idle) live in
    /// `signal_notification_deliver`.
    #[test]
    fn anchors_space_bound_notification_machinery() {
        let space = flat(&read_anchor(SPACE));
        for anchor in [
            "enumSignalDelivery{",
            "fnbind_notification_to_tcb(",
            "fnunbind_notification_of_tcb(",
            "fnclear_bound_notification_for_thread(",
            "fnclear_bound_pairing_of_notification(",
            "fnsignal_notification_deliver(",
            "fnconsume_bound_notification_word(",
            "fnresolve_bound_notification(",
            "SignalDelivery::BoundWaiter{",
            "bound_tcb",
            "\"boundcapabilityisnotaNotification\"",
            "\"boundnotificationrequiresREAD\"",
            "\"notificationisalreadyboundtoanotherTCB\"",
        ] {
            assert!(space.contains(anchor), "space.rs anchor lost: {anchor}");
        }
        // The bound consult precedes the wait-queue pop — seL4 order.
        let body_at = space
            .find("fnsignal_notification_deliver(")
            .expect("signal_notification_deliver gone");
        let body = &space[body_at..(body_at + 9000).min(space.len())];
        let bound_pos = body
            .find("bound_endpoint_wait()")
            .expect("bound consult missing from the arm");
        let pop_pos = body
            .find("pop_wait()")
            .expect("queue-pop leg missing from the arm");
        assert!(
            bound_pos < pop_pos,
            "the bound consult must precede the queue leg"
        );
        assert!(
            body.contains("notif.word|=cap.badge"),
            "the signal ORs the used capability's badge — nothing else"
        );
    }

    /// The notification object leg: `bound_tcb`, the pairing
    /// accessors, the consult's flag/generation/symmetry gates.
    #[test]
    fn anchors_notification_bound_consult() {
        let n = flat(&read_anchor(NOTIF));
        for anchor in [
            "bound_tcb:Option<(usize,u64)>",
            "fnset_bound_tcb(",
            "fnbound_tcb(",
            "fnbound_endpoint_wait(",
            "fntake_word(",
            "t.bound_notification!=Some(self.self_handle)",
            "BlockedOn::Endpoint",
        ] {
            assert!(n.contains(anchor), "notification.rs anchor lost: {anchor}");
        }
    }

    /// The TCB + scheduler legs: `bound_notification`, `ipc_notified`,
    /// `take_ipc_notified`, and the every-consume clear (the delivery
    /// mark resolves with the wait — error consumes clear it too).
    #[test]
    fn anchors_tcb_and_scheduler_notified_mark() {
        let tcb = flat(&read_anchor(TCB));
        for anchor in [
            "pubbound_notification:Option<ObjectHandle>",
            "pubipc_notified:bool",
        ] {
            assert!(tcb.contains(anchor), "tcb.rs anchor lost: {anchor}");
        }
        let sched = flat(&read_anchor(SCHED));
        assert!(sched.contains("fntake_ipc_notified("));
        // The clears: every consume arm resets `ipc_notified=false`
        // and `notification_bits=0` alongside the wake flags.
        let clears = sched.matches("tcb.ipc_notified=false").count()
            + sched.matches("entry.tcb.ipc_notified=false").count()
            + sched.matches("t.ipc_notified=false").count();
        assert!(
            clears >= 4,
            "the ipc_notified consume clears lost sites: {clears}"
        );
        // The delete sweep carries the pairing teardown.
        let delete_at = sched.find("fndelete_thread(").expect("delete_thread gone");
        assert!(
            sched[delete_at..(delete_at + 22000).min(sched.len())]
                .contains("clear_bound_notification_for_thread"),
            "delete_thread lost its bound-notification sweep"
        );
    }

    /// Userland: `signal` is one-arg (the badge is the cap's own) and
    /// the row-92 wrapper exists; the slot-layout consts name the
    /// migration's pre-minted signal copies.
    #[test]
    fn anchors_userland_signal_shape_and_slots() {
        let lv = flat(&read_anchor(LIBVERIDIAN));
        assert!(
            lv.contains("pubfnsignal(notification_cptr:u64)"),
            "signal() must take only the cptr — the badge is the cap's"
        );
        assert!(
            lv.contains("fntcb_bind_notification("),
            "the row-92 wrapper is missing"
        );
        let slots = flat(&read_anchor(SLOT_LAYOUT));
        for anchor in [
            "CHILD_CSPACE_MBX_REQ_ACK_NOTIF_SLOT",
            "CHILD_CSPACE_LLM_WORKER_DONE_SIGNAL_BASE_SLOT",
        ] {
            assert!(slots.contains(anchor), "slot_layout const lost: {anchor}");
        }
    }

    /// The contract binds the new row, the typed error, the badge
    /// rule, and the Fase-4 dispositions.
    #[test]
    fn anchors_contract_fase4_disposition() {
        let contract = read_anchor(CONTRACT);
        for needle in [
            "SYS_TCB_BIND_NOTIFICATION",
            "SYS_ERR_NOTIFICATION_UNBADGED",
            "row 92 is armed",
            "IPC Fase 4",
        ] {
            assert!(
                contract.contains(needle),
                "contract disposition missing: {needle}"
            );
        }
    }

    /// The freeze census names the new row + error and the lane's §13
    /// amendment row.
    #[test]
    fn anchors_freeze_amendment_and_manifest() {
        let freeze = read_anchor(FREEZE);
        for needle in [
            "SYS_TCB_BIND_NOTIFICATION",
            "SYS_ERR_NOTIFICATION_UNBADGED",
            "ipc-fase4",
        ] {
            assert!(freeze.contains(needle), "freeze doc missing: {needle}");
        }
    }

    /// The formal model carries the Fase-4 states: `bound_tcb`,
    /// `bound_notif`, `notified`, the new actions/events, and the I9
    /// symmetry invariant.
    #[test]
    fn anchors_model_bound_notification_states() {
        let model = flat(&read_anchor(MODEL));
        for anchor in [
            "bound_tcb",
            "bound_notif",
            "notified",
            "Action::BindNotif",
            "Action::UnbindNotif",
            "Event::BoundSignal",
            "Event::SignalRefused",
            "Event::ConsumeBoundWord",
            "fnbound_word_pending(",
        ] {
            assert!(model.contains(anchor), "ipc-model anchor lost: {anchor}");
        }
        let explore = flat(&read_anchor(EXPLORE));
        assert!(
            explore.contains("I9"),
            "the I9 pairing-symmetry invariant is missing"
        );
    }

    /// The helpers leg: `write_notification_output_buffered_or` is the
    /// signal-class output shape (sender `u64::MAX`, label 0, len 1).
    #[test]
    fn anchors_helpers_notification_output_shape() {
        let helpers = flat(&read_anchor(HELPERS));
        assert!(
            helpers.contains("fnwrite_notification_output_buffered_or("),
            "the notification-output writer is missing"
        );
    }

    // ---------------------------------------------------------------
    // BOOKKEEPING — lane grammar.
    // ---------------------------------------------------------------
    #[test]
    fn bookkeeping_lane_row_docs_sidecar_and_sorted_inserts() {
        let root = repo_root();
        assert!(root.join(ADR).exists(), "ADR IPC-FASE4 missing");
        assert!(root.join(LANEDOC).exists(), "lane doc IPC_FASE4 missing");
        assert!(root.join(SIDECAR).exists(), "sidecar cmd.txt missing");
        let contract = read_anchor(CONTRACT);
        assert!(contract.contains("SYS_ERR_NOTIFICATION_UNBADGED"));
        let freeze = read_anchor(FREEZE);
        assert!(
            freeze.contains("SYS_TCB_BIND_NOTIFICATION")
                && freeze.contains("SYS_ERR_NOTIFICATION_UNBADGED"),
            "the freeze census must name the Fase-4 rows"
        );
        let track = read_anchor(TRACKER);
        let last_data_row = track
            .lines()
            .filter(|l| l.starts_with("| ipc-fase4-bound-notifications |"))
            .last()
            .expect("TRACK-U ipc-fase4-bound-notifications row missing");
        assert!(last_data_row.starts_with("| ipc-fase4-bound-notifications |"));
        assert!(crate::successor_admits("pub mod r_ipc_fase4;"));
        assert!(crate::successor_admits("| ipc-fase4-bound-notifications |"));
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.trim_end().ends_with("pub mod r_w13_guest_oom;") /* Re-aim (merge-w13-guest-oom union): END decl is the fused tip's guest-oom lane */ || lib.trim_end().ends_with("pub mod r_ipc_fase4;") || lib.trim_end().ends_with("pub mod r_sweep_w16_census;") || lib.trim_end().ends_with("pub mod r_w25_ambient_inventory;") || lib.trim_end().ends_with("pub mod r_corr_w25_pidfd;") || lib.trim_end().ends_with("pub mod r_w25_heal_derived;") || lib.trim_end().ends_with("pub mod r_fix_w25_sys2_vspace;") /* Re-aim (w25-sys2-vspace): this lane's END decl */ || lib.trim_end().ends_with("pub mod r_fix_w25_ucv_aliasing;") /* Re-aim (fix-w25-ucv-aliasing): this lane's END decl */, /* Re-aim (sweep-w16-census): this lane's END decl admitted */
            "this decl must be the lib.rs END row"
        );
    }
}
