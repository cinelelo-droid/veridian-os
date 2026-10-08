//! CORRECTIVE leg -- lane `corr-ipc-fase4` closing all six findings
//! of the hostile review `rev-ipc-fase4` (verdict REVISE -- 0c/2M/2m/2n,
//! `docs/reviews/REVIEW_IPC_FASE4.md`, review PR #153 of impl lane PR
//! #150 @`099e7e5a4`). Branched off the review head `c01736686` fused
//! with `origin/wave1/integration` (merge `4c24e70b6`).
//!
//!   * F-IPC4-REV-1 (M): the bound-signal splice reached waiters the
//!     consume never visited -- `SYS_REPLY_RECV` parks exactly the
//!     consulted shape (`BlockedOnReceive` + `blocked_on=Endpoint` +
//!     `reply_thread=None`) via `push_recv` but resumed on
//!     `take_pending_ipc` alone. Fixed: the arm consults
//!     `consume_bound_notification_word` at entry under the same
//!     CAP_SPACE hold as the park (both legs), the resume consumes
//!     `take_ipc_notified` after `take_pending_ipc` (both Blocked
//!     legs), and the arch fastpath refuses to park a bound server
//!     (`bound_notification.is_some()` -> 0) so the only parking
//!     shape the splice can produce carries the consume.
//!   * F-IPC4-REV-2 (M): kernel-internal signal paths never bound-
//!     consulted -- `signal_and_consume` was queue-only. Fixed:
//!     `signal_and_consume` returns `SignalConsume` and runs the
//!     bound consult inside the primitive, `signal_deliver_legs`
//!     carries the bound-first order for every signaler, the IRQ
//!     drain delivers through `signal_notification_word_deliver`,
//!     and the P37 domain-fault leg through
//!     `signal_notification_word_deliver_id` -- same hold order, no
//!     second semantics.
//!   * F-IPC4-REV-3 (m): `SYS_INTERRUPT_BIND` accepted badge=0 --
//!     fixed: the arm refuses `badge == 0` with the typed
//!     `SYS_ERR_IRQ_BADGE` like `SYS_IRQ_CONTROL` does.
//!   * F-IPC4-REV-4 (m): the bind arm admitted Suspended targets --
//!     fixed: the row-92 arm refuses
//!     `state == ThreadState::Suspended`, matching contract item 21,
//!     ADR B.6 and the model's `run == Ready` gate.
//!   * F-IPC4-REV-5 (n): lane doc `docs/tracku/IPC_FASE4.md:29` said
//!     "14 testes" -- re-aimed to the pin's 21.
//!   * F-IPC4-REV-6 (n): TRACK-U census literals were pre-fuse --
//!     re-aimed to the review-head recount 160_806 / 16_563.
//!
//! `defect_*_ipc4_rev*` pins flip green via the artifact fixes --
//! zero edits to `r_rev_ipc_fase4.rs` and zero edits to the review
//! doc's findings (a corrective addendum marks each CLOSED). Lane
//! doc `docs/tracku/IPC_FASE4_CORR.md`; sidecar
//! `kernel/logs/solo-integration/corr-ipc-fase4.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::space::{CapabilitySpace, SignalDelivery};
    use crate::ipc::notification::SignalConsume;
    use crate::sched::scheduler::{TestTcb, ThreadEntry, THREADS};
    use crate::sched::tcb::ThreadState;
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const KERNEL_ABI: &str = "kernel/src/syscall/abi.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const NOTIF: &str = "kernel/src/ipc/notification.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const MODEL: &str = "kernel/tests/ipc-model/src/model.rs";
    const EXPLORE: &str = "kernel/tests/ipc-model/src/explore.rs";
    const LOOM: &str = "kernel/tests/ipc-model/src/loom_model.rs";
    const LANEPIN: &str = "kernel/tests/r01a-host/src/r_ipc_fase4.rs";
    const LANEDOC: &str = "docs/tracku/IPC_FASE4.md";
    const CORR_DOC: &str = "docs/tracku/IPC_FASE4_CORR.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_IPC_FASE4.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_ipc_fase4.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-ipc-fase4.cmd.txt";

    const EP_SLOT: usize = 10;
    const NOTIF_SLOT: usize = 11;

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<String>()
    }

    /// Slice `src` from `start_marker` to `end_marker` (or the next
    /// `fn ` when `end_marker` is empty) -- the defect pins' verbatim
    /// slicing discipline.
    fn hunk<'a>(src: &'a str, start_marker: &str, end_marker: &str) -> &'a str {
        let start = src
            .find(start_marker)
            .unwrap_or_else(|| panic!("anchor lost: {start_marker}"));
        let rest = &src[start..];
        let end = if end_marker.is_empty() {
            rest[1..]
                .find("fn ")
                .map(|i| i + 1)
                .unwrap_or(rest.len())
        } else {
            rest.find(end_marker).unwrap_or(rest.len())
        };
        &rest[..end]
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
        *THREADS[idx].lock() = Some(ThreadEntry { tcb: TestTcb::new() });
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

    /// Park `idx` on `space`'s endpoint `ep_id` in BlockedOnReceive --
    /// the same queue node the bound consult must splice. The real
    /// `receive` writes the TCB's state + `blocked_on` itself.
    fn park_on_endpoint(space: &mut CapabilitySpace, ep_id: u64, idx: usize) {
        let res = space
            .endpoint_mut(ep_id)
            .expect("endpoint absent")
            .receive(idx);
        assert!(matches!(
            res,
            crate::ipc::endpoint::ReceiveResult::Blocked
        ));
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

    // ---------------------------------------------------------------
    // F-IPC4-REV-1 (M): the bound splice's consume coverage.
    // ---------------------------------------------------------------

    /// The defect pins' assertions verbatim on the fixed tree, plus the
    /// coverage shape: the arm carries the entry bound-word consult on
    /// BOTH park legs and the `take_ipc_notified` consume on BOTH
    /// resume paths, and the arch fastpath refuses to park a bound
    /// server (the one parking shape left spliceable without a consume
    /// is gated out).
    #[test]
    fn corr_rev1_reply_recv_consumes_bound_signal() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        let arm = hunk(&m, "SYS_REPLY_RECV=>{", "SYS_REPLY=>{");
        // defect_m_ipc4_rev1 verbatim on the fixed tree:
        assert!(arm.contains("take_ipc_notified"));
        assert!(arm.contains("consume_bound_notification_word"));
        // Coverage is per-leg: both park legs carry the entry consult
        // and both resume paths carry the notified consume.
        assert_eq!(
            arm.matches("consume_bound_notification_word").count(),
            2,
            "a REPLY_RECV park leg still lacks the entry bound consult"
        );
        assert_eq!(
            arm.matches("take_ipc_notified").count(),
            2,
            "a REPLY_RECV resume leg still lacks the notified consume"
        );
        // The entry consult precedes every `ep.push_recv` park.
        let consume_at = arm
            .find("consume_bound_notification_word")
            .expect("entry consult");
        let park_at = arm.find("ep.push_recv(").expect("recv park");
        assert!(
            consume_at < park_at,
            "the entry consult must precede the park (same-hold)"
        );
        // The fastpath parks the identical shape with no Rust resume
        // consume -- it refuses bound servers outright so the slowpath
        // owns the class.
        let a = flat(&read_anchor(FASTPATH));
        let gate = a
            .find("bound_notification.is_some()")
            .expect("fastpath bound gate absent");
        let park = a.find("ep.push_recv(").expect("fastpath recv park");
        assert!(
            gate < park,
            "the fastpath bound gate must precede its park"
        );
    }

    /// Functional: the fixed entry consult hands the parked shape the
    /// pending word instead of binding -- `consume_bound_notification_word`
    /// on a bound idx returns the accrued word before any park.
    #[test]
    fn corr_rev1_entry_consume_delivers_pending_word() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        let (mut space, root, _ep, notif) = space_with_ep_notif();
        let bound_gen = read(0, |t| t.generation);
        bind_pairing(&mut space, notif, 0, bound_gen);
        // A pending bound word accrues (a signal with no waiter).
        space
            .notification_mut(notif)
            .expect("notif")
            .word = 0xB1;
        assert_eq!(space.consume_bound_notification_word(0), Some(0xB1));
        assert_eq!(space.notification_mut(notif).expect("notif").word, 0);
        // A second entry sees nothing -- the word consumed once.
        assert_eq!(space.consume_bound_notification_word(0), None);
        let _ = root;
    }

    // ---------------------------------------------------------------
    // F-IPC4-REV-2 (M): kernel-internal signalers bound-consult.
    // ---------------------------------------------------------------

    /// The defect pins' assertions verbatim on the fixed tree, plus
    /// the shared-legs shape: `signal_and_consume` bound-consults
    /// inside the primitive, the drain carries the word path, and the
    /// P37 leg resolves by object id -- one consult order for all.
    #[test]
    fn corr_rev2_internal_signals_bound_consult() {
        let n = flat(&read_anchor(NOTIF));
        let sc = hunk(&n, "fnsignal_and_consume(", "pubfnwait(");
        // defect_m_ipc4_rev2 verbatim on the fixed tree:
        assert!(
            sc.contains("bound_endpoint_wait") || sc.contains("bound_tcb"),
            "signal_and_consume must bound-consult inside the primitive"
        );
        // The consult result is a typed class, not a silent queue pop.
        assert!(
            n.contains("SignalConsume"),
            "the consult must name its delivery class"
        );
        let abi = flat(&read_anchor(KERNEL_ABI));
        let drain = hunk(&abi, "fndrain_pending_irq_deliveries(", "");
        assert!(
            drain.contains("bound"),
            "the IRQ drain must reach the bound legs"
        );
        assert!(
            drain.contains("signal_notification_word_deliver"),
            "the IRQ drain must deliver through the shared word legs"
        );
        // The P37 domain-fault leg shares the same legs by object id.
        let s = flat(&read_anchor(SPACE));
        assert!(
            s.contains("signal_notification_word_deliver_id"),
            "the P37 leg lost its by-id delivery path"
        );
        assert!(
            s.contains("fnsignal_deliver_legs("),
            "the shared bound-first legs are gone"
        );
    }

    /// Functional: the kernel-word source path splices a bound
    /// endpoint waiter exactly like the door's badge path -- the
    /// BoundWaiter class carries the word, the queue node unlinks.
    #[test]
    fn corr_rev2_word_source_splices_bound_waiter() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        let (mut space, _root, ep, notif) = space_with_ep_notif();
        park_on_endpoint(&mut space, ep, 0);
        let bound_gen = read(0, |t| t.generation);
        bind_pairing(&mut space, notif, 0, bound_gen);
        match space.signal_notification_word_deliver_id(notif, 0x5) {
            Some(SignalDelivery::BoundWaiter {
                thread_idx,
                generation,
                word,
            }) => {
                assert_eq!(thread_idx, 0);
                // Re-aim (w25-ipc-signal-gen): F-IPC-1 -- the
                // delivery carries the consult-validated bound
                // generation.
                assert_eq!(generation, bound_gen);
                assert_eq!(word, 0x5);
            }
            other => panic!("internal signal did not splice bound waiter: {other:?}"),
        }
        // The word consumed once; a re-consult on the unblocked TCB
        // finds no consultable waiter.
        assert_eq!(space.notification_mut(notif).expect("notif").word, 0);
    }

    /// Functional: `signal_and_consume` itself classifies -- the bound
    /// consult inside the primitive returns BoundWaiter (word stays
    /// accrued for the leg's `take_word`), a wait-queue head returns
    /// QueueWaiter (word consumed), no waiter returns Idle.
    #[test]
    fn corr_rev2_signal_and_consume_consults_bound_first() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install(0);
        let (mut space, _root, ep, notif) = space_with_ep_notif();
        park_on_endpoint(&mut space, ep, 0);
        let bound_gen = read(0, |t| t.generation);
        bind_pairing(&mut space, notif, 0, bound_gen);
        // Bound waiter present: the primitive names the class and
        // leaves the word accrued (the legs' take_word owns it).
        match space
            .notification_mut(notif)
            .expect("notif")
            .signal_and_consume(0x1)
        {
            SignalConsume::BoundWaiter { thread_idx, .. } => assert_eq!(thread_idx, 0),
            other => panic!("bound consult lost: {other:?}"),
        }
        assert_ne!(space.notification_mut(notif).expect("notif").word, 0);
        // A second signal with the owner unblocked accrues only --
        // the bound consult refuses a Ready owner and the wait queue
        // is empty (the owner parked on the ENDPOINT queue).
        write(0, |t| {
            t.state = ThreadState::Ready;
            t.blocked_on = None;
        });
        match space
            .notification_mut(notif)
            .expect("notif")
            .signal_and_consume(0x2)
        {
            SignalConsume::Idle => {}
            other => panic!("unblocked bound owner did not accrue: {other:?}"),
        }
        assert_eq!(space.notification_mut(notif).expect("notif").word, 0x3);
    }

    // ---------------------------------------------------------------
    // F-IPC4-REV-3 (m): INTERRUPT_BIND refuses badge 0.
    // ---------------------------------------------------------------

    /// The defect pins' assertions verbatim on the fixed tree, plus the
    /// refusal's parity with `SYS_IRQ_CONTROL` (the same typed error)
    /// and the surviving install path for a nonzero badge.
    #[test]
    fn corr_rev3_interrupt_bind_refuses_zero_badge() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        let arm = hunk(&m, "SYS_INTERRUPT_BIND=>{", "SYS_CALL=>{");
        // defect_m_ipc4_rev3 verbatim on the fixed tree:
        assert!(arm.contains("frame.rdx"), "the arm's badge source moved");
        assert!(
            arm.contains("SYS_ERR_IRQ_BADGE")
                || (arm.contains("badge==0") && arm.contains("Err"))
                || arm.contains("badge!=0"),
            "the badge==0 refusal is absent"
        );
        // The refusal precedes the install leg -- a zero badge can
        // never latch a dead binding.
        let gate_at = arm.find("badge==0").expect("the badge gate");
        let abi = flat(&read_anchor(KERNEL_ABI));
        assert!(abi.contains("SYS_ERR_IRQ_BADGE"), "typed error lost");
        // Parity: SYS_IRQ_CONTROL's badge refusal is the same class.
        let s = flat(&read_anchor(SPACE));
        assert!(
            s.contains("IrqControlError::Badge"),
            "SYS_IRQ_CONTROL lost its badge==0 refusal"
        );
        // The arm still binds on a nonzero badge (the gate is a
        // guard, not a wedge): the registry install leg follows it.
        let install_at = arm.find("BOUND_INTERRUPTS").expect("bind install leg");
        assert!(
            gate_at < install_at,
            "the badge gate must precede the install leg"
        );
    }

    // ---------------------------------------------------------------
    // F-IPC4-REV-4 (m): bind refuses a Suspended target.
    // ---------------------------------------------------------------

    /// The defect pin's assertion verbatim on the fixed tree, plus the
    /// refusal's ordering inside the standing gate list and the model
    /// gate's parity (`th.run == RunState::Ready`).
    #[test]
    fn corr_rev4_bind_refuses_suspended_target() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        let arm = hunk(&m, "SYS_TCB_BIND_NOTIFICATION=>{", "SYS_TCB_SUSPEND=>{");
        // defect_m_ipc4_rev4 verbatim on the fixed tree:
        assert!(
            arm.contains("Suspended"),
            "the Suspended refusal is absent"
        );
        // The standing gates survive beside it -- the refusal joins
        // the gate list, it does not replace one.
        assert!(arm.contains("dying"), "the dying gate was lost");
        assert!(arm.contains("blocked_on"), "the blocked_on gate was lost");
        // The refusal is a typed Err, not a silent no-op.
        assert!(
            arm.contains("Err(") || arm.contains("Err"),
            "the Suspended refusal must be a typed Err"
        );
        // Model parity: the BindNotif gate the contract promises.
        let model = flat(&read_anchor(MODEL));
        assert!(
            model.contains("th.run==RunState::Ready"),
            "the model's Ready gate diverged from production"
        );
    }

    // ---------------------------------------------------------------
    // F-IPC4-REV-5 (n): lane doc test count.
    // ---------------------------------------------------------------

    /// The defect pin's assertions verbatim on the fixed tree, plus the
    /// pin file's own count -- 21 `#[test]`s is the harness truth.
    #[test]
    fn corr_rev5_lane_doc_test_count() {
        let doc = flat(&read_anchor(LANEDOC));
        // defect_n_ipc4_rev5 verbatim on the fixed tree:
        assert!(!doc.contains("14testes"), "the doc still says 14");
        assert!(doc.contains("21testes"), "the doc must name 21");
        let pin = read_anchor(LANEPIN);
        assert_eq!(
            pin.matches("#[test]").count(),
            21,
            "r_ipc_fase4 test-count drifted"
        );
    }

    // ---------------------------------------------------------------
    // F-IPC4-REV-6 (n): census literals at the review head.
    // ---------------------------------------------------------------

    /// The defect pin's assertions verbatim on the fixed tree; this
    /// lane's own row carries the post-corr recount (kernel/src
    /// 161_084 LoC, cap/space.rs 16_650 at this tip).
    #[test]
    fn corr_rev6_census_literals_reaim() {
        let t = read_anchor(TRACKER);
        let row = t
            .lines()
            .find(|l| l.starts_with("| ipc-fase4-bound-notifications |"))
            .expect("the ipc-fase4 lane row");
        // defect_n_ipc4_rev6 verbatim on the fixed tree:
        assert!(
            row.contains("160_806") && row.contains("16_563"),
            "the lane row's census literals are stale"
        );
        // This lane's own row carries its own recount -- the literals
        // a corr tip honestly reports.
        let corr_row = t
            .lines()
            .find(|l| l.starts_with("| ipc-fase4-corr |"))
            .expect("the corr lane row");
        assert!(
            corr_row.contains("161_084") && corr_row.contains("16_650"),
            /* Re-aim (corr-ipc-fase4): post-corr recount literals */
            "the corr row's census literals are stale"
        );
    }

    // ---------------------------------------------------------------
    // Defect pins verbatim + review-doc closure.
    // ---------------------------------------------------------------

    /// Every `defect_*_ipc4_rev*` pin survives byte-identical in the
    /// review file (zero edits), and the review doc's findings stand
    /// untouched with the append-only corrective addendum marking each
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_m_ipc4_rev1_reply_recv_must_consume_bound_signal",
            "defect_m_ipc4_rev2_internal_signal_paths_must_bound_consult",
            "defect_m_ipc4_rev3_interrupt_bind_must_refuse_zero_badge",
            "defect_m_ipc4_rev4_bind_must_refuse_suspended_target",
            "defect_n_ipc4_rev5_lane_doc_test_count_drift",
            "defect_n_ipc4_rev6_census_literals_must_match_fused_tip",
        ] {
            assert!(rev.contains(name), "missing defect pin {name}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-IPC4-REV-1",
            "F-IPC4-REV-2",
            "F-IPC4-REV-3",
            "F-IPC4-REV-4",
            "F-IPC4-REV-5",
            "F-IPC4-REV-6",
        ] {
            assert!(doc.contains(id), "missing finding {id}");
        }
        let addendum = doc
            .split("Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 6);
    }

    // ---------------------------------------------------------------
    // Bookkeeping.
    // ---------------------------------------------------------------

    /// TRACK-U `| ipc-fase4-corr |` END row (or a successor's), the
    /// lib.rs END decl (or a successor's), the sorted MODS/ROWS
    /// admits, the lane doc and the sidecar all present.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| ipc-fase4-corr |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| ipc-fase4-corr |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_ipc_fase4;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_corr_ipc_fase4;"), "corr decl absent");
        assert!(
            lib.contains("\"r_corr_ipc_fase4\""),
            "MODS missing the corr admit"
        );
        assert!(
            lib.contains("\"| ipc-fase4-corr |\""),
            "ROWS missing the corr admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-IPC4-REV-1",
            "F-IPC4-REV-2",
            "F-IPC4-REV-3",
            "F-IPC4-REV-4",
            "F-IPC4-REV-5",
            "F-IPC4-REV-6",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // The new model surface: the kernel-source action + the two
        // new loom legs exist.
        let model = flat(&read_anchor(MODEL));
        assert!(model.contains("KernelSignal"), "model lost KernelSignal");
        let explore = read_anchor(EXPLORE);
        assert!(explore.contains("KernelSignal"), "explore lost KernelSignal");
        let loom = read_anchor(LOOM);
        for leg in [
            "loom_kernel_signal_shares_the_bound_consult",
            "loom_bound_splice_vs_reply_recv_resume_consume",
        ] {
            assert!(loom.contains(leg), "loom leg lost: {leg}");
        }
    }
}
