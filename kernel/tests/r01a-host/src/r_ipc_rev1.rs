//! r_ipc_rev1 — ipc-rev-1 (review/ipc-1) pins: adversarial + fidelity
//! review of merged `a-ipc-corr` (corrective `43582a78`, merge
//! `ddb04d5a`) against `docs/audits/AUDIT-REPORT-IPC-1.md`, reviewed at
//! the integration tip `0d03d14f`. Review lanes never touch source —
//! these pins freeze post-review truth per the pin lifecycle:
//!   * verified-good fix shapes the corrective landed — the suspend /
//!     pre-block refuse on both edges (`q.current == Some(thread_idx)`
//!     in `suspend_thread`'s BlockedOn arm AND in `resume_thread`),
//!     the mark-preserving `Suspended` leg in `block_current`, the
//!     `unlink_ipc_waiter` post-hold unlink, `prepare_waiter`'s
//!     Suspended-or-cancelled refuse; the 2↔9 pending_send_error
//!     arm/consume symmetry across all eight SYS_CALL resume legs +
//!     SYS_SEND; the fastpath's badge provenance (`next_badge` →
//!     `target_rdi`), `next_is_call` pairing gate + cap-carrying
//!     refuse, and the reply-thread identity gate; the reply_thread
//!     consume census (mod 3 / sched 5 / fastpath 2); the fault arm's
//!     unlink-then-Faulted; the cancel consume's sibling unlink; the
//!     4+4+1 gated head-advance writes; the non-call double gate
//!     (door refuse + in-hold plan reject) with the documented-dead
//!     arm kept as drift-witness at the merge-note censuses; the
//!     is_migrating refuses + `push_send_front` restores; SYS_WAIT's
//!     r15 refuse + the fault-forward `badge: 0` provenance comment;
//!   * this review's findings' anchors — F-IPC-REV-1-1 (the fastpath
//!     chained pick's missing popped-client `generation + state ==
//!     BlockedOnSend` revalidation — the slowpath carries it at
//!     mod.rs's `filter(|peer| ...)` leg, the fastpath's own CALL
//!     delivery arm carries `state != BlockedOnReceive`, but
//!     `pop_send_already_locked` checks bound+dying only; latent —
//!     unreachable by construction today because `suspend_thread`'s
//!     sole caller is the door's pre-unlinked path and
//!     `prepare_waiter` refuses Suspended/cancelled at bind) and
//!     F-IPC-REV-1-2 (the named `docs/corr/A-IPC-1-CORRECTIVE.md`
//!     does not exist — claims live in the sidecar/ledger/pins);
//!   * the report's shape — REVISE verdict, 0c/0M/1m/2n cells,
//!     per-fix verdicts, residuals, evidence record — and the
//!     `| ipc-rev-1 |` ledger position + `| ipc` whitelist
//!     propagation + sidecar fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/ipc-rev-1.cmd.txt";
    const REPORT: &str = "docs/reviews/REV-IPC-1.md";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_ipc_corr.rs";
    const ABSENT_REPORT: &str = "docs/corr/A-IPC-1-CORRECTIVE.md";
    const SYS: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const NOTIF: &str = "kernel/src/ipc/notification.rs";
    const R_ARCH_R1: &str = "kernel/tests/r01a-host/src/r_arch_r1_corr.rs";
    const R_COMP: &str = "kernel/tests/r01a-host/src/r_comp_corr.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// F-IPC-1-1 (critical, verified landed) — the two-core TCB
    /// invariant holds by construction on every edge: `suspend_thread`
    /// refuses `BlockedOn* && q.current == Some(idx)` (a committed IPC
    /// is not suspendable inside its pre-block window); `resume_thread`
    /// refuses a still-`q.current` re-enqueue; `block_current` admits
    /// `Suspended` as a mark-preserving leg; `unlink_ipc_waiter` arms
    /// the post-hold CAP_SPACE unlink; `prepare_waiter` refuses
    /// Suspended-or-cancelled waiters; the SYS_TCB_SUSPEND door
    /// pre-unlinks before suspending (the sole `suspend_thread` call
    /// site in syscall/mod.rs).
    #[test]
    fn rev1_f_ipc_1_1_suspend_window_all_edges() {
        let sched = flat(&read_anchor(SCHED));
        assert_eq!(
            sched.matches("q.current==Some(thread_idx)").count(),
            // Re-aim (a-fp-corr): the timer drain's mutation leg now
            // carries the same consult — an event naming the still-
            // current thread defers its re-push instead of marking it.
            4,
            "the suspend/resume/pre-block/drain q.current refuse census drifted"
        );
        assert_eq!(
            sched.matches("unlink_ipc_waiter=true;").count(),
            1,
            "the settled-wait post-hold unlink arming moved"
        );
        // post-hold unlink sites: take_ipc_timeout,
        // take_ipc_object_destroyed, take_ipc_wait_cancelled (F-IPC-1-8),
        // suspend_thread's settled arm.
        assert_eq!(
            sched
                .matches("remove_thread_from_ipc_queues(thread_idx);")
                .count(),
            4,
            "a post-hold IPC-queue unlink was lost"
        );
        assert_eq!(
            sched.matches("s==ThreadState::Suspended").count(),
            1,
            "block_current's mark-preserving Suspended leg moved"
        );
        let ep = flat(&read_anchor(ENDPOINT));
        assert!(
            ep.contains("state==ThreadState::Suspended||"),
            "prepare_waiter no longer refuses Suspended"
        );
        assert!(
            ep.contains("ipc_wait_cancelled"),
            "prepare_waiter no longer refuses a cancelled waiter"
        );
        let sys = flat(&read_anchor(SYS));
        assert_eq!(
            sys.matches("remove_thread_from_ipc_queues(target_idx)").count(),
            1,
            "the SYS_TCB_SUSPEND door's pre-unlink moved"
        );
        assert_eq!(
            sys.matches("suspend_thread(").count(),
            1,
            "a second suspend_thread caller appeared — the pre-unlink bound needs re-proof"
        );
    }

    /// F-IPC-1-2 (major, verified landed) — pending_send_error
    /// arm/consume symmetry: 2 arm sites (SYS_RECV deposit failures)
    /// ↔ 9 consume sites (SYS_SEND + all eight SYS_CALL resume legs),
    /// each falling back to `read_volatile(&frame.rax)` on None — the
    /// fabricated word0 class is gone; the non-consuming
    /// `read_volatile` survivors (SYS_RECV + 3 REPLY_RECV legs) are
    /// unreachable for the flag (it arms only on send-side producers
    /// and every flag consume clears it).
    #[test]
    fn rev1_f_ipc_1_2_consume_symmetry() {
        let sys = flat(&read_anchor(SYS));
        assert_eq!(
            sys.matches("tcb.pending_send_error=Some(u64::MAX)").count(),
            2,
            "arm-site census drifted"
        );
        assert_eq!(
            sys.matches("tcb.pending_send_error.take()").count(),
            9,
            "consume-leg census drifted — a resume leg lost the take"
        );
        assert_eq!(
            sys.matches("None=>unsafe{core::ptr::read_volatile(&frame.rax)},")
                .count(),
            9,
            "the pending_send_error fallback census drifted"
        );
        // The consume order is flag-trio then take: the typed-error
        // legs precede the bare frame read in every block leg.
        for needle in [
            "ifipc_timed_out(){returnSYS_ERR_IPC_TIMEOUT;}",
            "ifipc_object_destroyed(){returnSYS_ERR_OBJECT_DESTROYED;}",
            "ifipc_wait_cancelled(){returnSYS_ERR_IPC_CANCELLED;}",
        ] {
            assert!(
                sys.matches(needle).count() >= 8,
                "consume trio leg dropped `{needle}`"
            );
        }
    }

    /// F-IPC-1-3/-1-4/-1-6/-1-12 (majors, verified landed) — the
    /// fastpath chained arm: sender-badge provenance
    /// (`next_badge = next_client_entry.tcb.ipc_badge` →
    /// `target_rdi`), `next_is_call = next_frame.rax == 33` pairing
    /// discrimination, the cap-carrying `next_has_caps` refuse
    /// pre-pop, the `is_migrating` refuse pre-pop, and the reply
    /// leg's `reply_thread != Some(current_idx)` identity gate with
    /// `reply_owed` restore on every refuse.
    #[test]
    fn rev1_f_ipc_1_3_1_4_1_6_fastpath_chained() {
        let fp = flat(&read_anchor(FASTPATH));
        for (needle, count) in [
            ("letnext_badge=next_client_entry.tcb.ipc_badge;", 1),
            ("target_rdi=next_badge;", 1),
            ("letnext_is_call=next_frame.rax==33;", 1),
            ("next_client_entry.tcb.is_migrating", 1),
            ("client_entry.tcb.reply_thread!=Some(current_idx)", 1),
        ] {
            assert_eq!(
                fp.matches(needle).count(),
                count,
                "fastpath chained-arm census drifted on `{needle}`"
            );
        }
        assert_eq!(
            fp.matches("ifnext_is_call{").count(),
            2,
            "the pairing + PI-donation is_call gates drifted"
        );
        assert_eq!(
            fp.matches("next_has_caps").count(),
            2,
            "the cap-carrying refuse (let + if) drifted"
        );
        // The chained arm refuses a cap-carrying send BEFORE the pop.
        let has_caps = fp.find("next_has_caps").expect("cap refuse gone");
        let pop = fp
            .find("pop_send_already_locked(next_client_idx,next_client_entry)")
            .expect("chained pop moved");
        assert!(
            has_caps < pop,
            "the cap refuse must precede the pop (pre-pop refuse order)"
        );
    }

    /// F-IPC-1-5 (major, verified landed) — the reply delivery
    /// consumes the client's reply link at every leg: census mod 3 /
    /// sched 5 / fastpath 2 (the 11th `reply_thread = None` is TCB
    /// init at sched/mod.rs, not a consume).
    #[test]
    fn rev1_f_ipc_1_5_reply_thread_consume_census() {
        let sys = flat(&read_anchor(SYS));
        let sched = flat(&read_anchor(SCHED));
        let fp = flat(&read_anchor(FASTPATH));
        assert_eq!(
            sys.matches("tcb.reply_thread=None;").count(),
            3,
            "slowpath reply_link consume census drifted"
        );
        assert_eq!(
            sched.matches("tcb.reply_thread=None;").count(),
            5,
            "scheduler-side reply_link consume census drifted"
        );
        assert_eq!(
            fp.matches("client_entry.tcb.reply_thread=None;").count(),
            2,
            "fastpath delivery-clear census drifted (no-next + chained)"
        );
        // The forged-reply class: both paths gate the reply target.
        assert!(
            sys.contains("tcb.reply_thread==Some(server_idx)"),
            "slowpath reply_thread==server gate moved"
        );
        assert!(
            fp.contains("client_entry.tcb.reply_thread!=Some(current_idx)"),
            "fastpath reply_thread==current gate moved"
        );
    }

    /// F-IPC-1-7/-1-8 (major + minor, verified landed) — the fault
    /// arm's `SendResult::Blocked` leg unlinks the just-queued node
    /// before the Faulted park (`remove_thread_from_ipc_queues`
    /// then `block_current(Faulted)`), `fault_reply_thread`'s
    /// pre-hold unlink + reply-field parity, and
    /// `take_ipc_wait_cancelled`'s sibling unlink.
    #[test]
    fn rev1_f_ipc_1_7_1_8_fault_and_cancel_unlink() {
        let intr = flat(&read_anchor(INTERRUPTS));
        assert_eq!(
            intr.matches("remove_thread_from_ipc_queues(current_idx);")
                .count(),
            1,
            "the fault Blocked arm's unlink moved"
        );
        // Adjacency: the unlink sits immediately before the Faulted
        // park (three Faulted parks exist file-wide — only the one
        // at :746 follows the fault-forward unlink).
        assert_eq!(
            intr.matches(
                "remove_thread_from_ipc_queues(current_idx);crate::sched::scheduler::block_current(crate::sched::tcb::ThreadState::Faulted);"
            )
            .count(),
            1,
            "the fault arm's unlink→Faulted adjacency broke"
        );
        // take_ipc_wait_cancelled carries the sibling unlink inside
        // its body — the four sched unlink sites cover timeout,
        // destroyed, cancelled, and the suspend settled arm.
        let sched = flat(&read_anchor(SCHED));
        let cancel = sched
            .find("fntake_ipc_wait_cancelled")
            .expect("take_ipc_wait_cancelled moved");
        let body_end = sched[cancel..]
            .find("pubfn")
            .map(|i| cancel + i)
            .unwrap_or(sched.len());
        let body = &sched[cancel..body_end];
        assert!(
            body.contains("remove_thread_from_ipc_queues(idx)"),
            "take_ipc_wait_cancelled lost its sibling unlink (F-IPC-1-8)"
        );
        assert!(
            body.contains("ipc_object_destroyed"),
            "take_ipc_wait_cancelled lost the symmetric flag clear (F-IPC-1-10)"
        );
    }

    /// F-IPC-1-9 (minor, verified landed) — all nine head-advance
    /// writes sit under `is_bound_here`: 4 `entry.tcb` + 4
    /// `next_entry.tcb` in endpoint, 1 in notification's pop_wait.
    #[test]
    fn rev1_f_ipc_1_9_gated_head_advances() {
        let ep = flat(&read_anchor(ENDPOINT));
        assert_eq!(
            ep.matches("is_bound_here(entry.tcb.blocked_on){entry.tcb.prev_blocked=None;")
                .count(),
            4,
            "an endpoint head-advance lost its bound gate"
        );
        assert_eq!(
            ep.matches("is_bound_here(next_entry.tcb.blocked_on){next_entry.tcb.prev_blocked=None;")
                .count(),
            4,
            "an already_locked head-advance lost its bound gate"
        );
        let nt = flat(&read_anchor(NOTIF));
        assert_eq!(
            nt.matches("is_bound_here(entry.tcb.blocked_on){entry.tcb.prev_blocked=None;")
                .count(),
            1,
            "notification pop_wait lost its bound gate"
        );
    }

    /// F-IPC-1-10/-1-11 (notes, verified landed at the merged
    /// disposition) — the non-call reply target is refused twice
    /// (door `!tx_is_call` → consumed + MAX; in-hold
    /// `f.rax != SYS_CALL` → Rejected) and the documented-dead arm
    /// survives as the merge-note's drift-witness: the twin-arm
    /// censuses are byte-exact (r14 out-ptr ×2, cap_slots[0] → r12
    /// ×2, `SYS_ERR_IPC_COPYOUT` write ×2, `if tx_frame.rax !=
    /// SYS_CALL` dead arm ×1) and endpoint-gone stays MAX-only ×2.
    #[test]
    fn rev1_f_ipc_1_10_1_11_noncall_gate_and_dead_arm() {
        let sys = flat(&read_anchor(SYS));
        for (needle, count) in [
            ("if!tx_is_call{", 1),
            ("iff.rax!=SYS_CALL{", 1),
            ("iftx_frame.rax!=SYS_CALL{", 1),
            ("lettx_out_ptr=tx_frame.r14;", 2),
            ("tx_frame.r12=cap_slots[0];", 2),
            ("tx_frame.rax=SYS_ERR_IPC_COPYOUT;", 2),
            ("None=>u64::MAX,", 2),
        ] {
            assert_eq!(
                sys.matches(needle).count(),
                count,
                "merge-note census drifted on `{needle}`"
            );
        }
        // No r14 echo survives on either reply arm.
        assert_eq!(
            sys.matches("tx_frame.r14=frame.r14").count(),
            0,
            "a server-r14 echo survives on a reply arm"
        );
    }

    /// F-IPC-1-12/-1-13 (minor + note, verified landed) — the
    /// slowpath chained filter restores a migrating next client via
    /// `push_send_front` (7 restore sites across the reply arms) and
    /// the fastpath refuses pre-pop; SYS_WAIT refuses `r15 != 0`
    /// (the deadline word is not wired); the fault-forward
    /// `badge: 0` carries its kernel-provenance comment.
    #[test]
    fn rev1_f_ipc_1_12_1_13_migration_wait_badge() {
        let sys = flat(&read_anchor(SYS));
        assert_eq!(
            sys.matches("ep.push_send_front(").count(),
            7,
            "a migrating-client push_send_front restore moved"
        );
        assert_eq!(
            sys.matches("with_tcb_mut(peer.idx,|tcb|tcb.is_migrating)")
                .count(),
            1,
            "the slowpath migrating next-client check moved"
        );
        assert!(
            sys.contains("SYS_WAIT:r15deadlineunsupported"),
            "the SYS_WAIT r15 refuse moved"
        );
        assert_eq!(
            sys.matches("frame.r15!=0").count(),
            2,
            "the r15 arg-gate census drifted"
        );
        let intr = flat(&read_anchor(INTERRUPTS));
        assert_eq!(
            intr.matches("badge:0,").count(),
            1,
            "the fault-forward badge:0 provenance moved"
        );
        let fp = flat(&read_anchor(FASTPATH));
        assert_eq!(
            fp.matches("next_client_entry.tcb.is_migrating").count(),
            1,
            "the fastpath migrating next-client refuse moved"
        );
    }

    /// This lane's findings' anchors — Re-aim (ipc-r1-corr):
    /// F-IPC-REV-1-1 resolved. The fastpath chained pick now revalidates
    /// the popped peer's `gen + state == BlockedOnSend` at the callsite
    /// (`arch/x86_64/syscall.rs`'s `.filter` arm beside the pop, same
    /// shape as the slowpath's mod.rs:4189 leg) — a stale candidate is
    /// skipped and the refusal defers delivery to the slowpath; a
    /// non-BlockedOnSend peer is never delivered to. The endpoint
    /// helper itself still gates bound+dying only — the gate lives at
    /// the consume site, exactly where the slowpath carries it.
    /// F-IPC-REV-1-2 resolved — the named report now exists.
    /// F-IPC-REV-1-3 discharged — r_ipc_corr still carries 16 tests
    /// and the restated cells agree with it.
    #[test]
    fn rev1_findings_anchors() {
        let ep_raw = read_anchor(ENDPOINT);
        let start = ep_raw
            .find("pub fn pop_send_already_locked")
            .expect("pop_send_already_locked moved");
        let end = ep_raw[start..]
            .find("\n    pub fn ")
            .map(|i| start + i)
            .expect("pop_send_already_locked tail missing");
        let body = flat(&ep_raw[start..end]);
        assert!(
            body.contains("is_bound_here(entry.tcb.blocked_on)"),
            "pop_send_already_locked lost its bound gate"
        );
        assert!(
            body.contains("entry.tcb.dying"),
            "pop_send_already_locked lost its dying gate"
        );
        // Re-aim (ipc-r1-corr): the state revalidation landed at the
        // callsite, not inside the helper — the helper still gates
        // bound+dying only, matching the slowpath's consume-site
        // placement.
        assert!(
            !body.contains("state==ThreadState::BlockedOnSend"),
            "pop_send_already_locked gained an in-helper state gate — \
             the callsite filter is the parity leg, not a second gate"
        );
        let sys = flat(&read_anchor(SYS));
        assert!(
            sys.contains("tcb.generation==peer.generation&&tcb.state==ThreadState::BlockedOnSend"),
            "the slowpath chained filter's gen+state revalidation moved"
        );
        assert_eq!(
            sys.matches("suspend_thread(").count(),
            1,
            "the F-IPC-REV-1-1 bound (sole door caller, pre-unlinked) changed — re-prove unreachability"
        );
        let fp = flat(&read_anchor(FASTPATH));
        assert!(
            fp.contains("state!=ThreadState::BlockedOnReceive"),
            "the fastpath CALL arm's receiver state gate moved"
        );
        // Re-aim (ipc-r1-corr): the callsite filter revalidates the
        // popped peer — gen + state == BlockedOnSend — and the
        // is_none leg refuses delivery back to the slowpath.
        assert!(
            fp.contains("next_client_entry.tcb.state==ThreadState::BlockedOnSend"),
            "F-IPC-REV-1-1 regressed — the fastpath chained pick lost \
             its popped-peer gen+state revalidation"
        );
        assert!(
            fp.contains("ifnext_client.is_none(){"),
            "the stale-candidate refusal leg moved"
        );
        // F-IPC-REV-1-2 resolved — the corrective report exists.
        // Re-aim (ipc-r1-corr): flips to exists().
        assert!(
            anchor_path(ABSENT_REPORT).exists(),
            "A-IPC-1-CORRECTIVE.md missing — F-IPC-REV-1-2 reopened"
        );
        // F-IPC-REV-1-3: the corrective's pin file carries 16 tests —
        // the restated cells (sidecar PINS + ledger row) now agree;
        // the commit subject stands as immutable history.
        let corr = read_anchor(CORR_PINS);
        assert_eq!(
            corr.matches("#[test]").count(),
            16,
            "r_ipc_corr test census drifted — the restated +16 cells' evidence"
        );
    }

    /// REVISE verdict, the 0c/0M/1m/2n severity cells, the three
    /// finding rows (minor + 2 nits), per-fix verdicts, residuals,
    /// and the evidence record.
    #[test]
    fn rev1_report_shape_and_findings() {
        let report = read_anchor(REPORT);
        for needle in [
            "# REV-IPC-1",
            "ipc-rev-1",
            "Verdict: **REVISE**",
            "0c/0M/1m/2n",
            "`43582a78`",
            "`ddb04d5a`",
            "`0d03d14f`",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        for section in [
            "## Claim-fidelity census",
            "## Evasion hunt",
            "## Suspend-window proof",
            "## Findings",
            "## Per-fix verdicts",
            "## Residuals carried forward",
            "## Evidence record",
        ] {
            assert!(report.contains(section), "report missing `{section}`");
        }
        for (id, sev) in [
            ("F-IPC-REV-1-1", "minor"),
            ("F-IPC-REV-1-2", "nit"),
            ("F-IPC-REV-1-3", "nit"),
        ] {
            let cell = format!("| {id} | {sev} |");
            assert!(
                report.contains(&cell),
                "finding {id} severity cell missing"
            );
            assert!(
                report.matches(id).count() >= 3,
                "finding {id} under-referenced (ghost)"
            );
        }
        for fix in [
            "F-IPC-1-1",
            "F-IPC-1-13",
            "VERIFIED",
            "Re-aim",
            "Recount",
            "gates",
        ] {
            assert!(report.contains(fix), "report missing disposition `{fix}`");
        }
    }

    /// The `| ipc-rev-1 |` row is the LAST row of `## U-ledger`
    /// (successor-family whitelist admits `| ipc` for the next
    /// ipc-* lane); the `| ipc` propagation landed in every
    /// U-ledger whitelist pin that was missing it (r_arch_r1_corr,
    /// r_comp_corr — `| i` already covered the rest); and the
    /// sidecar exists at the convention path carrying its fields.
    #[test]
    fn rev1_ledger_row_at_end_whitelist_propagation_and_sidecar() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| ipc-rev-1 |") )
            .expect("the ipc-rev-1 ledger row is missing");
        assert_eq!(
            rows.iter()
                .filter(|l| l.starts_with("| ipc-rev-1 |")) /* Re-aim (g24) */
                .count(),
            1,
            "ipc-rev-1 row duplicated"
        );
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
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| ulib-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| ipc") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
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
                    "an unexpected U-ledger row follows ipc-rev-1: {next_row:?}"
    );
        }
        let row = rows[pos];
        for needle in [
            "review/ipc-1",
            "review i-ipc-1:",
            "REV-IPC-1.md",
            "F-IPC-REV-1-1",
        ] {
            assert!(row.contains(needle), "ipc-rev-1 row missing `{needle}`");
        }
        // The | ipc propagation — every U-ledger whitelist pin that
        // lacked `| i`-coverage gained the family needle.
        for (path, name) in [
            (R_ARCH_R1, "r_arch_r1_corr"),
            (R_COMP, "r_comp_corr"),
        ] {
            let f = read_anchor(path);
            assert!(
                f.contains("starts_with(\"| ipc\")"),
                "{name} whitelist missing the propagated `| ipc` needle"
            );
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "ipc-rev-1",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: review/ipc-1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
            "REVISE",
            "0c/0M/1m/2n",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
