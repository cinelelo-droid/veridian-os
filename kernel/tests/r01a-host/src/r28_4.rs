//! Phase 28.4 (p28/d-tcg) — the domain↔domain milestone surfaced two
//! IPC-liveness defects that the pre-28.4 scaffolding had hidden: the
//! mailbox transport never put a *serving* thread on an endpoint reply
//! chain while it made nested calls of its own.
//!
//! Defect 1 — dual-role `reply_thread` clobber. One TCB field carried
//! both "the client I owe a reply" (installed on delivery, consumed by
//! SYS_REPLY_RECV's reply leg) and "the server I reply-wait on" (the
//! 10.1 caller-side link T4c.3 revalidates). vfs's serve loop is the
//! first nested server: its blk-door calls rewrote the owed binding
//! mid-request, so the READ reply validated against the blk provider —
//! `reply target 7 not waiting for server` — and the kernel re-stored
//! the dead binding on every retry, permanently wedging the door.
//! Split: `reply_owed` is the receiver-side obligation; `reply_thread`
//! keeps the caller-side wait link. A dead reply target drops the owed
//! binding instead of re-binding it.
//!
//! Defect 2 — stale TimerEvent poisoning. `arm_ipc_timeout` pushes an
//! event per armed wait; a call that completes early leaves the event
//! queued, and the drain fired it against whichever IPC block the
//! thread sat in later — an armed-binge READ left vfs's unarmed
//! reply_recv killed by leftover events (`SYS_ERR_IPC_TIMEOUT`
//! churning the serve loop as `op=fffffffffffffffe`). The drain now
//! fires only when the thread's recorded `ipc_deadline` equals the
//! event's deadline — a consumed/cleared wait can never match.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TCB: &str = "kernel/src/sched/tcb.rs";
    const SCHEDULER: &str = "kernel/src/sched/scheduler.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice the FLATTENED source from `start_marker` to `end_marker`.
    /// Panics when either is absent — a moved anchor is a pin failure,
    /// never a silent pass.
    fn flat_between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let f = flat(src);
        let start = f
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} not found"));
        let rest = &f[start..];
        let end = rest
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
        rest[..end].to_string()
    }

    /// Assert every token appears in `body` in order.
    fn assert_in_order(body: &str, order: &[&str]) {
        let mut pos = 0usize;
        for token in order {
            let found = body[pos..]
                .find(token)
                .unwrap_or_else(|| panic!("token {token} missing/out of order"));
            pos += found + token.len();
        }
    }

    /// The TCB carries the two links as independent fields.
    #[test]
    fn tcb_has_split_reply_links() {
        let src = flat(&read_anchor(TCB));
        let tcb = flat_between(&src, "pubstructTcb{", "//C2priorityinheritance");
        assert_in_order(
            &tcb,
            &["pubreply_thread:Option<usize>,", "pubreply_owed:Option<usize>,"],
        );
    }

    /// The reply leg consumes the OWED binding — never the caller-side
    /// wait link — in both the slowpath and the arch fastpath.
    #[test]
    fn reply_leg_consumes_reply_owed() {
        let syscall = flat(&read_anchor(SYSCALL));
        assert!(
            syscall.contains("tcb.reply_owed.take()"),
            "SYS_REPLY_RECV must take reply_owed"
        );
        assert!(
            !syscall.contains("tcb.reply_thread.take()"),
            "the reply leg must not consume the caller-side wait link"
        );
        let fastpath = flat(&read_anchor(FASTPATH));
        assert!(
            fastpath.contains("current_entry.tcb.reply_owed.take()"),
            "fastpath reply leg must take reply_owed"
        );
        assert!(
            !fastpath.contains("current_entry.tcb.reply_thread.take()"),
            "fastpath must not consume the caller-side wait link"
        );
    }

    /// The chained-client commit — a queued SYS_CALL popped off the
    /// send queue inside a REPLY_RECV chain — must install the caller's
    /// `reply_thread` alongside the BlockedOnReceive transition: without
    /// it the server owes a reply the reply leg can never validate
    /// (`reply target N not waiting for server`), and the caller burns
    /// its deadline waiting on a reply that was dropped — the r28-4
    /// iter4 `svc-hello-deposit` failure.
    #[test]
    fn chained_commit_pairs_caller_link() {
        let syscall = flat(&read_anchor(SYSCALL));
        let chain = flat_between(
            &syscall,
            // Re-aim (ipc-fase1): the raw `ep.pop_send()` moved into the
            // window-checked wrapper `ipc_endpoint_pop_send_window_checked`
            // (refused senders are unlinked + stamped NO_RECV_SLOTS); the
            // commit span pinned here is unchanged.
            "space.ipc_endpoint_pop_send_window_checked(",
            "frame.rdx=next_msg.info.label;",
        );
        // The commit closure pairs the link inside the is_syscall arm.
        assert!(
            chain.contains("tcb.reply_thread=Some(server_idx);"),
            "the chained-client commit must pair the caller-side reply link"
        );
    }

    /// Every receiver-side install names the caller — `Some(sender_idx)`
    /// on the receiver/deliverer — through `reply_owed`, while the
    /// caller-side pairings (the thread that blocked for the reply)
    /// keep `reply_thread`. The split is what lets a serving thread
    /// nest its own SYS_CALLs without losing the owed reply.
    #[test]
    fn owed_installs_are_receiver_side() {
        let syscall = flat(&read_anchor(SYSCALL));
        // Deliver-side installs (receiver owes the caller): four paths
        // use the shared gate and one inline replica carries the same
        // generation-stamped debt protocol.
        let inline_installs = syscall.matches("tcb.reply_owed=Some(sender_idx)").count();
        let gated_installs = syscall
            .matches("gate_reply_owed(tcb,sender_idx,sender.generation)")
            .count()
            + syscall.matches("gate_reply_owed(tcb,sender_idx,sender_gen)").count();
        assert_eq!(inline_installs, 1, "one inline receiver-side debt path");
        assert_eq!(gated_installs, 4, "all other sender debts use the shared gate");
        assert_eq!(
            inline_installs + gated_installs,
            5,
            "all receiver-side reply debt paths remain accounted for"
        );
        assert!(
            syscall.contains(
                "tcb.reply_owed=Some(sender_idx);tcb.reply_owed_gen=sender.generation;"
            ),
            "the inline receiver-side debt stamps the caller generation"
        );
        let debt_gate = flat_between(
            &syscall,
            "fngate_reply_owed(",
            "///Thepost-holdhalfoftheF-IT-2gate",
        );
        assert!(
            debt_gate.contains("tcb.reply_owed=Some(client_idx);tcb.reply_owed_gen=client_gen;"),
            "the shared gate stamps fresh receiver-side debts"
        );
        assert!(
            debt_gate.contains(
                "tcb.reply_owed.replace(client_idx);letprev_gen=tcb.reply_owed_gen;tcb.reply_owed_gen=client_gen;"
            ),
            "the shared gate refreshes generation when replacing a debt"
        );
        // 28.8 (28-rev F-1): the three pending-consume installs collapsed
        // into the shared `pair_pending_call` gate — one install site,
        // three callers.
        assert_eq!(
            syscall.matches("tcb.reply_owed=Some(pending.sender_idx)").count(),
            1,
            "resumed-receiver reply links go through reply_owed inside pair_pending_call"
        );
        // Re-aim (a-ulib-corr): the chained-block wake is a fourth
        // pending-consume arm (F-ULIB-1-3) — it routes through the same
        // gate.
        assert_eq!(
            syscall.matches("pair_pending_call(&pending").count(),
            3 /* Re-aim (merge-corr-ipc-fase3) */,
            "all three pending-consume arms route through the shared gate"
        );
        // The dead-target path drops the binding — it must NOT re-store
        // a reply target that can never accept it.
        // Re-aim (ulib-r1-corr): the dead `tx_migrating` arm is
        // deleted outright — `BlockedOnReceive && is_migrating` cannot
        // hold (is_migrating sets only on Ready threads). The
        // end-anchor moves to the surviving `let tx_frame_addr`
        // revalidation that follows the drop path.
        // Re-aim (merge-corr-ipc-fase3): the dead-target arm routes
        // through the shared ReplyLeg machinery — the surviving
        // end-anchor is the `!tx_ok` discard that follows the drop.
        let no_wait = flat_between(
            &syscall,
            "replytarget{}notwaitingforserver",
            "if!tx_ok{returndiscard(tx_idx);}",
        );
        assert!(
            !no_wait.contains("reply_owed=Some(tx_idx)"),
            "a dead reply target must drop the owed binding"
        );
        // ReplyLeg consumes the debt before preflight, so both commit
        // refusal branches restore it through the shared generation-aware
        // gate, which also resolves any displaced debt post-hold.
        let reply_leg = flat_between(&syscall, "fnreply_leg(", "//Phase25.9");
        assert_eq!(
            reply_leg.matches("gate_reply_owed(tcb,tx_idx,tx_gen)").count(),
            2,
            "both commit-refused paths restore the same generation-stamped debt"
        );
        assert_eq!(
            reply_leg
                .matches("resolve_displaced_reply_debt(server_idx,idx)")
                .count(),
            2,
            "both commit-refused paths resolve a displaced debt post-hold"
        );
        let window_refused = flat_between(
            &reply_leg,
            "Err(crate::cap::space::DepositCommitError::WindowRefused(err))=>{",
            "Err(err)=>{",
        );
        assert_in_order(
            &window_refused,
            &[
                "gate_reply_owed(tcb,tx_idx,tx_gen)",
                "resolve_displaced_reply_debt(server_idx,idx)",
                "ReplyLeg::Refuse(SYS_ERR_IPC_NO_RECV_SLOTS)",
            ],
        );
        let commit_refused = flat_between(&reply_leg, "Err(err)=>{", "ReplyLeg::Refuse(u64::MAX)");
        assert_in_order(
            &commit_refused,
            &[
                "gate_reply_owed(tcb,tx_idx,tx_gen)",
                "resolve_displaced_reply_debt(server_idx,idx)",
            ],
        );
        assert!(
            !reply_leg.contains("reply_owed=Some(tx_idx)"),
            "commit refusal must use the shared debt gate, not an unguarded restore"
        );
        // Caller-side pairings — the pending-sender resume pairs inside
        // `pair_pending_call` (receiver_idx is the resumed receiver), plus
        // the SYS_RECV Received-arm closure.
        assert_eq!(
            syscall.matches("tcb.reply_thread=Some(receiver_idx)").count(),
            3, /* Re-aim (ipc-fase2): +1 — NBRECV Received-arm closure joins the caller-side pair links */
            "caller-side pair links stay on reply_thread"
        );
        assert_eq!(
            syscall.matches("tcb.reply_thread=Some(server_idx)").count(),
            2, /* Re-aim (merge-corr-ipc-fase3): reply envelope consolidation merged a caller-link pairing */
            "reply_recv-side caller links stay on reply_thread"
        );
    }

    /// The fastpath's chained-delivery arm installs the OWED link on the
    /// server (it owes next_client a reply) and the WAIT link on the
    /// chained client — never the reverse.
    #[test]
    fn fastpath_chain_pairs_both_links() {
        let fastpath = flat(&read_anchor(FASTPATH));
        let tcb = flat(&read_anchor(TCB));
        // Re-aim (a-ipc-corr): the pairing trio now sits under the
        // `if next_is_call` leg — plain sends complete to Ready
        // instead (F-IPC-1-4) — so the window anchors on the gate.
        let chain = flat_between(
            &fastpath,
            "ifnext_is_call{",
            "ep.send_head()",
        );
        assert_in_order(
            &chain,
            &[
                "next_client_entry.tcb.state=ThreadState::BlockedOnReceive;",
                "current_entry.tcb.reply_owed=Some(next_client_idx);",
                "current_entry.tcb.reply_owed_gen=next_client_entry.tcb.generation;",
                "next_client_entry.tcb.set_reply_target(current_idx,current_entry.tcb.generation);",
            ],
        );
        let set_target = flat_between(
            &tcb,
            "pubfnset_reply_target(",
            "///Consumethereplytargetonlyifitstillnames",
        );
        assert_in_order(
            &set_target,
            &["self.reply_thread=Some(idx);", "self.reply_generation=generation;"],
        );
        let take_target = flat_between(&tcb, "pubfntake_reply_target(", "pubfnclear_reply_target(");
        assert!(
            take_target.contains(
                "self.reply_thread==Some(expected.index)&&self.reply_generation==expected.generation"
            ),
            "reply-target consumption must reject a reused target generation"
        );
    }

    /// `arm_ipc_timeout` stamps each push with the per-core monotone
    /// `next_wait_seq` and records it on the TCB — this is what makes
    /// two same-deadline events distinguishable.
    #[test]
    fn arm_stamps_wait_sequence() {
        let sched = flat(&read_anchor(SCHEDULER));
        let arm = flat_between(
            &sched,
            "pubfnarm_ipc_timeout(",
            "IPC_TIMEOUT_ARMEDidx={}deadline={}",
        );
        assert_in_order(
            &arm,
            &[
                "letwait_seq=q.next_wait_seq;",
                "q.next_wait_seq=q.next_wait_seq.wrapping_add(1);",
                "wait_seq,",
                "entry.tcb.ipc_deadline=deadline;",
                "entry.tcb.ipc_wait_seq=wait_seq;",
            ],
        );
    }

    /// The timeout-consume path clears the wait link but keeps the owed
    /// link — a server whose own nested call lapsed still owes its
    /// client the reply.
    #[test]
    fn timeout_consume_keeps_owed_binding() {
        let sched = flat(&read_anchor(SCHEDULER));
        let take = flat_between(
            &sched,
            "pubfntake_ipc_timeout()->bool",
            "///F-20-6:consume",
        );
        assert!(
            take.contains("entry.tcb.reply_thread=None;"),
            "timeout clears the wait link"
        );
        assert!(
            !take.contains("entry.tcb.reply_owed"),
            "timeout must not consume the owed binding"
        );
    }

    /// Death clears both links — a dead thread owes nothing and waits
    /// on nothing.
    #[test]
    fn death_clears_both_links() {
        let sched = flat(&read_anchor(SCHEDULER));
        assert!(
            sched.contains("entry.tcb.reply_thread=None;entry.tcb.reply_owed=None;"),
            "delete_thread clears reply_thread and reply_owed"
        );
    }

    /// The drain only fires the wait that armed the expired event:
    /// `ipc_deadline` is cleared on every resume and `ipc_wait_seq` is
    /// re-stamped on every arm, so a leftover event — even one sharing
    /// the live wait's deadline — can never name a live wait.
    #[test]
    fn drain_times_out_only_the_armed_deadline() {
        let sched = flat(&read_anchor(SCHEDULER));
        let drain = flat_between(
            &sched,
            "pub(crate)fndrain_expired_timer_events(",
            "///Yieldcurrenttimeslice.",
        );
        assert_in_order(
            &drain,
            &[
                "letevt_deadline=evt.deadline;",
                "letevt_wait_seq=evt.wait_seq;",
                "q.timer_queue.pop();",
                "ifentry.tcb.ipc_deadline==evt_deadline&&entry.tcb.ipc_wait_seq==evt_wait_seq",
                "is_ipc_timeout=true;",
                "entry.tcb.ipc_timed_out=true;",
                "entry.tcb.ipc_deadline=0;",
            ],
        );
    }
}
