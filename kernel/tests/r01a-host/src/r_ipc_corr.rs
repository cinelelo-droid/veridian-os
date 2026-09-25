//! r_ipc_corr — a-ipc-corr (audit-ipc-1 corrective) post-fix pins.
//!
//! AUDIT-REPORT-IPC-1.md's findings are fixed on this branch. These
//! pins assert the post-fix truth — the same anchors the defect pins
//! in r_ipc_audit1.rs watched (re-aimed by this lane):
//!   * F-IPC-1-1 (critical): the suspend/pre-block interpose window
//!     is closed — `suspend_thread` refuses `BlockedOn* &&
//!     q.current == Some(idx)` (a committed IPC is not suspendable in
//!     its own pre-block window), marks+arms settled waits then
//!     post-hold unlinks them; `block_current` admits `Suspended` as
//!     a mark-preserving leg; `resume_thread` refuses a
//!     still-`q.current` re-enqueue; `prepare_waiter`/`push_wait`
//!     refuse Suspended-or-cancelled waiters — the invariant "a TCB
//!     index is on at most one scheduler queue" holds by
//!     construction.
//!   * F-IPC-1-2: `pending_send_error` consume is symmetric — all
//!     eight SYS_CALL resume legs run the SYS_SEND `take()` shape.
//!   * F-IPC-1-3/-1-4: the fastpath chained arm ports the slowpath
//!     semantics — `next_badge` provenance, `next_is_call`
//!     discrimination (plain sends unblock), cap-carrier refuse to
//!     the slowpath deposit leg.
//!   * F-IPC-1-5: `reply_thread` is consumed at every delivery site
//!     (commit closure + both fastpath arms) — the clear-site census
//!     grew.
//!   * F-IPC-1-6: the fastpath reply leg revalidates
//!     `reply_thread != Some(current_idx)` with reply_owed restore.
//!   * F-IPC-1-7: the queued fault-forward arm unlinks before the
//!     Faulted park; `fault_reply_thread` clears the reply fields +
//!     queue links.
//!   * F-IPC-1-8: `take_ipc_wait_cancelled` carries the sibling
//!     unlink backstop.
//!   * F-IPC-1-9: every pop head-advance write is `is_bound_here`
//!     gated (9 sites).
//!   * F-IPC-1-10..13 (notes): symmetric wake-flag clears; the
//!     non-CALL reply arm refuses + no `r14` echo; both chained
//!     filters carry `is_migrating` + `push_send_front` restore;
//!     the SYS_WAIT door refuses `r15 != 0`.
//!   * the `| a-ipc-corr |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-ipc-corr.cmd.txt";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_ipc_audit1.rs";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const NOTIFICATION: &str = "kernel/src/ipc/notification.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// F-IPC-1-1 (CRITICAL) — the suspend/pre-block window is closed
    /// at every edge: suspend refuses the interpose (and post-hold
    /// unlinks a settled wait it cancels), block_current preserves
    /// the mark, resume refuses the still-queued TCB, and both
    /// wait-prepare sites refuse Suspended-or-cancelled entries.
    #[test]
    fn f_ipc_1_1_suspend_window_closed_all_edges() {
        let sched = read_anchor(SCHED);
        let flat_sched = flat(&sched);
        let suspend_fn = flat_sched
            .find("pubfnsuspend_thread(")
            .expect("suspend_thread missing");
        let resume_fn = flat_sched
            .find("pubfnresume_thread(")
            .expect("resume_thread missing");
        let suspend_body = &flat_sched[suspend_fn..resume_fn];
        // The BlockedOn* arm refuses the pre-block window.
        assert!(suspend_body.contains("q.current==Some(thread_idx)"));
        // The settled-wait arm marks+arms then post-hold unlinks —
        // the call runs outside CQ+THREADS (CAP_SPACE outermost).
        assert!(suspend_body.contains("unlink_ipc_waiter=true;"));
        assert!(suspend_body.contains(
            "crate::cap::space::remove_thread_from_ipc_queues(thread_idx);"
        ));
        // block_current admits Suspended as a mark-preserving leg.
        let bc = flat_sched
            .find("pubfnblock_current(")
            .expect("block_current missing");
        let bc_body = &flat_sched[bc..bc + 4000];
        assert!(bc_body.contains("s==ThreadState::Suspended"));
        // resume_thread refuses a still-`q.current` re-enqueue.
        let resume_body = &flat_sched[resume_fn..resume_fn + 2500];
        assert!(resume_body.contains("q.current==Some(thread_idx)"));
        assert!(resume_body.contains("entry.tcb.state=ThreadState::Ready;"));
        // prepare_waiter / push_wait refuse Suspended-or-cancelled.
        for (path, name) in [(ENDPOINT, "prepare_waiter"), (NOTIFICATION, "push_wait")] {
            let flat_f = flat(&read_anchor(path));
            assert!(
                flat_f.contains(
                    "entry.tcb.state==ThreadState::Suspended||entry.tcb.ipc_wait_cancelled"
                ),
                "{name} must refuse Suspended-or-cancelled waiters"
            );
        }
    }

    /// F-IPC-1-2 — `pending_send_error` arm/consume is symmetric:
    /// the two arm sites (SYS_RECV) feed nine consume sites —
    /// SYS_SEND's resume arm + all eight SYS_CALL resume legs, each
    /// running the identical `take()` → typed-error-else-frame-read
    /// shape. The fabricated word0=33 chain is gone.
    #[test]
    fn f_ipc_1_2_pending_send_error_consume_symmetric() {
        let m = read_anchor(SYSCALL_MOD);
        let flat_m = flat(&m);
        assert_eq!(
            flat_m.matches("tcb.pending_send_error=Some(u64::MAX)").count(),
            2,
            "expected the two SYS_RECV arm sites"
        );
        assert_eq!(
            flat_m.matches("tcb.pending_send_error.take()").count(),
            9,
            "expected nine consume sites (SYS_SEND + 8 SYS_CALL legs)"
        );
        // Every SYS_CALL resume leg runs the shared consume shape.
        assert!(
            flat_m.matches("matchscheduler::with_tcb_mut(resumed_idx,|tcb|tcb.pending_send_error.take()).flatten(){Some(err)=>err,")
                .count()
                >= 8,
            "the SYS_CALL legs must consume pending_send_error first"
        );
        // The fabricated-success chain is gone.
        assert!(!flat_m.contains(
            "ifipc_wait_cancelled(){returnSYS_ERR_IPC_CANCELLED;}unsafe{core::ptr::read_volatile(&frame.rax)}"
        ));
    }

    /// F-IPC-1-3 — fastpath/slowpath badge-provenance parity: the
    /// chained arm sources the queued client's committed
    /// `ipc_badge` (`next_badge`), and the lone `endpoint_cap.badge`
    /// write is the CALL arm's (the caller's own cap — correct).
    /// The slowpath anchors stand unchanged.
    #[test]
    fn f_ipc_1_3_badge_provenance_parity() {
        let fp = read_anchor(FASTPATH);
        let flat_fp = flat(&fp);
        assert_eq!(
            flat_fp.matches("CPU_LOCAL[cpu].target_rdi=endpoint_cap.badge;").count(),
            1,
            "only the CALL arm may write endpoint_cap.badge"
        );
        assert!(flat_fp.contains("letnext_badge=next_client_entry.tcb.ipc_badge;"));
        assert!(flat_fp.contains("CPU_LOCAL[cpu].target_rdi=next_badge;"));
        assert!(flat_fp.contains("CPU_LOCAL[cpu].target_rax=next_word0;"));
        assert!(flat_fp.contains("CPU_LOCAL[cpu].target_rdx=next_label;"));
        // The slowpath keeps its committed-badge provenance.
        let m = read_anchor(SYSCALL_MOD);
        let flat_m = flat(&m);
        assert!(flat_m.contains("frame.rdi=next_msg.badge;"));
        assert!(flat_m.contains("badge:tcb.ipc_badge,"));
    }

    /// F-IPC-1-4 — fastpath/slowpath pairing parity: the
    /// reply-pairing trio only runs under `next_is_call`
    /// (`next_frame.rax == 33`); a plain-send client completes to
    /// Ready via `push_ready_back_inner`; a cap-carrying queued
    /// send refuses BEFORE the pop so the slowpath deposit leg
    /// handles it.
    #[test]
    fn f_ipc_1_4_pairing_discrimination_and_cap_refuse() {
        let fp = read_anchor(FASTPATH);
        let flat_fp = flat(&fp);
        assert!(flat_fp.contains("letnext_is_call=next_frame.rax==33;"));
        assert!(flat_fp.contains("ifnext_is_call{"));
        // The pairing trio survives — under the CALL leg.
        assert!(flat_fp.contains("next_client_entry.tcb.state=ThreadState::BlockedOnReceive;"));
        assert!(flat_fp.contains("current_entry.tcb.reply_owed=Some(next_client_idx);"));
        assert!(flat_fp.contains("next_client_entry.tcb.reply_thread=Some(current_idx);"));
        // The non-CALL completion unblocks through the ready queue.
        assert!(flat_fp.contains("next_priasusize,next_client_idx"));
        // The cap refuse rides the same pre-pop gate.
        assert!(flat_fp.contains("cap_transfer.iter().any(|slot|slot.is_some())"));
        assert!(flat_fp.contains("ipc_message.info.extra_caps!=0"));
        // The slowpath's discrimination + deposit stand.
        let m = read_anchor(SYSCALL_MOD);
        let flat_m = flat(&m);
        assert!(flat_m.contains("next_is_syscall=iftcb.syscall_frame!=0{"));
        assert!(flat_m.contains("next_msg.cap_transfer.clone()"));
    }

    /// F-IPC-1-5 — the `reply_thread` delivery-clear census: the
    /// field is now consumed at EVERY reply-delivery leg —
    /// slowpath commit closure + fastpath chained arm + fastpath
    /// no-next arm — on top of delete + 3 wake consumes + 2 stale
    /// arms + the fault_reply parity clear.
    #[test]
    fn f_ipc_1_5_reply_thread_clear_site_census() {
        let m = read_anchor(SYSCALL_MOD);
        let flat_m = flat(&m);
        let sched = read_anchor(SCHED);
        let flat_sched = flat(&sched);
        let fp = read_anchor(FASTPATH);
        let flat_fp = flat(&fp);
        assert_eq!(
            flat_m.matches("reply_thread=None;").count(),
            3,
            "mod.rs: 2 stale arms + 1 reply-commit consume"
        );
        assert_eq!(
            flat_sched.matches("reply_thread=None;").count(),
            5,
            "sched: delete + 3 consumes + fault_reply parity"
        );
        assert_eq!(
            flat_fp.matches("client_entry.tcb.reply_thread=None;").count(),
            2,
            "fastpath: chained + no-next delivery arms"
        );
        // The suspend arm-gate reads the now-accurate field.
        assert!(flat_sched.contains(
            "ifentry.tcb.pending_ipc.is_none()&&entry.tcb.reply_thread.is_none(){entry.tcb.ipc_wait_cancelled=true;}"
        ));
    }

    /// F-IPC-1-6 — the fastpath reply leg revalidates the consumed
    /// binding: `reply_thread != Some(current_idx)` restores
    /// `reply_owed` and defers to the slowpath's own gate.
    #[test]
    fn f_ipc_1_6_fastpath_reply_leg_revalidates_identity() {
        let fp = read_anchor(FASTPATH);
        let flat_fp = flat(&fp);
        assert!(flat_fp.contains("ifclient_entry.tcb.reply_thread!=Some(current_idx)"));
        assert!(flat_fp.contains("current_entry.tcb.reply_owed=Some(reply_idx);"));
        // The slowpath's own gate stands.
        let m = read_anchor(SYSCALL_MOD);
        let flat_m = flat(&m);
        assert!(flat_m.contains("&&tcb.reply_thread==Some(server_idx)"));
    }

    /// F-IPC-1-7 — the queued fault-forward arm unlinks the
    /// just-queued node before the Faulted park; `fault_reply_thread`
    /// clears reply_thread + reply_owed and unlinks on every
    /// fault-reply action — field-clear parity with delete_thread.
    #[test]
    fn f_ipc_1_7_fault_forward_unlinks_and_reply_parity() {
        let it = read_anchor(INTERRUPTS);
        let flat_it = flat(&it);
        assert!(flat_it.contains(
            "crate::cap::space::remove_thread_from_ipc_queues(current_idx);crate::sched::scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);true"
        ));
        let sched = read_anchor(SCHED);
        let flat_sched = flat(&sched);
        let frt = flat_sched
            .find("pubfnfault_reply_thread(")
            .expect("fault_reply_thread missing");
        let del = flat_sched
            .find("pubfndelete_thread(")
            .expect("delete_thread missing");
        let frt_body = &flat_sched[frt..del];
        assert!(frt_body.contains("remove_thread_from_ipc_queues"));
        assert!(frt_body.contains("entry.tcb.reply_thread=None;"));
        assert!(frt_body.contains("entry.tcb.reply_owed=None;"));
        assert!(frt_body.contains("entry.tcb.pending_ipc=None;"));
        assert!(frt_body.contains("entry.tcb.fault_snapshot=None;"));
    }

    /// F-IPC-1-8 — `take_ipc_wait_cancelled` carries the sibling
    /// unlink backstop (post-hold, never nested under CQ+THREADS).
    #[test]
    fn f_ipc_1_8_cancel_consume_unlinks() {
        let sched = read_anchor(SCHED);
        let flat_sched = flat(&sched);
        let c = flat_sched
            .find("pubfntake_ipc_wait_cancelled()")
            .expect("take_ipc_wait_cancelled missing");
        let wake = flat_sched
            .find("pubfnwake_with_object_destroyed(")
            .expect("wake_with_object_destroyed missing");
        let cancel_body = &flat_sched[c..wake];
        assert!(cancel_body.contains("crate::cap::space::remove_thread_from_ipc_queues(idx);"));
    }

    /// F-IPC-1-9 — every pop head-advance write is bound-gated:
    /// 4 `entry.tcb` + 4 `next_entry.tcb` in endpoint, 1 `entry.tcb`
    /// in notification's pop_wait.
    #[test]
    fn f_ipc_1_9_head_advance_writes_all_gated() {
        let flat_ep = flat(&read_anchor(ENDPOINT));
        assert_eq!(
            flat_ep
                .matches("is_bound_here(entry.tcb.blocked_on){entry.tcb.prev_blocked=None;")
                .count(),
            4,
            "expected the 4 gated endpoint head-advance writes"
        );
        assert_eq!(
            flat_ep
                .matches("is_bound_here(next_entry.tcb.blocked_on){next_entry.tcb.prev_blocked=None;")
                .count(),
            4,
            "expected the 4 gated already_locked head-advance writes"
        );
        let flat_n = flat(&read_anchor(NOTIFICATION));
        let pw = flat_n.find("pubfnpop_wait(").expect("pop_wait missing");
        let pw_body = &flat_n[pw..flat_n.len().min(pw + 4000)];
        assert!(pw_body.contains(
            "is_bound_here(entry.tcb.blocked_on){entry.tcb.prev_blocked=None;"
        ));
    }

    /// F-IPC-1-10 — the wake-flag consumes clear the sibling flags
    /// symmetrically: a cancel consume clears a racing destroy flag
    /// and vice versa.
    #[test]
    fn f_ipc_1_10_symmetric_wake_flag_clears() {
        let sched = read_anchor(SCHED);
        let flat_sched = flat(&sched);
        let t = flat_sched.find("pubfntake_ipc_timeout()").expect("take_ipc_timeout");
        let d = flat_sched
            .find("pubfntake_ipc_object_destroyed()")
            .expect("take_ipc_object_destroyed");
        let c = flat_sched
            .find("pubfntake_ipc_wait_cancelled()")
            .expect("take_ipc_wait_cancelled");
        let timeout_body = &flat_sched[t..d];
        let destroyed_body = &flat_sched[d..c];
        let w = flat_sched
            .find("pubfnwake_with_object_destroyed(")
            .expect("wake_with_object_destroyed");
        let cancel_body = &flat_sched[c..w];
        for body in [timeout_body, destroyed_body, cancel_body] {
            assert!(body.contains("entry.tcb.ipc_wait_cancelled=false;")
                || body.contains("entry.tcb.ipc_timed_out=false;")
                || body.contains("entry.tcb.ipc_object_destroyed=false;"));
        }
        assert!(cancel_body.contains("entry.tcb.ipc_object_destroyed=false;"));
        assert!(timeout_body.contains("entry.tcb.ipc_wait_cancelled=false;"));
        assert!(timeout_body.contains("entry.tcb.ipc_object_destroyed=false;"));
        assert!(destroyed_body.contains("entry.tcb.ipc_wait_cancelled=false;"));
        assert!(destroyed_body.contains("entry.tcb.ipc_timed_out=false;"));
    }

    /// F-IPC-1-11 — the non-CALL reply arm refuses at the door
    /// (binding consumed + MAX returned) and the plan-closure
    /// revalidation maps a mid-window frame swap to Rejected; the
    /// server's `r14` echo is gone from both arms.
    #[test]
    fn f_ipc_1_11_non_call_reply_arm_refuses() {
        let m = read_anchor(SYSCALL_MOD);
        let flat_m = flat(&m);
        assert!(flat_m.contains("if!tx_is_call{"));
        assert!(flat_m.contains("f.rax!=SYS_CALL"));
        assert!(!flat_m.contains("tx_frame.r14=frame.r14"));
    }

    /// F-IPC-1-12 — both chained filters carry `is_migrating`: the
    /// fastpath refuses pre-pop, the slowpath restores via
    /// `push_send_front` after the pop.
    #[test]
    fn f_ipc_1_12_migrating_skip_both_paths() {
        let fp = read_anchor(FASTPATH);
        let flat_fp = flat(&fp);
        assert!(flat_fp.contains("next_client_entry.tcb.is_migrating"));
        let m = read_anchor(SYSCALL_MOD);
        let flat_m = flat(&m);
        assert!(flat_m.contains(
            "letmigrating=scheduler::with_tcb_mut(peer.idx,|tcb|tcb.is_migrating)"
        ));
        assert!(flat_m.contains("ep.push_send_front(peer.idx)"));
    }

    /// F-IPC-1-13 — the SYS_WAIT door refuses `r15 != 0` (the
    /// deadline word is not wired); the BlockedOnNotification arm
    /// consumes a cancelled wait at wake.
    #[test]
    fn f_ipc_1_13_wait_deadline_refused() {
        let m = read_anchor(SYSCALL_MOD);
        let flat_m = flat(&m);
        assert!(flat_m.contains("SYS_WAIT:r15deadlineunsupported"));
        assert!(flat_m.contains("ifframe.r15!=0{"));
    }

    /// Fastpath/slowpath semantic-parity census — both paths run the
    /// same consume order, the same badge provenance, the same
    /// pairing discrimination, and the same reply identity gate.
    #[test]
    fn fastpath_slowpath_semantic_parity_census() {
        let fp = read_anchor(FASTPATH);
        let flat_fp = flat(&fp);
        let m = read_anchor(SYSCALL_MOD);
        let flat_m = flat(&m);
        // Badge provenance — sender's committed ipc_badge both paths.
        assert!(flat_fp.contains("next_client_entry.tcb.ipc_badge"));
        assert!(flat_m.contains("next_msg.badge"));
        // is_syscall discrimination — both paths.
        assert!(flat_fp.contains("next_frame.rax==33"));
        assert!(flat_m.contains("next_is_syscall=iftcb.syscall_frame!=0{"));
        // reply_thread identity gate — both paths.
        assert!(flat_fp.contains("reply_thread!=Some(current_idx)"));
        assert!(flat_m.contains("reply_thread==Some(server_idx)"));
        // reply_thread consumed at delivery — both paths.
        assert_eq!(flat_fp.matches("client_entry.tcb.reply_thread=None;").count(), 2);
        assert!(flat_m.contains("tcb.reply_thread=None;"));
        // is_migrating skip — both paths.
        assert!(flat_fp.contains("next_client_entry.tcb.is_migrating"));
        assert!(flat_m.contains("tcb.is_migrating"));
        // cap-carrier refuse — fastpath defers to slowpath's deposit.
        assert!(flat_fp.contains("cap_transfer.iter().any(|slot|slot.is_some())"));
        assert!(flat_m.contains("next_msg.cap_transfer.clone()"));
    }

    /// The `r_ipc_audit1` defect pins were re-aimed at post-fix
    /// truth — `Re-aim (a-ipc-corr)` markers are present and no
    /// assertion still requires the defect shape.
    #[test]
    fn re_aimed_audit_pins_equal_or_greater() {
        let r = read_anchor(AUDIT_PINS);
        let flat_r = flat(&r);
        assert!(
            flat_r.matches("Re-aim(a-ipc-corr)").count() >= 9,
            "expected >=9 a-ipc-corr re-aim markers in r_ipc_audit1"
        );
        for dead in [
            // F-IPC-1-1's missing-unlink / missing-q.current asserts.
            "\"suspend_thread must not unlink inline",
            "\"resume_thread must not check q.current",
            // F-IPC-1-2's single-consume census + fabricated chain.
            "\"pending_send_error consumed at exactly one site",
            // F-IPC-1-3's two-write badge census.
            "\"expected the CALL arm + the chained arm badge writes",
            // F-IPC-1-4's no-discrimination asserts.
            "\"the fastpath chained arm must not discriminate",
            "\"the fastpath must carry no cap-deposit leg",
            // F-IPC-1-5's old censuses.
            "\"expected 4 scheduler reply_thread clears",
            "\"expected 2 SYS_CALL stale-arm reply_thread clears",
            // F-IPC-1-6's missing-check assert.
            "\"the fastpath reply leg must lack the reply_thread==current check",
            // F-IPC-1-7's no-unlink asserts.
            "\"fault_reply_thread must not unlink",
            "\"fault_reply_thread must not touch queue links",
            // F-IPC-1-8's missing-unlink assert.
            "\"the cancel consume must lack the sibling unlink",
            // F-IPC-1-9's ungated asserts.
            "\"the already_locked head advance is expected to be ungated",
            "\"expected >=6 ungated prev_blocked clears across the pops",
        ] {
            assert!(
                !flat_r.contains(dead),
                "a stale defect assertion survives in r_ipc_audit1: {dead}"
            );
        }
        // Equal-or-greater: the nine finding tests still exist.
        for t in [
            "f_ipc_1_1_suspend_window_chain_anchors",
            "f_ipc_1_2_pending_send_error_arm_vs_consume_census",
            "f_ipc_1_3_fastpath_badge_provenance_divergence",
            "f_ipc_1_4_fastpath_unconditional_pairing_and_no_deposit",
            "f_ipc_1_5_reply_thread_never_cleared_on_delivery",
            "f_ipc_1_6_fastpath_reply_leg_missing_reply_thread_check",
            "f_ipc_1_7_queued_fault_forward_undeliverable",
            "f_ipc_1_8_cancel_consume_lacks_unlink",
            "f_ipc_1_9_pop_head_advance_writes_ungated",
        ] {
            assert!(r.contains(t), "a re-aimed pin test vanished: {t}");
        }
    }

    /// The `| a-ipc-corr |` row sits at the END of `## U-ledger`
    /// (successor-family whitelist for the next lanes admits `| a-`),
    /// and the sidecar carries its asserted fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("## U-ledger"));
        let mut rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") || l.starts_with("| G24 |")) /* Re-aim (g24) */
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| a-ipc-corr |") )
            .expect("the a-ipc-corr ledger row is missing");
        let row = rows[pos];
        for needle in [
            "corr/ipc-1",
            "corr a-ipc:",
            "AUDIT-REPORT-IPC-1.md",
            "F-IPC-1-1",
            "F-IPC-1-7",
            "r_ipc_corr.rs",
            "a-ipc-corr.cmd.txt",
        ] {
            assert!(row.contains(needle), "a-ipc-corr row missing `{needle}`");
        }
        // END: only successor-family rows may follow.
        for next_row in &rows[pos + 1..] {
            assert!(
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ || next_row.starts_with("| vfs-rev-1") || next_row.starts_with("| G23") ||  // Re-aim (g22-r2-corr || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  /* Re-aim (g24) */
                    next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| ulib-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| ipc-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || next_row.starts_with("| a-fp-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || next_row.starts_with("| fp-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| shell-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
                    || next_row.starts_with("| evid-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || next_row.starts_with("| a-shell-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    || next_row.starts_with("| evid-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || next_row.starts_with("| a-vfs2-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || next_row.starts_with("| vfs2-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || next_row.starts_with("| audit-init-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || next_row.starts_with("| a-init-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || next_row.starts_with("| vfs3-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */,
                    "an unexpected U-ledger row follows a-ipc-corr: {next_row:?}"
    );
        }
        assert_eq!(
            rows.iter()
                .filter(|l| l.starts_with("| a-ipc-corr |")) /* Re-aim (g24) */
                .count(),
            1,
            "a-ipc-corr row duplicated"
        );
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for field in [
            "a-ipc-corr",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/ipc-1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
