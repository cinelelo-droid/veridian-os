//! Phase 28.8 (p28/h-corrective) — the 28-rev closeout pins.
//!
//! * **F-1 (major): pending-consume reply-binding is a deposit-time
//!   class.** `PendingIpc` records `is_call` + `sender_gen` at deposit
//!   (producers: SYS_SEND `is_call: false`, SYS_CALL `is_call: true`,
//!   fault-forward `is_call: false`); all three `take_pending_ipc`
//!   consume arms call the shared `pair_pending_call` — which re-pairs
//!   iff the recorded class says CALL and the state sanity gate holds
//!   (same generation AND already `BlockedOnReceive`-bound-to-receiver
//!   OR free of IPC-queue links while Running/Ready). A SYS_SEND
//!   producer re-blocked inside a foreign CALL can no longer be bound
//!   by its *live* frame; a died+reused slot fails the generation
//!   check. The producer's `syscall_frame` is never consulted on the
//!   consume path.
//! * **F-3: timeout saturation refuses loudly.** `arm_ipc_timeout`
//!   returns `bool`; a `timer_queue` push failure emits
//!   `IPC_TIMEOUT_REFUSED`, pre-marks `ipc_timed_out`, and every
//!   r15-armed block site takes the typed SYS_ERR_IPC_TIMEOUT path
//!   instead of an unbounded unobservable wait.
//! * **F-4: delivered identity is deposit-time.** `PendingIpc`
//!   carries `sender_tid`; pending arms deliver `pending.sender_tid`
//!   (infallible — no post-commit slot read), and the Received arms
//!   capture `tcb.tid` inside the commit hold. The `thread_tid`
//!   post-commit helper is gone — the TOCTOU shape no longer exists.
//! * **F-5/F-6/F-7/F-8: documented.** DIAGNOSIS.md names the
//!   check-then-link TOCTOU + the closed guard→link window fix sketch;
//!   the blk door comment documents single-opener + ride-along ops;
//!   `domain_read_range` documents sentinel aliasing as a
//!   wire-protocol restriction; the SYS_TCB_DELETE hook names the
//!   non-atomic scan→destroy residual.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    /// Slice from `sig`'s occurrence to the next item boundary — the
    /// smallest superset of one function's body. (Helper duplicated
    /// from r28_7 — pin files stay self-contained.)
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("missing `{sig}`"));
        let rest = &src[start..];
        let mut end = rest.len();
        for marker in [
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\n    fn ",
            "\n    pub fn ",
            "\n    pub(crate) fn ",
            "\nimpl ",
            "\nmod ",
        ] {
            if let Some(i) = rest[1..].find(marker) {
                end = end.min(i + 1);
            }
        }
        &rest[..end]
    }

    /// F-1 leg 1: `PendingIpc` carries the deposit-time class and
    /// identity — `is_call`, `sender_tid`, `sender_gen`.
    #[test]
    fn f1_pending_ipc_records_deposit_class_and_identity() {
        let tcb = read_anchor("kernel/src/sched/tcb.rs");
        let body = fn_body(&tcb, "pub struct PendingIpc {");
        for needle in [
            "pub sender_idx: usize",
            "pub is_call: bool",
            "pub sender_tid: u64",
            "pub sender_gen: u64",
        ] {
            assert!(body.contains(needle), "PendingIpc missing {needle}");
        }
    }

    /// The whole match arm starting at `arm_sig` — from `SYS_X => {` to
    /// the next same-indent `SYS_` arm or the dispatcher's closing
    /// braces. Char-boundary safe.
    fn match_arm<'a>(src: &'a str, arm_sig: &str) -> &'a str {
        let start = src.find(arm_sig).unwrap_or_else(|| panic!("missing `{arm_sig}`"));
        let rest = &src[start..];
        let end = rest[1..]
            .find("\n        SYS_")
            .or_else(|| rest[1..].find("\n        _ =>"))
            .map(|i| i + 1)
            .unwrap_or(rest.len());
        &rest[..end]
    }

    /// F-1 leg 2: every producer stamps the class where the sender's
    /// intent is known — SYS_SEND=false, SYS_CALL=true, fault-forward=false.
    #[test]
    fn f1_every_producer_records_its_class() {
        let syscalls = read_anchor("kernel/src/syscall/mod.rs");

        // SYS_SEND arm: send carries no reply capability.
        let send_body = match_arm(&syscalls, "SYS_SEND => {");
        assert!(
            send_body.contains("is_call: false"),
            "SYS_SEND deposit must record is_call: false"
        );

        // SYS_CALL arm: call carries reply capability.
        let call_body = match_arm(&syscalls, "SYS_CALL => {");
        assert!(
            call_body.contains("is_call: true"),
            "SYS_CALL deposit must record is_call: true"
        );
        // The class is recorded at deposit — both producers read
        // sender_tid/sender_gen before the commit hold.
        for needle in ["sender_tid", "sender_gen"] {
            assert!(
                send_body.contains(needle) && call_body.contains(needle),
                "producers must capture {needle} at deposit"
            );
        }
        // Exactly one `is_call: true` site in the whole dispatcher —
        // the SYS_CALL producer.
        assert_eq!(
            syscalls.matches("is_call: true").count(),
            1,
            "only the SYS_CALL producer may stamp call class"
        );

        // Fault-forward is send-class: fault replies resolve through
        // `fault_reply_thread`, not the IPC reply binding.
        let interrupts = read_anchor("kernel/src/arch/x86_64/interrupts.rs");
        let fwd = interrupts
            .find("PendingIpc {")
            .map(|i| {
                let mut e = (i + 800).min(interrupts.len());
                while !interrupts.is_char_boundary(e) {
                    e -= 1;
                }
                &interrupts[i..e]
            })
            .expect("fault-forward deposits a PendingIpc");
        assert!(
            fwd.contains("is_call: false"),
            "fault-forward pending must be send-class"
        );
    }

    /// F-1 leg 3: all three consume arms pair through the shared gate;
    /// no arm reads the producer's live frame to decide the binding.
    #[test]
    fn f1_consume_arms_pair_on_deposit_class_not_live_frame() {
        let syscalls = read_anchor("kernel/src/syscall/mod.rs");

        // The shared gate exists and carries the full disposition:
        // class check, generation check, bound-here-or-unqueued gate.
        // `pair_pending_call` is nested inside `dispatch` at 4-space
        // indent — its body ends at the first 4-space `}`.
        let gate_start = syscalls
            .find("fn pair_pending_call(")
            .expect("pair_pending_call exists");
        let gate = {
            let rest = &syscalls[gate_start..];
            let end = rest
                .find("\n    }\n")
                .map(|i| i + 1)
                .expect("pair_pending_call closes at 4-space indent");
            &rest[..end]
        };
        for needle in [
            "!pending.is_call",
            "tcb.generation != pending.sender_gen",
            "ThreadState::BlockedOnReceive",
            "reply_thread == Some(receiver_idx)",
            "prev_blocked.is_none()",
            "next_blocked.is_none()",
            "tcb.reply_thread = Some(receiver_idx)",
            "reply_owed = Some(pending.sender_idx)",
        ] {
            assert!(gate.contains(needle), "pair_pending_call missing {needle}");
        }
        // The gate must not consult the producer's syscall frame.
        assert!(
            !gate.contains("syscall_frame"),
            "the pair gate must never read the producer's live frame"
        );

        // Re-aim (a-ulib-corr): the chained-block wake consumes the
        // pending install too (F-ULIB-1-3) — four consume sites, each
        // routing through the gate and containing no live-frame
        // SYS_CALL read of its own.
        let arms: Vec<_> = syscalls.match_indices("take_pending_ipc()").collect();
        assert_eq!(
            arms.len(),
            3, /* Re-aim (merge-corr-ipc-fase3): reply envelope consolidation merged two pending-consume arms */
            "28-rev F-1 + F-ULIB-1-3 pending-consume arm census drifted"
        );
        for (i, (pos, _)) in arms.iter().enumerate() {
            let mut wend = (*pos + 3_500).min(syscalls.len());
            while !syscalls.is_char_boundary(wend) {
                wend -= 1;
            }
            let window = &syscalls[*pos..wend];
            assert!(
                window.contains("pair_pending_call(&pending"),
                "pending-consume arm {i} must route through pair_pending_call"
            );
            assert!(
                !window.contains("SYS_CALL"),
                "pending-consume arm {i} must not read the live frame for SYS_CALL"
            );
        }
        // No leftover live-frame-based pairing: the dispatcher's
        // `f.rax == SYS_CALL` reads belong only to Received-arm commit
        // closures (queue-linked BlockedOnSend senders — the frame is
        // frozen while blocked), never to pending arms.
        let in_pending = arms
            .iter()
            .map(|(pos, _)| {
                let mut wend = (*pos + 3_500).min(syscalls.len());
                while !syscalls.is_char_boundary(wend) {
                    wend -= 1;
                }
                &syscalls[*pos..wend]
            })
            .filter(|w| w.contains("== SYS_CALL"))
            .count();
        assert_eq!(
            in_pending, 0,
            "no pending arm may read frame.rax for the SYS_CALL class"
        );
    }

    /// F-3: a full timer queue refuses loudly — marker + typed error
    /// path, never an unbounded unobservable block. Saturation first
    /// evicts stale occupants (delivery-resolved leftovers that can
    /// never fire) so REFUSED means genuinely-live armed waits.
    #[test]
    fn f3_arm_ipc_timeout_refusal_is_loud_and_typed() {
        let sched = read_anchor("kernel/src/sched/scheduler.rs");
        let arm = fn_body(&sched, "pub fn arm_ipc_timeout(");
        for needle in [
            "-> bool",
            "IPC_TIMEOUT_REFUSED",
            "ipc_timed_out = true",
            "push_timer_event",
        ] {
            assert!(arm.contains(needle), "arm_ipc_timeout missing {needle}");
        }

        // Stale-occupant reclamation: the sole enqueue path evicts
        // events that can never fire (deadline+wait_seq no longer stamp
        // an IPC-blocked thread) before reporting the queue full.
        let push = fn_body(&sched, "pub(crate) fn push_timer_event(");
        assert!(
            push.contains("evict_stale_timer_events"),
            "push_timer_event must evict stale occupants on a failed push"
        );
        let evict = fn_body(&sched, "fn evict_stale_timer_events(");
        assert!(
            evict.contains("timer_event_live"),
            "eviction must keep only live armed events"
        );
        let live = fn_body(&sched, "fn timer_event_live(");
        for needle in [
            "ThreadState::BlockedOnSend",
            "ThreadState::BlockedOnReceive",
            "ipc_deadline == evt.deadline",
            "ipc_wait_seq == evt.wait_seq",
        ] {
            assert!(live.contains(needle), "timer_event_live missing {needle}");
        }

        let syscalls = read_anchor("kernel/src/syscall/mod.rs");
        let from_frame = fn_body(&syscalls, "fn arm_ipc_timeout_from_frame(");
        assert!(
            from_frame.contains("-> bool"),
            "the frame helper must propagate the refusal"
        );
        // Every r15-armed block site guards the block — the bare
        // `arm_ipc_timeout_from_frame(frame);` statement form is gone.
        assert_eq!(
            syscalls.matches("arm_ipc_timeout_from_frame(frame);").count(),
            0,
            "no block site may arm-then-block unconditionally"
        );
        assert!(
            syscalls.matches("if !arm_ipc_timeout_from_frame(frame, syscall_num) { ipc_timed_out(); return SYS_ERR_IPC_TIMEOUT; }").count()
                >= 10,
            "every blocking IPC site must take the refused-arm typed path"
        );
    }

    /// F-4: delivered sender identity is the deposit-time tid —
    /// pending arms read `pending.sender_tid` (infallible); Received
    /// arms capture `tcb.tid` inside the commit hold.
    #[test]
    fn f4_delivered_identity_is_deposit_time() {
        let syscalls = read_anchor("kernel/src/syscall/mod.rs");

        // Re-aim (a-ulib-corr): the chained-block wake + Site-A
        // pending arms deliver the deposit-time field too — four
        // tid-delivering pending arms now (F-ULIB-1-2/-1-3).
        assert_eq!(
            syscalls.matches("let sender_tid = pending.sender_tid;").count(),
            3, /* Re-aim (merge-corr-ipc-fase3): pending arms consolidated */
            "pending arms must deliver pending.sender_tid (deposit-time, infallible)"
        );

        // Re-aim (a-ulib-corr): Site-A's Received arm captures the tid
        // inside the commit closure too — three Received arms now
        // (F-ULIB-1-2), the same hold that revalidates
        // generation+state.
        assert_eq!(
            syscalls.matches("sender_tid = tcb.tid;").count(),
            3 /* Re-aim (merge-corr-ipc-fase3) */,
            "Received arms must capture tcb.tid inside ipc_deposit_and_commit"
        );

        // The post-commit lookup helper is deleted — the TOCTOU shape
        // (read a slot's live tid after the commit) no longer exists.
        let helpers = read_anchor("kernel/src/syscall/helpers.rs");
        assert!(
            !helpers.contains("fn thread_tid("),
            "thread_tid post-commit helper must be gone (F-4)"
        );
    }

    /// F-5: the r28-6 deferral (a) is corrected to the check-then-link
    /// TOCTOU with a fix sketch that closes the guard→link window.
    #[test]
    fn f5_diagnosis_names_check_then_link_window() {
        let diag = read_anchor("kernel/logs/r28-6/DIAGNOSIS.md");
        for needle in [
            "check-then-link TOCTOU",
            "guard→link window",
            "endpoint.rs:79–89",
            "back-reference alone is insufficient",
        ] {
            assert!(diag.contains(needle), "r28-6 DIAGNOSIS missing {needle}");
        }
    }

    /// F-6: the blk door documents single-opener + ride-along ops at
    /// the door loop.
    #[test]
    fn f6_blk_door_documents_single_opener_ride_along() {
        let vblk = read_anchor("crates/virtio-blk-driver/src/main.rs");
        assert!(
            vblk.contains("single-*opener*"),
            "door loop must name the single-opener contract"
        );
        assert!(
            vblk.contains("ride-along"),
            "door loop must name ride-along ops (door_probe)"
        );
    }

    /// F-7: the NEXT-stream sentinel aliasing is documented as a
    /// wire-protocol restriction at the check + in the r28-8 note.
    #[test]
    fn f7_vfs_stream_sentinel_documented_as_wire_restriction() {
        let vfs = read_anchor("vfs_server/src/main.rs");
        let body = fn_body(&vfs, "fn domain_read_range(");
        for needle in [
            // re-aimed post-a-d3-corr: the lapse set is the kernel's
            // whole error band, not {MAX, MAX-1}.
            // Re-aim (a-shared-corr): the floor is `is_lapse_word`'s
            // LAPSE_BAND_FLOOR (F-SHARED-1-1).
            "w == D3_OP_DONE || w == D3_OP_ERR || is_lapse_word(w)",
            "wire-protocol restriction",
            "unrepresentable",
        ] {
            assert!(body.contains(needle), "domain_read_range missing {needle}");
        }
        let note = read_anchor("kernel/logs/r28-8/DIAGNOSIS.md");
        for needle in ["F-7", "sentinel", "aliases payload"] {
            assert!(note.contains(needle), "r28-8 DIAGNOSIS missing {needle}");
        }
    }

    /// F-8: the SYS_TCB_DELETE hook names the non-atomic
    /// scan→destroy residual.
    #[test]
    fn f8_tcb_delete_hook_names_nonatomic_residual() {
        let syscalls = read_anchor("kernel/src/syscall/mod.rs");
        let arm_start = syscalls
            .find("SYS_TCB_DELETE => {")
            .expect("SYS_TCB_DELETE arm exists");
        let mut arm_end = (arm_start + 9_000).min(syscalls.len());
        while !syscalls.is_char_boundary(arm_end) {
            arm_end -= 1;
        }
        let arm = &syscalls[arm_start..arm_end];
        assert!(
            arm.contains("NOT atomic"),
            "delete arm must name the non-atomic scan→destroy residual (F-8)"
        );
    }
}
