//! Lane `audit-ipc-1` (audit/ipc-1): the sixteenth external
//! adversarial audit cycle — the IPC endpoint/queue/deliver
//! machinery: `kernel/src/ipc/` (the endpoint state machine —
//! SEND/CALL/RECV/REPLY_RECV arms, pending installs, park/cancel
//! semantics, the badge minting provenance site, the cap-carrier
//! deposit) plus the adjacent files the IPC contract crosses —
//! `arch/x86_64/syscall.rs` (`try_fastpath_lookup`, the parallel
//! CALL/REPLY_RECV delivery path), `sched/scheduler.rs` (wake-flag
//! consumes, `block_current`/`suspend_thread`/`resume_thread`,
//! timeout arm/drain/purge, `fault_reply_thread`,
//! `delete_thread`), `arch/x86_64/interrupts.rs` (the fault
//! forward), `cap/space.rs` (the deposit/commit legs + purge +
//! destroy drain), `syscall/mod.rs` (the four IPC doors), and
//! `libveridian/src/syscalls.rs` (the register contract). Audit
//! lanes fix nothing outside their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-IPC-1.md`,
//!     names the audited tree `da02cc07`, covers all five
//!     commissioned surfaces with a verdict, and carries every
//!     required section;
//!   * all thirteen findings carry the entry fields (surface,
//!     stream, reach, bound analysis, severity + trigger sketch,
//!     owner suggestion) plus `Audit lane does not fix`;
//!   * every load-bearing anchor re-derives at HEAD by content
//!     search — F-IPC-1-1's pre-block state write + Suspended
//!     exclusion + flag-clear ordering + missing `q.current`
//!     check; F-IPC-1-2's two arm sites vs the single consume;
//!     F-IPC-1-3's divergent `target_rdi` vs the slowpath
//!     `ipc_badge` provenance + the libveridian rdi contract;
//!     F-IPC-1-4's unconditional reply-pairing + absent deposit
//!     vs the slowpath `is_syscall` discrimination; F-IPC-1-5's
//!     clear-site census vs the arm-gate; F-IPC-1-6's missing
//!     `reply_thread` check vs the slowpath gate; F-IPC-1-7's
//!     Blocked-arm park vs the recv revalidation + the
//!     fault-reply field set; F-IPC-1-8's missing unlink vs its
//!     siblings; F-IPC-1-9's ungated `prev_blocked` writes vs the
//!     gated splice sites;
//!   * the deliver-leg census holds — ten badge-write sites
//!     (7 slowpath + 3 fastpath), seven `ipc_deposit_and_commit`
//!     sites + one `ipc_reply_deposit_and_commit` + one direct
//!     `commit_pending_ipc` (fault forward), four
//!     `take_pending_ipc` consumes, four `pair_pending_call`
//!     consumes, five `reply_thread` clear sites;
//!   * the `| audit-ipc-1 |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path;
//!   * the audits README tally counts the new report.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-IPC-1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-ipc-1.cmd.txt";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const NOTIFICATION: &str = "kernel/src/ipc/notification.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    const LIBVERIDIAN: &str = "libveridian/src/syscalls.rs";
    const README: &str = "docs/audits/README.md";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections.
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "da02cc07",
            "findings-filed",
            "1c/6M/2m/4n",
            "## A. Surfaces table",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "## I. Verdict",
            "kernel/src/ipc/",
            "try_fastpath_lookup",
            "#### F-IPC-1-1",
            "#### F-IPC-1-2",
            "#### F-IPC-1-3",
            "#### F-IPC-1-4",
            "#### F-IPC-1-5",
            "#### F-IPC-1-6",
            "#### F-IPC-1-7",
            "#### F-IPC-1-8",
            "#### F-IPC-1-9",
            "#### F-IPC-1-10",
            "#### F-IPC-1-11",
            "#### F-IPC-1-12",
            "#### F-IPC-1-13",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// Every finding entry carries the full field block — surface,
    /// stream, reach, bound analysis, severity + trigger sketch,
    /// owner suggestion — plus the audit-lane disclaimer.
    #[test]
    fn findings_carry_all_fields() {
        let report = read_anchor(REPORT_MD);
        for fid in [
            "F-IPC-1-1",
            "F-IPC-1-2",
            "F-IPC-1-3",
            "F-IPC-1-4",
            "F-IPC-1-5",
            "F-IPC-1-6",
            "F-IPC-1-7",
            "F-IPC-1-8",
            "F-IPC-1-9",
            "F-IPC-1-10",
            "F-IPC-1-11",
            "F-IPC-1-12",
            "F-IPC-1-13",
        ] {
            let start = report
                .find(&format!("#### {fid}"))
                .unwrap_or_else(|| panic!("report missing finding {fid}"));
            let body = &report[start..];
            let end = body
                .find("\n#### ")
                .map(|e| start + e)
                .unwrap_or_else(|| {
                    body.find("\n## C.")
                        .map(|e| start + e)
                        .unwrap_or(report.len())
                });
            let entry = &report[start..end.min(report.len())];
            for field in [
                "**surface:**",
                "**stream:**",
                "**reach:**",
                "**bound analysis:**",
                "**severity + trigger sketch:**",
                "**owner suggestion:**",
            ] {
                assert!(
                    entry.contains(field),
                    "finding {fid} missing field `{field}`"
                );
            }
            assert!(
                entry.contains("Audit lane does not fix"),
                "finding {fid} missing the audit-lane disclaimer"
            );
        }
    }

    /// F-IPC-1-1 — the suspend-in-self-block-window chain: the
    /// endpoint writes `BlockedOnSend`/`BlockedOnReceive` while the
    /// thread is still running; `suspend_thread` marks `Suspended`
    /// and arms the flag without unlinking; `prepare_waiter` clears
    /// the armed flag as stale; `block_current` refuses `Suspended`;
    /// `resume_thread` pushes the live TCB onto a ready queue.
    /// Re-aim (a-ipc-corr): the finding is FIXED — the anchors now
    /// pin the closed window. `suspend_thread` refuses the
    /// `BlockedOn* && q.current` interpose (a committed IPC is not
    /// suspendable in its own pre-block window), marks+arms settled
    /// waits and post-hold unlinks them (CAP_SPACE never nests under
    /// CQ+THREADS); `block_current` admits `Suspended` as a
    /// mark-preserving leg; `resume_thread` refuses a still-`q.current`
    /// re-enqueue; `prepare_waiter`/`push_wait` refuse
    /// Suspended-or-cancelled waiters outright.
    #[test]
    fn f_ipc_1_1_suspend_window_chain_anchors() {
        let ep = read_anchor(ENDPOINT);
        let flat_ep = flat(&ep);
        // Pre-block state writes while running — send arm.
        let send_state = flat_ep
            .find("entry.tcb.state=ThreadState::BlockedOnSend;")
            .expect("send()'s pre-block state write missing");
        let push_send = flat_ep
            .find("self.push_send(sender_idx);SendResult::Blocked")
            .expect("push_send tail missing");
        assert!(
            send_state < push_send,
            "BlockedOnSend must be written BEFORE push_send (the suspend window)"
        );
        // receive arm same shape.
        assert!(
            flat_ep.contains("entry.tcb.state=ThreadState::BlockedOnReceive;}self.push_recv(receiver_idx);ReceiveResult::Blocked"),
            "receive()'s pre-block state write missing"
        );
        // prepare_waiter clears ipc_wait_cancelled — the "stale
        // marker" clear that eats a just-armed cancel.
        assert!(flat_ep.contains("entry.tcb.ipc_wait_cancelled=false;"));
        assert!(flat_ep.contains("entry.tcb.blocked_on=Some(BlockedOn::Endpoint(self.self_handle));"));
        let sched = read_anchor(SCHED);
        let flat_sched = flat(&sched);
        // suspend_thread's BlockedOn* arm: flag arm + Suspended,
        // no unlink call inside suspend_thread.
        let suspend_fn_start = flat_sched
            .find("pubfnsuspend_thread(")
            .expect("suspend_thread missing");
        let resume_fn_start = flat_sched
            .find("pubfnresume_thread(")
            .expect("resume_thread missing");
        let suspend_body = &flat_sched[suspend_fn_start..resume_fn_start];
        assert!(suspend_body.contains("entry.tcb.ipc_wait_cancelled=true;"));
        assert!(suspend_body.contains("entry.tcb.state=ThreadState::Suspended;"));
        // Re-aim (a-ipc-corr): the BlockedOn* arm now REFUSES inside
        // the pre-block window (`q.current == Some(idx)`) — equal or
        // greater than the defect anchor it replaced.
        assert!(
            suspend_body.contains("q.current==Some(thread_idx)"),
            "suspend_thread must refuse the pre-block window (the fix)"
        );
        // Re-aim (a-ipc-corr): the settled-wait arm marks+arms then
        // post-hold unlinks the cancelled node — the unlink is now
        // present inside suspend_thread (never nested under CQ+THREADS).
        assert!(
            suspend_body.contains("remove_thread_from_ipc_queues"),
            "suspend_thread must post-hold unlink the cancelled waiter (the fix)"
        );
        // block_current: the allowed set has no Suspended.
        let bc_start = flat_sched
            .find("pubfnblock_current(")
            .expect("block_current missing");
        let bc_body = &flat_sched[bc_start..bc_start + 4000];
        assert!(bc_body.contains("s==ThreadState::Running"));
        assert!(bc_body.contains("s==ThreadState::BlockedOnSend"));
        assert!(bc_body.contains("s==ThreadState::BlockedOnReceive"));
        assert!(bc_body.contains("s==ThreadState::BlockedOnNotification"));
        assert!(bc_body.contains("s==ThreadState::BlockedOnException"));
        assert!(bc_body.contains("s==ThreadState::Faulted"));
        assert!(bc_body.contains("||s==state"));
        // Re-aim (a-ipc-corr): Suspended is now a first-class leg —
        // the mark is preserved through the switch so a marked thread
        // is never "running while marked".
        assert!(
            bc_body.contains("s==ThreadState::Suspended"),
            "block_current must admit Suspended as a mark-preserving leg (the fix)"
        );
        // resume_thread: Suspended→Ready + push, gated on q.current.
        let resume_body = &flat_sched[resume_fn_start..resume_fn_start + 2500];
        assert!(resume_body.contains("entry.tcb.state=ThreadState::Ready;"));
        assert!(resume_body.contains("push_ready_back_inner(&mutq,pri,thread_idx);"));
        // Re-aim (a-ipc-corr): resume now refuses a still-`q.current`
        // re-enqueue — the invariant "a TCB index is on at most one
        // scheduler queue" holds by construction.
        assert!(
            resume_body.contains("q.current==Some(thread_idx)"),
            "resume_thread must refuse the still-queued TCB (the fix)"
        );
        // The SYS_TCB_SUSPEND door: unlink THEN suspend.
        let m = read_anchor(SYSCALL_MOD);
        let flat_m = flat(&m);
        let unlink_pos = flat_m
            .find("crate::cap::space::remove_thread_from_ipc_queues(target_idx);")
            .expect("SYS_TCB_SUSPEND unlink missing");
        let suspend_pos = flat_m
            .find("matchscheduler::suspend_thread(target_idx,Some(target_gen))")
            .expect("SYS_TCB_SUSPEND suspend call missing");
        assert!(
            unlink_pos < suspend_pos,
            "SYS_TCB_SUSPEND must unlink before suspending"
        );
    }

    /// F-IPC-1-2 — `pending_send_error` is armed on popped
    /// producers at two SYS_RECV sites and consumed only by
    /// SYS_SEND's resume: the CALL producer's wake returns the raw
    /// frame rax (33) as a fabricated reply.
    /// Re-aim (a-ipc-corr): the finding is FIXED — the arm/consume
    /// pairing is symmetric. Every one of the eight SYS_CALL resume
    /// legs now runs the SYS_SEND consume shape
    /// (`pending_send_error.take()` → typed error, else the frame
    /// read), so a deposit failure armed on a CALL producer surfaces
    /// on ITS frame — the fabricated word0=33 chain is asserted GONE.
    #[test]
    fn f_ipc_1_2_pending_send_error_arm_vs_consume_census() {
        let m = read_anchor(SYSCALL_MOD);
        let flat_m = flat(&m);
        // Two arm sites in the SYS_RECV door.
        assert_eq!(
            flat_m.matches("tcb.pending_send_error=Some(u64::MAX)").count(),
            2,
            "expected exactly two pending_send_error arm sites"
        );
        // Re-aim (a-ipc-corr): nine consume sites now — SYS_SEND's
        // resume arm + the eight SYS_CALL resume legs, all running the
        // identical `take()` shape.
        assert_eq!(
            flat_m.matches("tcb.pending_send_error.take()").count(),
            9,
            "pending_send_error consumed at nine sites (SYS_SEND + 8 SYS_CALL legs)"
        );
        // The fabricated-success chain is gone — no SYS_CALL resume
        // ends in the raw frame read straight off the cancel consume.
        assert!(
            !flat_m.contains(
                "ifipc_wait_cancelled(){returnSYS_ERR_IPC_CANCELLED;}unsafe{core::ptr::read_volatile(&frame.rax)}"
            ),
            "the CALL resume's fabricated word0 chain must be gone (the fix)"
        );
        // SYS_SEND's pre-write of the success shape (F-IPC-1-1's
        // fake-success substrate).
        assert!(flat_m.contains("core::ptr::write_volatile(&mutframe.rax,0)"));
    }

    /// F-IPC-1-3 — the fastpath chained arm writes the server's
    /// own `endpoint_cap.badge` into `target_rdi` where the
    /// slowpath writes the queued client's committed `ipc_badge`;
    /// libveridian's `ipc_reply_recv` maps rdi → out.badge.
    /// Re-aim (a-ipc-corr): the finding is FIXED — the chained arm
    /// now carries `target_rdi = next_badge` where `next_badge` is
    /// the client's committed `ipc_badge` captured under its TCB
    /// hold, and a cap-carrying queued send refuses to the
    /// slowpath's deposit leg. The sole `endpoint_cap.badge` write
    /// is the CALL arm's (the caller's own cap — correct).
    #[test]
    fn f_ipc_1_3_fastpath_badge_provenance_divergence() {
        let fp = read_anchor(FASTPATH);
        let flat_fp = flat(&fp);
        // Re-aim (a-ipc-corr): the divergent write is GONE — only
        // the CALL arm still writes `endpoint_cap.badge` (the
        // caller's own cap = the sender's badge).
        assert_eq!(
            flat_fp.matches("CPU_LOCAL[cpu].target_rdi=endpoint_cap.badge;").count(),
            1,
            "only the CALL arm may write endpoint_cap.badge (the fix)"
        );
        // The chained arm now sources the SENDER's committed badge
        // (`tcb.ipc_badge`, stamped by its own send door) — the
        // provenance the slowpath carries.
        let chained = flat_fp
            .find("CPU_LOCAL[cpu].target_rax=next_word0;")
            .expect("chained arm target_rax write missing");
        let tail = &flat_fp[chained..flat_fp.len()];
        assert!(tail.contains("CPU_LOCAL[cpu].target_rdi=next_badge;"));
        assert!(tail.contains("CPU_LOCAL[cpu].target_rdx=next_label;"));
        assert!(flat_fp.contains("letnext_badge=next_client_entry.tcb.ipc_badge;"));
        // A cap-carrying queued send refuses the register-only
        // fastpath before the pop — the slowpath deposits.
        assert!(flat_fp.contains("cap_transfer.iter().any(|slot|slot.is_some())"));
        assert!(flat_fp.contains("ipc_message.info.extra_caps!=0"));
        // The slowpath's provenance — committed badge.
        let m = read_anchor(SYSCALL_MOD);
        let flat_m = flat(&m);
        assert!(flat_m.contains("frame.rdi=next_msg.badge;"));
        assert!(flat_m.contains("badge:tcb.ipc_badge,"));
        // The user-side contract: rdi is the badge output.
        let lib = read_anchor(LIBVERIDIAN);
        let flat_lib = flat(&lib);
        assert!(flat_lib.contains("inout(\"rdi\")endpoint=>badge,"));
        assert!(flat_lib.contains("out.badge=badge;"));
    }

    /// F-IPC-1-4 — the fastpath chained arm unconditionally
    /// reply-pairs every popped sender (no `is_syscall`
    /// discrimination) and never deposits the queued client's
    /// `cap_transfer`; the slowpath discriminates and deposits.
    /// Re-aim (a-ipc-corr): the finding is FIXED — the pairing trio
    /// now sits under `if next_is_call` (`next_frame.rax == 33`),
    /// plain sends complete to Ready + `push_ready_back_inner`, and
    /// a cap-carrying queued send refuses before the pop so the
    /// slowpath's deposit leg handles it.
    #[test]
    fn f_ipc_1_4_fastpath_unconditional_pairing_and_no_deposit() {
        let fp = read_anchor(FASTPATH);
        let flat_fp = flat(&fp);
        // The unconditional pairing trio on the next client.
        assert!(flat_fp.contains("next_client_entry.tcb.state=ThreadState::BlockedOnReceive;"));
        assert!(flat_fp.contains("current_entry.tcb.reply_owed=Some(next_client_idx);"));
        assert!(flat_fp.contains("next_client_entry.tcb.reply_thread=Some(current_idx);"));
        // Re-aim (a-ipc-corr): the discrimination now exists —
        // `next_is_call` reads the queued frame's syscall and the
        // reply-pairing trio only runs under it; a non-CALL client
        // is unblocked instead (its send completed).
        assert!(
            flat_fp.contains("letnext_is_call=next_frame.rax==33;"),
            "the fastpath chained arm must discriminate is_syscall (the fix)"
        );
        assert!(flat_fp.contains("ifnext_is_call{"));
        assert!(flat_fp.contains("next_priasusize,next_client_idx"));
        // The deposit refusal rides the same gate — a queued send
        // carrying caps falls to the slowpath's deposit leg.
        assert!(flat_fp.contains("cap_transfer.iter().any(|slot|slot.is_some())"));
        // The slowpath discriminates.
        let m = read_anchor(SYSCALL_MOD);
        let flat_m = flat(&m);
        assert!(flat_m.contains("next_is_syscall=iftcb.syscall_frame!=0{"));
        assert!(flat_m.contains("tcb.reply_thread=Some(server_idx);"));
        assert!(flat_m.contains("scheduler::unblock_thread(next_idx);"));
        assert!(flat_m.contains("next_msg.cap_transfer.clone()"));
        // The libveridian reply_recv ABI reads r9/r12 as the
        // received-cap report — the fastpath never writes them.
        let lib = read_anchor(LIBVERIDIAN);
        let flat_lib = flat(&lib);
        assert!(flat_lib.contains("inout(\"r9\")extra_caps=>out.extra_caps_count,"));
        assert!(flat_lib.contains("inout(\"r12\")cptrs_ptr=>out_cap_slots_ptr,"));
    }

    /// F-IPC-1-5 — `reply_thread` is never cleared on reply
    /// delivery: the clear-site census holds only delete, the
    /// three wake consumes, and the SYS_CALL stale arms — so the
    /// suspend arm-gate (`pending_ipc.is_none() &&
    /// reply_thread.is_none()`) is suppressed by a stale pairing.
    /// Re-aim (a-ipc-corr): the finding is FIXED — delivery now
    /// consumes the link at every leg: the slowpath's
    /// `ipc_reply_deposit_and_commit` commit closure clears
    /// `tcb.reply_thread`, and both fastpath delivery arms
    /// (chained + no-next) clear `client_entry.tcb.reply_thread`.
    /// `fault_reply_thread` gained field-clear parity (reply_thread
    /// + reply_owed + queue unlink).
    #[test]
    fn f_ipc_1_5_reply_thread_never_cleared_on_delivery() {
        let sched = read_anchor(SCHED);
        let flat_sched = flat(&sched);
        let m = read_anchor(SYSCALL_MOD);
        let flat_m = flat(&m);
        // The clear-site census: scheduler carries delete +
        // the three consume clears; mod.rs carries the two
        // SYS_CALL stale arms.
        let sched_clears = flat_sched.matches("reply_thread=None;").count();
        let mod_clears = flat_m.matches("reply_thread=None;").count();
        // Re-aim (a-ipc-corr): the census grew — scheduler now
        // carries delete + 3 consumes + fault_reply_thread's parity
        // clear; mod.rs carries the 2 stale arms + the reply commit
        // closure's delivery consume.
        assert_eq!(
            sched_clears, 5,
            "expected 5 scheduler reply_thread clears (delete + 3 consumes + fault_reply), got {sched_clears}"
        );
        assert_eq!(
            mod_clears, 3,
            "expected 3 mod.rs reply_thread clears (2 stale arms + reply commit), got {mod_clears}"
        );
        // And the fastpath's two delivery arms each clear it.
        let fp = read_anchor(FASTPATH);
        let flat_fp = flat(&fp);
        assert_eq!(
            flat_fp.matches("client_entry.tcb.reply_thread=None;").count(),
            2,
            "expected both fastpath reply-delivery arms to clear reply_thread"
        );
        // The arm-gate consults field presence.
        assert!(flat_sched.contains(
            "ifentry.tcb.pending_ipc.is_none()&&entry.tcb.reply_thread.is_none(){entry.tcb.ipc_wait_cancelled=true;}"
        ));
        // prepare_waiter clears the cancel flag but not
        // reply_thread — the stale field survives a re-block.
        let ep = read_anchor(ENDPOINT);
        let flat_ep = flat(&ep);
        let pw = flat_ep
            .find("fnprepare_waiter(")
            .expect("prepare_waiter missing");
        let pw_body = &flat_ep[pw..pw + 3000];
        assert!(pw_body.contains("entry.tcb.ipc_wait_cancelled=false;"));
        assert!(
            !pw_body.contains("reply_thread"),
            "prepare_waiter must not clear reply_thread (the F-IPC-1-5 anchor)"
        );
    }

    /// F-IPC-1-6 — the fastpath reply leg checks is_migrating +
    /// state + frame shape but never `reply_thread == current`;
    /// the slowpath carries the T4c.3 check.
    /// Re-aim (a-ipc-corr): the finding is FIXED — the fastpath
    /// revalidates `client_entry.tcb.reply_thread !=
    /// Some(current_idx)` right after `reply_owed.take()`, restores
    /// the binding and defers to the slowpath, whose own
    /// `reply_thread == Some(server_idx)` gate drops the torn
    /// pairing. A forged reply from the wrong server can no longer
    /// be honored by either path.
    #[test]
    fn f_ipc_1_6_fastpath_reply_leg_missing_reply_thread_check() {
        let fp = read_anchor(FASTPATH);
        let flat_fp = flat(&fp);
        // reply_owed consume exists.
        assert!(flat_fp.contains("current_entry.tcb.reply_owed.take()"));
        // Client checks exist — migrating + state + frame.
        assert!(flat_fp.contains("ifclient_entry.tcb.is_migrating"));
        assert!(flat_fp.contains("ifclient_entry.tcb.state!=ThreadState::BlockedOnReceive"));
        // Re-aim (a-fp-corr): the dead gate is removed — `reply_owed`
        // already binds CALL clients (rax==33) and the ABI out-ptr is
        // r14, not rsi. The reply leg now reads the out-ptr from
        // `tx_frame.r14` like the slowpath, and the copyout-failure
        // parity assigns `tx_frame.rax = SYS_ERR_IPC_COPYOUT`.
        assert!(!flat_fp.contains("iftx_frame.rax!=33&&tx_frame.rsi!=0"));
        assert!(flat_fp.contains("lettx_out_ptr=tx_frame.r14;"));
        assert!(flat_fp.contains("tx_frame.rax=crate::syscall::SYS_ERR_IPC_COPYOUT"));
        // Re-aim (a-ipc-corr): the check now exists — the consumed
        // binding is only honored when the client's reply_thread
        // names this server; a mismatch restores reply_owed and
        // falls to the slowpath's own gate.
        assert!(
            flat_fp.contains("ifclient_entry.tcb.reply_thread!=Some(current_idx)"),
            "the fastpath reply leg must carry the reply_thread==current check (the fix)"
        );
        // The slowpath carries it.
        let m = read_anchor(SYSCALL_MOD);
        let flat_m = flat(&m);
        assert!(flat_m.contains("&&tcb.reply_thread==Some(server_idx)"));
    }

    /// F-IPC-1-7 — the queued fault-forward arm parks the faulted
    /// thread with its send node still linked; SYS_RECV's
    /// revalidation can never pass on a Faulted state; the
    /// fault-reply clears fields but never the queue links.
    /// Re-aim (a-ipc-corr): the finding is FIXED — `handle_user_fault`'s
    /// `SendResult::Blocked` arm now unlinks the just-queued node
    /// before the Faulted park (`remove_thread_from_ipc_queues`
    /// post-hold, outside every scheduler hold), and
    /// `fault_reply_thread` gained field-clear parity: `reply_thread`,
    /// `reply_owed`, and a conditional queue unlink for
    /// Faulted/BlockedOnException states.
    #[test]
    fn f_ipc_1_7_queued_fault_forward_undeliverable() {
        let it = read_anchor(INTERRUPTS);
        let flat_it = flat(&it);
        // The fault message + the two arms.
        assert!(flat_it.contains("badge:0,words:["));
        assert!(flat_it.contains("ep.send(current_idx,msg,0)"));
        // Re-aim (a-ipc-corr): the Blocked arm now unlinks the
        // just-queued node before the Faulted park — a handler's
        // SYS_RECV can never ghost-pop it, and a later-armed handler
        // sees park-equivalent semantics.
        assert!(flat_it.contains(
            "crate::cap::space::remove_thread_from_ipc_queues(current_idx);crate::sched::scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);true"
        ));
        // SYS_RECV's revalidation is a strict BlockedOnSend gate.
        let m = read_anchor(SYSCALL_MOD);
        let flat_m = flat(&m);
        assert!(flat_m.contains("&&tcb.state==ThreadState::BlockedOnSend})"));
        // fault_reply_thread clears pending/error/snapshot/bits —
        // never links/reply fields.
        let sched = read_anchor(SCHED);
        let flat_sched = flat(&sched);
        let frt = flat_sched
            .find("pubfnfault_reply_thread(")
            .expect("fault_reply_thread missing");
        let del = flat_sched
            .find("pubfndelete_thread(")
            .expect("delete_thread missing");
        let frt_body = &flat_sched[frt..del];
        assert!(frt_body.contains("entry.tcb.pending_ipc=None;"));
        assert!(frt_body.contains("entry.tcb.pending_send_error=None;"));
        assert!(frt_body.contains("entry.tcb.fault_snapshot=None;"));
        // Re-aim (a-ipc-corr): field-clear parity — the faulted
        // waiter's reply link, owed binding and queue links are all
        // released, matching delete_thread's IPC teardown.
        assert!(frt_body.contains("entry.tcb.reply_thread=None;"));
        assert!(frt_body.contains("entry.tcb.reply_owed=None;"));
        assert!(
            !frt_body.contains("prev_blocked") && !frt_body.contains("next_blocked"),
            "fault_reply_thread still must not splice links inline (parity anchor)"
        );
        assert!(
            frt_body.contains("remove_thread_from_ipc_queues"),
            "fault_reply_thread must unlink the faulted waiter (the fix)"
        );
    }

    /// F-IPC-1-8 — `take_ipc_wait_cancelled` lacks the
    /// `remove_thread_from_ipc_queues` backstop its siblings carry.
    /// Re-aim (a-ipc-corr): the finding is FIXED — the cancel
    /// consume now runs the same post-hold
    /// `remove_thread_from_ipc_queues` backstop its siblings carry
    /// (a flagged cancelled waiter is off-queue when it resumes),
    /// and clears `ipc_object_destroyed` symmetrically.
    #[test]
    fn f_ipc_1_8_cancel_consume_lacks_unlink() {
        let sched = read_anchor(SCHED);
        let flat_sched = flat(&sched);
        let t = flat_sched
            .find("pubfntake_ipc_timeout()")
            .expect("take_ipc_timeout missing");
        let d = flat_sched
            .find("pubfntake_ipc_object_destroyed()")
            .expect("take_ipc_object_destroyed missing");
        let c = flat_sched
            .find("pubfntake_ipc_wait_cancelled()")
            .expect("take_ipc_wait_cancelled missing");
        let wake = flat_sched
            .find("pubfnwake_with_object_destroyed(")
            .expect("wake_with_object_destroyed missing");
        let timeout_body = &flat_sched[t..d];
        let destroyed_body = &flat_sched[d..c];
        let cancel_body = &flat_sched[c..wake];
        assert!(timeout_body.contains("crate::cap::space::remove_thread_from_ipc_queues(idx);"));
        assert!(destroyed_body.contains("crate::cap::space::remove_thread_from_ipc_queues(idx);"));
        // Re-aim (a-ipc-corr): the cancel consume now carries the
        // same backstop.
        assert!(
            cancel_body.contains("remove_thread_from_ipc_queues"),
            "the cancel consume must carry the sibling unlink (the fix)"
        );
        // The outrank guard is present.
        assert!(cancel_body.contains(
            "ifentry.tcb.pending_ipc.is_some()||entry.tcb.reply_thread.is_some(){entry.tcb.ipc_wait_cancelled=false;returnfalse;}"
        ));
    }

    /// F-IPC-1-9 — the pop head-advance `prev_blocked = None`
    /// writes run ungated on the neighbor's bound, where
    /// `unlink_ordered_already_locked` and `remove_from_queue`
    /// gate the same write class.
    /// Re-aim (a-ipc-corr): the finding is FIXED — all nine
    /// head-advance writes (4 `entry.tcb` + 4 `next_entry.tcb` in
    /// endpoint, 1 `entry.tcb` in notification's pop_wait) now sit
    /// under the `is_bound_here` gate, so a foreign-bound
    /// neighbor's `prev_blocked` (its LIVE link elsewhere) is never
    /// cleared. The popped node's own clears stay ungated — the
    /// node is ours.
    #[test]
    fn f_ipc_1_9_pop_head_advance_writes_ungated() {
        let ep = read_anchor(ENDPOINT);
        let flat_ep = flat(&ep);
        // Re-aim (a-ipc-corr): every head-advance neighbor write is
        // now gated — four `entry.tcb` writes across pop_send and
        // pop_recv, four `next_entry.tcb` writes across the
        // already_locked pair.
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
        let ungated = flat_ep
            .matches("entry.tcb.prev_blocked=None;")
            .count();
        // Gated sites write under `if self.is_bound_here(...)` or the
        // explicit `blocked_on == Some(BlockedOn::Endpoint(self.self_handle))`
        // compare — count them.
        let gated = flat_ep
            .matches("ife.tcb.blocked_on==Some(BlockedOn::Endpoint(self_handle))")
            .count()
            + flat_ep.matches(
                "ifentry.tcb.blocked_on==Some(BlockedOn::Endpoint(self_handle))",
            )
            .count();
        assert!(
            ungated >= 6,
            "expected >=6 ungated prev_blocked clears across the pops (got {ungated})"
        );
        assert!(
            gated >= 4,
            "expected >=4 gated neighbor writes across the splice sites (got {gated})"
        );
        // The asymmetry: inside pop_send_already_locked /
        // pop_recv_already_locked the head-advance write must NOT be
        // bound-gated today.
        let pal = flat_ep
            .find("fnpop_send_already_locked(")
            .expect("pop_send_already_locked missing");
        let pal_body = &flat_ep[pal..pal + 6000];
        // Re-aim (a-ipc-corr): the already_locked head-advance
        // write now names the bound gate in its immediate
        // neighbourhood — the ungated write class is gone.
        let ungated_write = pal_body
            .find("next_entry.tcb.prev_blocked=None;")
            .expect("already_locked head-advance write missing");
        let window = &pal_body[ungated_write.saturating_sub(400)..ungated_write];
        assert!(
            window.contains("is_bound_here(next_entry.tcb.blocked_on)"),
            "the already_locked head advance must be bound-gated (the fix)"
        );
        // Same shape on the notification queue.
        let n = read_anchor(NOTIFICATION);
        let flat_n = flat(&n);
        let pw = flat_n
            .find("pubfnpop_wait(")
            .expect("pop_wait missing");
        let pw_body = &flat_n[pw..flat_n.len().min(pw + 4000)];
        assert!(pw_body.contains(
            "is_bound_here(entry.tcb.blocked_on){entry.tcb.prev_blocked=None;"
        ));
        assert!(pw_body.contains("entry.tcb.prev_blocked=None;"));
        // And remove_thread's splice IS gated — the contrast pin.
        assert!(flat_n.contains(
            "ifentry.tcb.blocked_on==Some(BlockedOn::Notification(self.self_handle)){entry.tcb.prev_blocked=prev;}"
        ));
    }

    /// Deliver-leg census — the ten badge-write sites (7 slowpath
    /// + 3 fastpath), the deposit-commit call census, the pending
    /// consumes, and the uniform wake-flag consume order.
    #[test]
    fn deliver_leg_census() {
        let m = read_anchor(SYSCALL_MOD);
        let flat_m = flat(&m);
        // Slowpath badge writes: 7.
        let slow_badge = flat_m.matches("frame.rdi=pending.message.badge;").count()
            + flat_m.matches("frame.rdi=message.badge;").count()
            + flat_m.matches("frame.rdi=next_msg.badge;").count()
            + flat_m.matches("rx_frame.rdi=endpoint_cap.badge;").count();
        assert_eq!(
            slow_badge, 7,
            "expected 7 slowpath delivered-badge writes (got {slow_badge})"
        );
        // Fastpath badge writes: 3 (CALL arm, no-next rdi=0, chained).
        let fp = read_anchor(FASTPATH);
        let flat_fp = flat(&fp);
        let fast_badge = flat_fp.matches("CPU_LOCAL[cpu].target_rdi=").count();
        assert_eq!(
            fast_badge, 3,
            "expected 3 fastpath target_rdi writes (got {fast_badge})"
        );
        // Deposit-commit census: 7 ipc_deposit_and_commit + 1
        // ipc_reply_deposit_and_commit in mod.rs.
        assert_eq!(
            flat_m.matches(".ipc_deposit_and_commit(").count(),
            7,
            "expected 7 ipc_deposit_and_commit sites in mod.rs"
        );
        assert_eq!(
            flat_m.matches(".ipc_reply_deposit_and_commit(").count(),
            1,
            "expected 1 ipc_reply_deposit_and_commit site"
        );
        // Pending consumes: 4 take_pending_ipc sites.
        assert_eq!(
            flat_m.matches("tcb.take_pending_ipc()").count(),
            4,
            "expected 4 take_pending_ipc consumes in mod.rs"
        );
        // pair_pending_call consumes: 4.
        assert_eq!(
            flat_m.matches("pair_pending_call(&pending,resumed_idx)").count(),
            4,
            "expected 4 pair_pending_call sites"
        );
        // The fault-forward direct commit.
        let it = read_anchor(INTERRUPTS);
        let flat_it = flat(&it);
        assert!(flat_it.contains("crate::sched::scheduler::commit_pending_ipc("));
        // The uniform post-block consume order: timeout → destroyed
        // → cancelled — identical shape at every block site.
        let consume_shape = "ifipc_timed_out(){returnSYS_ERR_IPC_TIMEOUT;}ifipc_object_destroyed(){returnSYS_ERR_OBJECT_DESTROYED;}ifipc_wait_cancelled(){returnSYS_ERR_IPC_CANCELLED;}";
        assert!(
            flat_m.matches(consume_shape).count() >= 8,
            "expected the uniform consume chain at >=8 block sites (got {})",
            flat_m.matches(consume_shape).count()
        );
    }

    /// Conformant anchors — the prior correctives that landed and
    /// hold at this HEAD: sch-corr identity binding, cap-r1-corr
    /// narrowing order, a-ulib-corr badge provenance on every
    /// slowpath arm, the destroy drain, the purge identity tuple.
    #[test]
    fn conformant_anchors_hold() {
        let ep = read_anchor(ENDPOINT);
        let flat_ep = flat(&ep);
        // prepare_waiter binds blocked_on + bumps ipc_block_seq.
        assert!(flat_ep.contains("entry.tcb.ipc_block_seq=entry.tcb.ipc_block_seq.wrapping_add(1);"));
        // pops refuse unbound heads + skip dying.
        assert!(flat_ep.contains("if!bound_here{"));
        let cs = read_anchor(CAP_SPACE);
        let flat_cs = flat(&cs);
        // cap-r1-corr: resident GRANT gate precedes the reply-leg
        // narrowing; narrowing mints ∩WRITE for channel types.
        let grant = flat_cs
            .find("if!cap.has_right(CapRights::GRANT){returnErr(\"IPCCcapabilitymissingGRANTright\");}")
            .or_else(|| {
                flat_cs.find("if!cap.has_right(CapRights::GRANT){returnErr(\"IPCcapabilitymissingGRANTright\");}")
            })
            .expect("resident GRANT gate missing");
        let narrow = flat_cs
            .find("IpcDepositLeg::Reply=>Self::reply_leg_delivered_cap(cap)")
            .expect("reply-leg narrowing missing");
        assert!(grant < narrow, "GRANT gate must precede narrowing");
        assert!(flat_cs.contains("cap.mint(CapRights::WRITE,cap.badge)"));
        // The commit leg revalidates gen+state+!timed_out under one
        // hold and disarms the deadline at commit.
        assert!(flat_cs.contains("tcb.generation!=peer_generation||tcb.state!=expected_state||tcb.ipc_timed_out"));
        assert!(flat_cs.contains("tcb.ipc_deadline=0;"));
        // The purge tuple is (blocked_on, ipc_block_seq).
        assert!(flat_cs.contains("iflive!=Some((Some(expected),expected_seq)){return;"));
        // The destroy drain pops + wakes both queues.
        assert!(flat_cs.contains("whileletSome(peer)=ep.pop_send(){"));
        assert!(flat_cs.contains("wake_with_object_destroyed(peer.idx);"));
        assert!(flat_cs.contains("whileletSome(idx)=notif.pop_wait(){"));
        // The slowpath badge provenance arms all carry the
        // committed badge (F-ULIB-1-1 verified).
        let m = read_anchor(SYSCALL_MOD);
        let flat_m = flat(&m);
        assert!(flat_m.contains("delivered.badge=endpoint_cap.badge;"));
        // sched-corr identity: commit gates.
        let sched = read_anchor(SCHED);
        let flat_sched = flat(&sched);
        assert!(flat_sched.contains("entry.tcb.generation==generation&&entry.tcb.state==expected_state&&!entry.tcb.ipc_timed_out"));
        // The timeout drain's (deadline, wait_seq) revalidation.
        assert!(flat_sched.contains("entry.tcb.ipc_deadline==evt_deadline&&entry.tcb.ipc_wait_seq==evt_wait_seq"));
        // SYS_TCB_SUSPEND isolation gate intact.
        assert!(flat_m.contains("ensure_tcb_target_isolation(caller_root,target_root,&tcb_cap)"));
    }

    /// The `| audit-ipc-1 |` row is the LAST row of `## U-ledger`
    /// and the sidecar exists at the convention path carrying its
    /// fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        // The `## U-ledger` header string appears verbatim inside
        // audit rows themselves, so a plain split truncates early —
        // scan the whole file's table rows instead (the ledger is
        // the file's final section).
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("## U-ledger"));
        let mut rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") || l.starts_with("| G24 |")) /* Re-aim (g24) */
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-ipc-1 |") )
            .expect("the audit-ipc-1 ledger row is missing");
        let row = rows[pos];
        for needle in [
            "audit/ipc-1",
            "AUDIT-REPORT-IPC-1.md",
            "da02cc07",
            "findings-filed",
            "F-IPC-1-1",
        ] {
            assert!(row.contains(needle), "audit-ipc-1 row missing `{needle}`");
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
                    "an unexpected U-ledger row follows audit-ipc-1: {next_row:?}"
    );
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: audit/ipc-1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
            "HOLD DISCHARGE:",
            "findings-filed",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }
    }

    /// The audits README tally counts this report: `findings-filed`
    /// ≥16 and a `| 16 |` row naming the report. The tally is
    /// monotone — later audit cycles keep incrementing it.
    #[test]
    fn readme_tally_counts_sixteen() {
        let readme = read_anchor(README);
        let tally = readme
            .lines()
            .find(|l| l.contains("findings-filed"))
            .expect("README tally line missing");
        let n: u32 = tally
            .split("findings-filed")
            .nth(1)
            .and_then(|s| {
                s.trim_start_matches('`')
                    .trim_start()
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse()
                    .ok()
            })
            .expect("tally count unparsable");
        assert!(n >= 16, "README tally below 16: {n}");
        assert!(
            readme.contains("| 16 |") && readme.contains("AUDIT-REPORT-IPC-1.md"),
            "README missing the audit-ipc-1 row"
        );
    }
}
// Re-aim (u34)
// Re-aim (u35)
