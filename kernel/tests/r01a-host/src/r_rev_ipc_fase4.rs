//! Review lane `rev-ipc-fase4` — hostile independent review pins for
//! lane `ipc-fase4-bound-notifications` @`099e7e5a4` (PR #150 — IPC
//! Fase 4 of the evolution program: `SYS_TCB_BIND_NOTIFICATION` at
//! row 92, `SYS_SIGNAL` badge-OR with
//! `SYS_ERR_NOTIFICATION_UNBADGED = u64::MAX-27` as the new
//! `LAPSE_BAND_FLOOR`, bound-consult-first inside the CAP_SPACE hold,
//! gen+ipc_block_seq splice, RECV-entry consume, symmetric teardown;
//! review doc `docs/reviews/REVIEW_IPC_FASE4.md`). Read-only on
//! production files and on the lane's own files: every committed
//! claim was re-derived first-hand at the review head
//! (`feat/ipc-fase4` tip fused with `wave1/integration`, merge-base
//! `fc9d5cbb5`) — the `rev_*` legs re-read the shipped shapes and the
//! defect pins assert the FIXED shape against this tree.
//!
//! Verdict REVISE — 0c/2M/2m/2n. Defect pins (`defect_*`) assert the
//! FIXED shape and are expected-red on this head:
//!
//! - F-IPC4-REV-1 (M): the bound-signal splice reaches waiters the
//!   consume never visits — `SYS_REPLY_RECV` parks `BlockedOnReceive`
//!   + `blocked_on = Endpoint` + `reply_thread = None` (the exact
//!   shape `bound_endpoint_wait` consults: notification.rs:68-91) via
//!   `ep.push_recv` (mod.rs:~5685/:5923, and the fastpath's own
//!   `push_recv` at arch/x86_64/syscall.rs:943), but the arm's resume
//!   path consumes `take_pending_ipc` only — `take_ipc_notified`
//!   exists at exactly one site (mod.rs:1248, inside `SYS_RECV`) and
//!   the arm carries no entry `consume_bound_notification_word`
//!   either (:959-analog absent). A spliced server wakes past every
//!   flag check, takes no pending, and exits on the raw
//!   `message.words[0]` fallback — it receives garbage word0 instead
//!   of the signal-class output; `ipc_notified`/`notification_bits`
//!   stay armed, a later `take_ipc_wait_cancelled` refuses a
//!   legitimate suspend-cancel as "commit evidence"
//!   (scheduler.rs:2948-2953), and a second bound-signal splice
//!   overwrites `notification_bits` (`= word`, mod.rs:3738) — the
//!   first word is silently lost (the consult at
//!   notification.rs:68-91 does not gate on `ipc_notified`).
//! - F-IPC4-REV-2 (M): the kernel-internal signal paths never bound-
//!   consult — `signal_and_consume` (ipc/notification.rs:395-404) is
//!   queue-only, and it is the delivery primitive for the IRQ drain
//!   (`drain_pending_irq_deliveries`, syscall/abi.rs:1280) and the
//!   P37 domain-fault leg (cap/space.rs:6425). A bound TCB parked in
//!   `BlockedOnReceive` on an endpoint is never spliced or woken by
//!   an IRQ/fault signal — the word accrues on the object (a later
//!   `SYS_RECV` entry consume could take it only if the waiter were
//!   woken by something else first). The IRQ path is the canonical
//!   bound-notification source — a driver parked in RECV/REPLY_RECV
//!   whose notification is bound for IRQ wake is woken by nothing.
//! - F-IPC4-REV-3 (m): three surfaces claim both IRQ bind doors
//!   refuse badge=0 via `SYS_ERR_IRQ_BADGE` — TRACK-U row 934,
//!   ADR rule-4 text, contract §3.6 item-22 tail — but
//!   `SYS_INTERRUPT_BIND` reads `let badge = frame.rdx`
//!   (mod.rs:4584) and installs it ungated (the arm has no
//!   `badge == 0` refusal; only `SYS_IRQ_CONTROL` gates —
//!   space.rs:4457). A badge-0 INTERRUPT_BIND latches a silently
//!   dead binding (`signal_and_consume` no-ops on word 0) instead of
//!   the claimed typed refusal — pre-existing door, re-asserted as
//!   satisfied at this tip.
//! - F-IPC4-REV-4 (m): the bind refusal set diverges from every
//!   written contract — contract §3.6 item 21 (:367), ADR B.6
//!   (docs/adr/IPC-FASE4.md:107) and the model's `BindNotif` gate
//!   (`th.run == RunState::Ready`, model.rs:926) all say a Suspended
//!   target refuses; the arm (mod.rs:2951-3047, plus the
//!   SET_IPC_BUFFER template it mirrors) gates only `blocked_on` /
//!   `dying` / pairing cardinality — a Suspended target binds fine.
//!   The model can never explore a shape production admits.
//! - F-IPC4-REV-5 (n): lane doc drift — docs/tracku/IPC_FASE4.md:29
//!   says "14 testes"; `r_ipc_fase4.rs` carries 21 `#[test]`s (the
//!   cell's own parenthetical lists 10 functional + 10 anchors +
//!   bookkeeping = 21).
//! - F-IPC4-REV-6 (n): TRACK-U census literals stale at the fused
//!   tip — row 934 claims kernel/src `160_789` LoC and space.rs
//!   `16_562`; the merge `ac6e5e2ae` (w10-guest-tick + w12-virtio-net
//!   chains) added 17/1 lines, so the review-head recount is
//!   `160_806` / `16_563` (the post-merge sidecar re-ran gates but
//!   never re-aimed the literals; files=248 / unsafe{=567 / asm=141 /
//!   SYS_*=129 all re-derive clean).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use veridian_shared::syscall_abi::{
        is_lapse_word, SYS_ERR_NOTIFICATION_UNBADGED, SYS_TCB_BIND_NOTIFICATION,
    };

    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const KERNEL_ABI: &str = "kernel/src/syscall/abi.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const NOTIF: &str = "kernel/src/ipc/notification.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const MODEL: &str = "kernel/tests/ipc-model/src/model.rs";
    const EXPLORE: &str = "kernel/tests/ipc-model/src/explore.rs";
    const LOOM: &str = "kernel/tests/ipc-model/src/loom_model.rs";
    const LANEPIN: &str = "kernel/tests/r01a-host/src/r_ipc_fase4.rs";
    const LANEDOC: &str = "docs/tracku/IPC_FASE4.md";
    const ADR: &str = "docs/adr/IPC-FASE4.md";
    const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const FREEZE: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const LIBVERIDIAN: &str = "libveridian/src/syscalls.rs";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/ipc-fase4.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-ipc-fase4.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_IPC_FASE4.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<String>()
    }

    /// Slice `src` from `start_marker` to `end_marker` (or the next
    /// `#[test]`/`fn` when `end_marker` is empty).
    fn hunk<'a>(src: &'a str, start_marker: &str, end_marker: &str) -> &'a str {
        let start = src
            .find(start_marker)
            .unwrap_or_else(|| panic!("anchor lost: {start_marker}"));
        let rest = &src[start..];
        let end = if end_marker.is_empty() {
            rest[1..].find("fn ").map(|i| i + 1).unwrap_or(rest.len())
        } else {
            rest.find(end_marker).unwrap_or(rest.len())
        };
        &rest[..end]
    }

    // ── F-IPC4-REV-1 (M): spliceable waiters without a consume ─────
    // Fixed shape: the `SYS_REPLY_RECV` arm consumes `take_ipc_notified`
    // on its post-block resume paths (both park legs — the reply-leg
    // chained park and the empty-queue park) and consults
    // `consume_bound_notification_word` at entry like `SYS_RECV`
    // (mod.rs:959). Expected-red: the arm carries neither — a spliced
    // bound server wakes into `take_pending_ipc` → raw `message.words[0]`
    // garbage and leaks `ipc_notified`/`notification_bits` into its next
    // wait (the only consume sits at mod.rs:1248 under `SYS_RECV`).
    #[test]
    fn defect_m_ipc4_rev1_reply_recv_must_consume_bound_signal() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        let arm = hunk(&m, "SYS_REPLY_RECV=>{", "SYS_REPLY=>{");
        // The wake consume: a spliced bound waiter must resolve its
        // signal-class word, not the raw frame register.
        assert!(
            arm.contains("take_ipc_notified"),
            "F-IPC4-REV-1: SYS_REPLY_RECV's resume still consumes only \
             take_pending_ipc — a bound-signal spliced waiter exits on \
             garbage word0 with ipc_notified/notification_bits left \
             armed for its next unrelated wait"
        );
        // The entry consume: a pending bound word must deliver the
        // signal-class output before the arm ever enqueue
        // (SYS_RECV does this at :959).
        assert!(
            arm.contains("consume_bound_notification_word"),
            "F-IPC4-REV-1: SYS_REPLY_RECV still lacks the entry bound-word \
             consume — a pending bound word parks the server instead of \
             delivering the signal-class output"
        );
    }

    // ── F-IPC4-REV-2 (M): kernel-internal signals never bound-consult ──
    // Fixed shape: the shared queue-pop primitive (or its kernel-internal
    // callers) must run the bound consult so an IRQ/P37-domain-fault
    // signal splices a bound endpoint waiter exactly like the
    // `SYS_SIGNAL` door does. Expected-red: `signal_and_consume` is
    // queue-only and the IRQ drain + P37 leg call it verbatim.
    #[test]
    fn defect_m_ipc4_rev2_internal_signal_paths_must_bound_consult() {
        let n = flat(&read_anchor(NOTIF));
        let sc = hunk(&n, "fnsignal_and_consume(", "pubfnwait(");
        assert!(
            sc.contains("bound_endpoint_wait") || sc.contains("bound_tcb"),
            "F-IPC4-REV-2: signal_and_consume is still queue-only — the \
             primitive every kernel-internal signaler uses never consults \
             the bound pairing"
        );
        let abi = flat(&read_anchor(KERNEL_ABI));
        let drain = hunk(&abi, "fndrain_pending_irq_deliveries(", "");
        assert!(
            drain.contains("bound"),
            "F-IPC4-REV-2: the IRQ drain still calls queue-only \
             signal_and_consume(entry.badge) — an IRQ on a bound \
             notification cannot splice/wake the parked owner"
        );
    }

    // ── F-IPC4-REV-3 (m): INTERRUPT_BIND accepts badge 0 ───────────
    // Fixed shape: the arm refuses a badge-0 bind with
    // `SYS_ERR_IRQ_BADGE` exactly like `SYS_IRQ_CONTROL`
    // (space.rs:4457) — the claim the lane re-asserted in the
    // contract item-22 tail, the ADR and TRACK-U. Expected-red: the
    // arm reads `frame.rdx` and never gates it.
    #[test]
    fn defect_m_ipc4_rev3_interrupt_bind_must_refuse_zero_badge() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        let arm = hunk(&m, "SYS_INTERRUPT_BIND=>{", "SYS_CALL=>{");
        assert!(
            arm.contains("frame.rdx"),
            "F-IPC4-REV-3: the arm's badge source moved — re-derive"
        );
        assert!(
            arm.contains("SYS_ERR_IRQ_BADGE")
                || (arm.contains("badge==0") && arm.contains("Err"))
                || arm.contains("badge!=0"),
            "F-IPC4-REV-3: SYS_INTERRUPT_BIND still accepts badge=0 — the \
             claimed SYS_ERR_IRQ_BADGE refusal (contract §3.6 item 22, \
             ADR rule 4, TRACK-U row) does not exist on this door"
        );
    }

    // ── F-IPC4-REV-4 (m): bind admits a Suspended target ───────────
    // Fixed shape: the row-92 arm (or the space helper it calls)
    // refuses a `Suspended` target — contract §3.6 item 21, ADR B.6
    // and the model's `run == Ready` gate all promise it.
    // Expected-red: the arm gates `dying`/`blocked_on`/cardinality
    // only; a Suspended TCB installs the pairing.
    #[test]
    fn defect_m_ipc4_rev4_bind_must_refuse_suspended_target() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        let arm = hunk(&m, "SYS_TCB_BIND_NOTIFICATION=>{", "SYS_TCB_SUSPEND=>{");
        assert!(
            arm.contains("Suspended"),
            "F-IPC4-REV-4: the row-92 arm never gates \
             `state == ThreadState::Suspended` — contract §3.6 item 21, \
             ADR B.6 and the model's BindNotif gate all say it refuses"
        );
    }

    // ── F-IPC4-REV-5 (n): lane doc test-count drift ────────────────
    // Fixed shape: the harness cell names the pin's real test count
    // (21). Expected-red: it says 14.
    #[test]
    fn defect_n_ipc4_rev5_lane_doc_test_count_drift() {
        let doc = flat(&read_anchor(LANEDOC));
        assert!(
            !doc.contains("14testes"),
            "F-IPC4-REV-5: docs/tracku/IPC_FASE4.md still says \"14 \
             testes\" — r_ipc_fase4.rs carries 21 #[test]s"
        );
        assert!(
            doc.contains("21testes"),
            "F-IPC4-REV-5: the harness cell must name the pin's 21 tests"
        );
    }

    // ── F-IPC4-REV-6 (n): census literals stale at the fused tip ───
    // Fixed shape: the TRACK-U row's kernel/src recount matches the
    // review head — `160_806` LoC and space.rs `16_563` (the fuse
    // merge `ac6e5e2ae` landed +17/+1 after the literals were
    // written). Expected-red: the row carries the pre-fuse numbers.
    #[test]
    fn defect_n_ipc4_rev6_census_literals_must_match_fused_tip() {
        let t = read_anchor(TRACKER);
        let row = t
            .lines()
            .find(|l| l.starts_with("| ipc-fase4-bound-notifications |"))
            .expect("the ipc-fase4 lane row");
        assert!(
            row.contains("160_806") && row.contains("16_563"),
            "F-IPC4-REV-6: the lane row's census literals are the \
             pre-fuse values (160_789 / 16_562) — merge ac6e5e2ae added \
             +17 kernel/src LoC and +1 space.rs line before the \
             post-merge sidecar re-ran the gates"
        );
    }

    // ── Verified-sound legs (green on this head) ───────────────────

    /// Row 92 + MAX-27 land verbatim on both twins, the floor honestly
    /// re-points to NOTIFICATION_UNBADGED, and the lapse class still
    /// covers both the generic MAX and the new armed refusal.
    #[test]
    fn rev_ipc4_row92_and_unbadged_floor_honest() {
        for path in [SHARED_ABI, KERNEL_ABI] {
            let abi = flat(&read_anchor(path));
            assert!(
                abi.contains("SYS_TCB_BIND_NOTIFICATION:u64=92"),
                "{path}: row 92 lost or misnumbered"
            );
            assert!(
                abi.contains("SYS_ERR_NOTIFICATION_UNBADGED:u64=u64::MAX-27"),
                "{path}: NOTIFICATION_UNBADGED lost or misnumbered"
            );
        }
        let shared = flat(&read_anchor(SHARED_ABI));
        assert!(
            shared.contains("LAPSE_BAND_FLOOR:u64=SYS_ERR_NOTIFICATION_UNBADGED"),
            "LAPSE_BAND_FLOOR must name NOTIFICATION_UNBADGED — a new \
             armed refusal below REPLY_LOST re-points the floor"
        );
        assert!(is_lapse_word(SYS_ERR_NOTIFICATION_UNBADGED));
        assert_eq!(SYS_ERR_NOTIFICATION_UNBADGED, u64::MAX - 27);
        assert_eq!(SYS_TCB_BIND_NOTIFICATION, 92);
        // No collision with the reserved set (87/88/89/90/91/92 armed).
        for reserved in [87u64, 88, 89, 90, 91] {
            assert_ne!(SYS_TCB_BIND_NOTIFICATION, reserved);
        }
    }

    /// The signal door: `badge == 0` refuses typed UNBADGED *before*
    /// any state moves, the kernel ORs the used cap's own badge, and
    /// RSI is never consulted (the two-arg shape is gone).
    #[test]
    fn rev_ipc4_signal_door_badge_gate_and_rsi_dead() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        let arm = hunk(&m, "SYS_SIGNAL=>{", "SYS_WAIT=>{");
        let badge_at = arm
            .find("notif_cap.badge==0")
            .expect("the badge==0 gate is gone");
        let deliver_at = arm
            .find("signal_notification_deliver")
            .expect("the delivery call is gone");
        assert!(
            badge_at < deliver_at,
            "the UNBADGED refusal must precede the delivery consult"
        );
        assert!(
            arm.contains("SYS_ERR_NOTIFICATION_UNBADGED"),
            "SYS_SIGNAL lost its typed UNBADGED refusal"
        );
        assert!(
            !arm.contains("letbits=frame.rsi"),
            "SYS_SIGNAL still reads caller-supplied bits from RSI"
        );
        let space = flat(&read_anchor(SPACE));
        let deliver = hunk(&space, "fnsignal_notification_deliver(", "");
        assert!(
            deliver.contains("notif.word|=cap.badge"),
            "the signal must OR the used capability's badge — verbatim"
        );
    }

    /// seL4 order under one hold: the bound consult precedes the
    /// wait-queue pop inside `signal_notification_deliver`; the
    /// BoundWaiter arm splices via `remove_thread` (generation +
    /// `ipc_block_seq` identity inside endpoint.rs), consumes the word
    /// once via `take_word`, and stamps `ipc_notified` +
    /// `notification_bits` before `unblock_thread`.
    #[test]
    fn rev_ipc4_bound_consult_first_and_single_consume() {
        let space = flat(&read_anchor(SPACE));
        let body_at = space
            .find("fnsignal_notification_deliver(")
            .expect("signal_notification_deliver gone");
        let body = &space[body_at..(body_at + 9000).min(space.len())];
        let bound_pos = body
            .find("bound_endpoint_wait()")
            .expect("bound consult missing");
        let pop_pos = body.find("pop_wait()").expect("queue leg missing");
        assert!(
            bound_pos < pop_pos,
            "the bound consult must precede the queue leg"
        );
        assert!(body.contains("remove_thread(idx)"));
        assert!(body.contains("take_word()"));
        let m = flat(&read_anchor(SYSCALL_MOD));
        let bound = hunk(&m, "SignalDelivery::BoundWaiter{", "SYS_WAIT=>{");
        assert!(bound.contains("ipc_notified=true"));
        assert!(bound.contains("notification_bits=word"));
        assert!(bound.contains("unblock_thread"));
    }

    /// The consult's gate list is complete: generation-exact,
    /// BlockedOnReceive-only, not dying, no reply pairing, all four
    /// wake flags clear, TCB-half symmetry, `blocked_on` Endpoint.
    #[test]
    fn rev_ipc4_consult_gate_list_complete() {
        let n = flat(&read_anchor(NOTIF));
        let consult = hunk(&n, "fnbound_endpoint_wait(", "");
        for gate in [
            "t.generation!=bound_gen",
            "BlockedOnReceive",
            "t.dying",
            "t.reply_thread.is_some()",
            "t.ipc_timed_out",
            "t.ipc_wait_cancelled",
            "t.ipc_object_destroyed",
            "t.ipc_reply_lost",
            "t.bound_notification!=Some(self.self_handle)",
            "BlockedOn::Endpoint",
        ] {
            assert!(consult.contains(gate), "consult gate lost: {gate}");
        }
    }

    /// 1:1 pairing: bind resolves the notification in the *target's*
    /// root (Notification+READ, live), enforces gen-exact cardinality
    /// in both directions, refuses on a live `blocked_on`/`dying`;
    /// unbind tears both halves; delete + notification-destroy sweep
    /// gen-exactly; suspend preserves (the pairing survives the
    /// cancel arm).
    #[test]
    fn rev_ipc4_pairing_cardinality_and_teardown() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        let arm = hunk(&m, "SYS_TCB_BIND_NOTIFICATION=>{", "SYS_TCB_SUSPEND=>{");
        for gate in ["blocked_on.is_some()", "resolve_bound_notification"] {
            assert!(arm.contains(gate), "bind arm lost gate: {gate}");
        }
        let space = flat(&read_anchor(SPACE));
        for anchor in [
            "fnbind_notification_to_tcb(",
            "fnunbind_notification_of_tcb(",
            "fnclear_bound_notification_for_thread(",
            "fnclear_bound_pairing_of_notification(",
            "fnresolve_bound_notification(",
            "\"notificationisalreadyboundtoanotherTCB\"",
            "\"boundnotificationrequiresREAD\"",
        ] {
            assert!(space.contains(anchor), "space.rs anchor lost: {anchor}");
        }
        let sched = flat(&read_anchor(SCHED));
        let delete_at = sched.find("fndelete_thread(").expect("delete_thread gone");
        assert!(
            sched[delete_at..(delete_at + 22000).min(sched.len())]
                .contains("clear_bound_notification_for_thread"),
            "delete_thread lost its bound-notification sweep"
        );
    }

    /// RECV-entry consume: `consume_bound_notification_word` is
    /// generation-exact (`slot_matches_handle` — a recycled slot's
    /// word never feeds a stale pairing) and never delivers a phantom
    /// (`take_word` returns `None` at 0); the entry leg runs before
    /// the endpoint window consult under the same hold and returns
    /// the signal-class output without enqueueing.
    #[test]
    fn rev_ipc4_recv_entry_consume_gen_exact_no_phantom() {
        let space = flat(&read_anchor(SPACE));
        let consume = hunk(&space, "fnconsume_bound_notification_word(", "");
        assert!(consume.contains("slot_matches_handle"));
        assert!(consume.contains("take_word()"));
        let n = flat(&read_anchor(NOTIF));
        let take = hunk(&n, "fntake_word(", "");
        assert!(
            take.contains("self.word==0") && take.contains("None"),
            "take_word must not emit a phantom zero word"
        );
        let m = flat(&read_anchor(SYSCALL_MOD));
        let recv = hunk(&m, "SYS_RECV=>{", "SYS_NBSEND=>{");
        let consume_at = recv
            .find("consume_bound_notification_word")
            .expect("entry consume gone");
        let window_at = recv
            .find("ipc_endpoint_recv_window_checked")
            .expect("window consult gone");
        assert!(
            consume_at < window_at,
            "the bound-word consume must precede the endpoint consult"
        );
        let helpers = flat(&read_anchor(HELPERS));
        let w = hunk(&helpers, "fnwrite_notification_output_buffered_or(", "");
        for anchor in [
            "u64::MAX",   // sender_tid sentinel — the discriminator
            "length:1",   // exactly one word
            "badge:word", // out_badge carries the signal word
            "extra_caps_count:0",
        ] {
            assert!(w.contains(anchor), "signal-class output lost: {anchor}");
        }
    }

    /// Decision-A collateral: the unbadged cap stays valid for
    /// wait/mint/bind — none of those paths gained a badge gate; and
    /// the IRQ badge really is the bind-time value (`entry.badge`),
    /// with `SYS_IRQ_CONTROL` refusing badge 0 (space.rs:4457).
    #[test]
    fn rev_ipc4_unbadged_cap_no_collateral_and_irq_badge_source() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        let wait = hunk(&m, "SYS_WAIT=>{", "SYS_TCB_SET_FAULT_HANDLER=>{");
        assert!(
            !wait.contains("badge==0") && !wait.contains("SYS_ERR_NOTIFICATION_UNBADGED"),
            "SYS_WAIT gained a badge refusal — collateral on the \
             unbadged cap (decision A rule 2)"
        );
        let mint = hunk(&m, "SYS_CNODE_MINT=>{", "SYS_CNODE_MOVE=>{");
        assert!(
            !mint.contains("SYS_ERR_NOTIFICATION_UNBADGED"),
            "CNODE_MINT gained an unbadged refusal — mint with badge 0 \
             must stay legal (decision A rule 3)"
        );
        let abi = flat(&read_anchor(KERNEL_ABI));
        let drain = hunk(&abi, "fndrain_pending_irq_deliveries(", "");
        assert!(
            drain.contains("entry.badge"),
            "the IRQ path must OR the badge recorded at bind"
        );
        let space = flat(&read_anchor(SPACE));
        assert!(
            space.contains("IrqControlError::Badge"),
            "SYS_IRQ_CONTROL lost its badge==0 refusal"
        );
    }

    /// The notified mark's consume discipline: `take_ipc_notified`
    /// returns `notification_bits` once and clears both; every error
    /// consume clears the pair too (≥4 sites); the cancel consume
    /// treats an armed flag as commit evidence.
    #[test]
    fn rev_ipc4_notified_mark_consume_discipline() {
        let sched = flat(&read_anchor(SCHED));
        let take = hunk(&sched, "fntake_ipc_notified(", "");
        assert!(take.contains("ipc_notified=false"));
        assert!(take.contains("notification_bits=0"));
        let clears = sched.matches("tcb.ipc_notified=false").count()
            + sched.matches("entry.tcb.ipc_notified=false").count()
            + sched.matches("t.ipc_notified=false").count();
        assert!(
            clears >= 4,
            "the ipc_notified consume clears lost sites: {clears}"
        );
        let cancel = hunk(&sched, "fntake_ipc_wait_cancelled(", "");
        assert!(
            cancel.contains("ipc_notified"),
            "the cancel consume lost its notified commit-evidence"
        );
    }

    /// Model + loom: the new states, actions, events, I9 symmetry
    /// check, and both fase-4 loom legs exist — coverage of
    /// signal-vs-pop, signal-vs-timeout and unbind-vs-signal.
    #[test]
    fn rev_ipc4_model_states_i9_and_loom_legs() {
        let model = flat(&read_anchor(MODEL));
        for anchor in [
            "bound_notif",
            "bound_tcb",
            "notified",
            "BindNotif",
            "UnbindNotif",
            "BoundSignal",
            "SignalRefused",
            "ConsumeBoundWord",
            "badge",
        ] {
            assert!(model.contains(anchor), "model anchor lost: {anchor}");
        }
        let explore = flat(&read_anchor(EXPLORE));
        for anchor in [
            "I9broken-bound-pairing",
            "I9dangling-bound-notif",
            "I9notified-without-word",
        ] {
            assert!(explore.contains(anchor), "I9 check lost: {anchor}");
        }
        let loom = read_anchor(LOOM);
        for anchor in [
            "loom_bound_signal_vs_queue_interleavings_hold",
            "loom_unbind_never_leaves_a_delivery_to_nowhere",
        ] {
            assert!(loom.contains(anchor), "loom leg lost: {anchor}");
        }
    }

    /// Bookkeeping: the lane's own artifacts land (21-test pin,
    /// sidecar, contract/freeze/ADR anchors), this review's artifacts
    /// exist, the TRACK-U row count and END position are right, and
    /// the lib.rs admits sit sorted with the END decl.
    #[test]
    fn rev_ipc4_bookkeeping_and_census() {
        let pin = read_anchor(LANEPIN);
        let tests = pin.matches("#[test]").count();
        assert_eq!(tests, 21, "r_ipc_fase4 test-count drifted");
        let lane_sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            lane_sidecar.contains("r_ipc_fase4 module: 21 passed"),
            "lane sidecar lost its verbatim module tail"
        );
        for needle in ["SYS_TCB_BIND_NOTIFICATION", "SYS_ERR_NOTIFICATION_UNBADGED"] {
            let contract = read_anchor(CONTRACT);
            assert!(contract.contains(needle), "contract lost {needle}");
            let freeze = read_anchor(FREEZE);
            assert!(freeze.contains(needle), "freeze lost {needle}");
            let manifest = read_anchor(MANIFEST);
            assert!(manifest.contains(needle), "manifest lost {needle}");
        }
        let libveridian = flat(&read_anchor(LIBVERIDIAN));
        assert!(libveridian.contains("pubfnsignal(notification_cptr:u64)"));
        assert!(libveridian.contains("fntcb_bind_notification("));
        assert!(
            !libveridian.contains("pubfnsignal(notification_cptr:u64,bits"),
            "the two-arg signal shape survives in libveridian"
        );

        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 564 -> 573 at fused tip */ /* Re-aim (rev-ipc-fase4): +1 this review's END row */
            "TRACK-U `| ` census drifted"
         /* heal (w25-heal-derived, r_rev_ipc_fase4::rev_ipc4_bookkeeping_and_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U row");
        assert!(
            last_row.starts_with("| ipc-fase4-rev |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_rev_ipc_fase4\""),
            "MODS missing the review mod admit"
        );
        assert!(
            lib.contains("\"| ipc-fase4-rev |\""),
            "ROWS missing the review ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap()
            .trim_start();
        assert!(
            last_mod == "pub mod r_rev_ipc_fase4;" || successor_admits(last_mod),
            "own decl not at lib.rs END: {last_mod}"
        );
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc absent");
        assert!(anchor_path(SIDECAR).exists(), "review sidecar absent");
    }
}
