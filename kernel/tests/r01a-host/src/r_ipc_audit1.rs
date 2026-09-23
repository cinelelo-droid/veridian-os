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
        assert!(
            !suspend_body.contains("remove_thread_from_ipc_queues"),
            "suspend_thread must not unlink inline (the F-IPC-1-1 anchor)"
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
        assert!(
            !bc_body.contains("s==ThreadState::Suspended"),
            "block_current must refuse Suspended (the F-IPC-1-1 anchor)"
        );
        // resume_thread: Suspended→Ready + push, no q.current check.
        let resume_body = &flat_sched[resume_fn_start..resume_fn_start + 2500];
        assert!(resume_body.contains("entry.tcb.state=ThreadState::Ready;"));
        assert!(resume_body.contains("push_ready_back_inner(&mutq,pri,thread_idx);"));
        assert!(
            !resume_body.contains("q.current"),
            "resume_thread must not check q.current (the F-IPC-1-1 anchor)"
        );
        // The SYS_TCB_SUSPEND door: unlink THEN suspend.
        let m = read_anchor(SYSCALL_MOD);
        let flat_m = flat(&m);
        let unlink_pos = flat_m
            .find("crate::cap::space::remove_thread_from_ipc_queues(target_idx);")
            .expect("SYS_TCB_SUSPEND unlink missing");
        let suspend_pos = flat_m
            .find("matchscheduler::suspend_thread(target_idx)")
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
        // Exactly one consume site — SYS_SEND's resume arm.
        assert_eq!(
            flat_m.matches("tcb.pending_send_error.take()").count(),
            1,
            "pending_send_error consumed at exactly one site (SYS_SEND) — CALL's resume must not see it"
        );
        // SYS_CALL's resume chain ends in the raw frame read.
        assert!(flat_m.contains(
            "scheduler::block_current(ThreadState::BlockedOnReceive);ifipc_timed_out(){returnSYS_ERR_IPC_TIMEOUT;}ifipc_object_destroyed(){returnSYS_ERR_OBJECT_DESTROYED;}ifipc_wait_cancelled(){returnSYS_ERR_IPC_CANCELLED;}unsafe{core::ptr::read_volatile(&frame.rax)}"
        ));
        // SYS_SEND's pre-write of the success shape (F-IPC-1-1's
        // fake-success substrate).
        assert!(flat_m.contains("core::ptr::write_volatile(&mutframe.rax,0)"));
    }

    /// F-IPC-1-3 — the fastpath chained arm writes the server's
    /// own `endpoint_cap.badge` into `target_rdi` where the
    /// slowpath writes the queued client's committed `ipc_badge`;
    /// libveridian's `ipc_reply_recv` maps rdi → out.badge.
    #[test]
    fn f_ipc_1_3_fastpath_badge_provenance_divergence() {
        let fp = read_anchor(FASTPATH);
        let flat_fp = flat(&fp);
        // The divergent write — server's own cap badge to the
        // chained client's badge field.
        assert_eq!(
            flat_fp.matches("CPU_LOCAL[cpu].target_rdi=endpoint_cap.badge;").count(),
            2,
            "expected the CALL arm + the chained arm badge writes"
        );
        // The CALL arm's is the correct one (caller's cap); the
        // chained arm's at :926 is the filed divergence — the pin
        // asserts the chained arm carries the badge write next to
        // `target_rax = next_frame.rsi`.
        let chained = flat_fp
            .find("CPU_LOCAL[cpu].target_rax=next_frame.rsi;")
            .expect("chained arm target_rax write missing");
        let tail = &flat_fp[chained..flat_fp.len()];
        assert!(tail.contains("CPU_LOCAL[cpu].target_rdi=endpoint_cap.badge;"));
        assert!(tail.contains("CPU_LOCAL[cpu].target_rdx=next_frame.rdx;"));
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
    #[test]
    fn f_ipc_1_4_fastpath_unconditional_pairing_and_no_deposit() {
        let fp = read_anchor(FASTPATH);
        let flat_fp = flat(&fp);
        // The unconditional pairing trio on the next client.
        assert!(flat_fp.contains("next_client_entry.tcb.state=ThreadState::BlockedOnReceive;"));
        assert!(flat_fp.contains("current_entry.tcb.reply_owed=Some(next_client_idx);"));
        assert!(flat_fp.contains("next_client_entry.tcb.reply_thread=Some(current_idx);"));
        // No is_syscall check on the fastpath next client and no
        // deposit call anywhere in the fastpath.
        assert!(
            !flat_fp.contains("next_frame.rax==SYS_CALL")
                && !flat_fp.contains("next_frame.rax==33"),
            "the fastpath chained arm must not discriminate is_syscall (the F-IPC-1-4 anchor)"
        );
        assert!(
            !flat_fp.contains("ipc_deposit") && !flat_fp.contains("cap_transfer"),
            "the fastpath must carry no cap-deposit leg (the F-IPC-1-4 anchor)"
        );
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
        assert_eq!(
            sched_clears, 4,
            "expected 4 scheduler reply_thread clears (delete + 3 consumes), got {sched_clears}"
        );
        assert_eq!(
            mod_clears, 2,
            "expected 2 SYS_CALL stale-arm reply_thread clears, got {mod_clears}"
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
    #[test]
    fn f_ipc_1_6_fastpath_reply_leg_missing_reply_thread_check() {
        let fp = read_anchor(FASTPATH);
        let flat_fp = flat(&fp);
        // reply_owed consume exists.
        assert!(flat_fp.contains("current_entry.tcb.reply_owed.take()"));
        // Client checks exist — migrating + state + frame.
        assert!(flat_fp.contains("ifclient_entry.tcb.is_migrating"));
        assert!(flat_fp.contains("ifclient_entry.tcb.state!=ThreadState::BlockedOnReceive"));
        assert!(flat_fp.contains("iftx_frame.rax!=33&&tx_frame.rsi!=0"));
        // The missing check — reply_thread never compared to the
        // current (server) index anywhere in the fastpath.
        assert!(
            !flat_fp.contains("reply_thread==Some(current_idx)"),
            "the fastpath reply leg must lack the reply_thread==current check (the F-IPC-1-6 anchor)"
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
    #[test]
    fn f_ipc_1_7_queued_fault_forward_undeliverable() {
        let it = read_anchor(INTERRUPTS);
        let flat_it = flat(&it);
        // The fault message + the two arms.
        assert!(flat_it.contains("badge:0,words:["));
        assert!(flat_it.contains("ep.send(current_idx,msg,0)"));
        // Blocked arm → straight to the Faulted park, no unlink.
        assert!(flat_it.contains(
            "Some(crate::ipc::endpoint::SendResult::Blocked)=>{crate::sched::scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);true}"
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
        assert!(
            !frt_body.contains("prev_blocked") && !frt_body.contains("next_blocked"),
            "fault_reply_thread must not touch queue links (the F-IPC-1-7 anchor)"
        );
        assert!(
            !frt_body.contains("remove_thread_from_ipc_queues"),
            "fault_reply_thread must not unlink (the F-IPC-1-7 anchor)"
        );
    }

    /// F-IPC-1-8 — `take_ipc_wait_cancelled` lacks the
    /// `remove_thread_from_ipc_queues` backstop its siblings carry.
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
        assert!(
            !cancel_body.contains("remove_thread_from_ipc_queues"),
            "the cancel consume must lack the sibling unlink (the F-IPC-1-8 anchor)"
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
    #[test]
    fn f_ipc_1_9_pop_head_advance_writes_ungated() {
        let ep = read_anchor(ENDPOINT);
        let flat_ep = flat(&ep);
        // Ungated write sites: in pop_send/pop_recv the head-advance
        // writes `entry.tcb.prev_blocked = None` unconditionally.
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
        let ungated_write = pal_body
            .find("next_entry.tcb.prev_blocked=None;")
            .expect("already_locked head-advance write missing");
        let window = &pal_body[ungated_write.saturating_sub(400)..ungated_write];
        assert!(
            !window.contains("==Some(BlockedOn::Endpoint(self_handle))"),
            "the already_locked head advance is expected to be ungated (the F-IPC-1-9 anchor)"
        );
        // Same shape on the notification queue.
        let n = read_anchor(NOTIFICATION);
        let flat_n = flat(&n);
        let pw = flat_n
            .find("pubfnpop_wait(")
            .expect("pop_wait missing");
        let pw_body = &flat_n[pw..flat_n.len().min(pw + 4000)];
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
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-ipc-1 |"))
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
                next_row.starts_with("| audit-")
                    || next_row.starts_with("| a-")
                    || next_row.starts_with("| cap-")
                    || next_row.starts_with("| i")
                    || next_row.starts_with("| u")
                    || next_row.starts_with("| U")
                    || next_row.starts_with("| contrib")
                    || next_row.starts_with("| corr")
                    || next_row.starts_with("| sch")
                    || next_row.starts_with("| mem-")
                    || next_row.starts_with("| virt-")
                    || next_row.starts_with("| arch-")
                    || next_row.starts_with("| ulib-")
                    || next_row.starts_with("| boot-")
                    || next_row.starts_with("| comp-")
                    || next_row.starts_with("| ipc-"),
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
