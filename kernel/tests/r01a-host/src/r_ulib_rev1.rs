//! r_ulib_rev1 — ulib-rev-1 (review/ulib-1) pins: adversarial +
//! fidelity review of merged `a-ulib-corr` (corrective `ac1529a7`,
//! merge `63eb70b1`). Review lanes never touch source — these pins
//! freeze post-review truth per the pin lifecycle:
//!   * verified-good invariants the corrective landed — the badge
//!     census (every receiver-visible badge write sources the
//!     sender's minted badge), the two grown full-`write_recv_output`
//!     copyouts, the pending-consume wake order, the deposited-count
//!     narrowing + CALL-leg r14 struct write, the libveridian decode
//!     fixes and the generation-domain bound;
//!   * this review's findings' anchors — F-ULIB-REV-1-1 (the six arms
//!     return a success word0 over an unwritten `RecvOutput` on
//!     copyout failure), F-ULIB-REV-1-2 (the dead `tx_migrating` arm's
//!     pre-fix wake shape), F-ULIB-REV-1-3 (the dead non-CALL reply
//!     arm's rsi-as-out-ptr + cptrs-echo-as-slot0), F-ULIB-REV-1-4
//!     (the Site-A/Site-B endpoint-gone asymmetry);
//!   * the report's shape and the `| ulib-rev-1 |` ledger position —
//!     the successor-family whitelist admits `| ulib-` for the next
//!     ulib-* lane (prior lanes' pins untouched per the review-lane
//!     convention).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/ulib-rev-1.cmd.txt";
    const REPORT: &str = "docs/reviews/REV-ULIB-1.md";
    const SYS: &str = "kernel/src/syscall/mod.rs";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const SYSCALLS: &str = "libveridian/src/syscalls.rs";
    const LOADER: &str = "init/src/loader.rs";
    const UNSAFE_INV: &str = "docs/ring0/UNSAFE_INVENTORY.md";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";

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

    /// F-ULIB-REV-1-1 — the six grown reply_recv copyout arms
    /// log-and-continue on `write_recv_output` Err then return the
    /// message word0 (a success shape over an unwritten/stale
    /// RecvOutput). Anchors: exactly six `frame.r14` out-ptr reads in
    /// the reply_recv region, ≥8 `copy_to_user failed` sites, the word0
    /// returns on each arm, and the sibling contrast — SYS_RECV's typed
    /// propagation + the reply legs' `SYS_ERR_IPC_COPYOUT` writes +
    /// `validate_optional_user_output` present exactly once (SYS_RECV
    /// only — the reply_recv r14 is never entry-validated).
    #[test]
    fn rev1_f_ulib_rev_1_1_copyout_failure_returns_success_word0() {
        let sys = flat(&read_anchor(SYS));
        let region = sys
            .find("SYS_REPLY_RECV=>{")
            .expect("SYS_REPLY_RECV arm gone");
        let body = &sys[region..];
        assert_eq!(
            body.matches("letrx_out_ptr=frame.r14;").count(),
            6,
            "a reply_recv copyout arm lost its r14 out-ptr read"
        );
        // Re-aim (a-ipc-corr): F-IPC-1-11 deleted the non-CALL
        // reply arm — its copyout-failure log site went with it
        // (8 → 7); the remaining sites all stand.
        assert!(
            body.matches("[SYSCALL]SYS_REPLY_RECVcopy_to_userfailed:").count() >= 7,
            "a copyout-failure log site moved"
        );
        // Each arm's Err leg continues to a success-shaped word0.
        assert!(
            body.contains("message.words[0]")
                && body.contains("pending.message.words[0]")
                && body.contains("next_msg.words[0]"),
            "an arm's success-word0 return moved"
        );
        // The sibling contract: typed error propagation.
        assert!(
            sys.matches("returnSYS_ERR_IPC_COPYOUT;").count() >= 2,
            "SYS_RECV's typed copyout propagation moved"
        );
        assert!(
            sys.contains("rx_frame.rax=SYS_ERR_IPC_COPYOUT;"),
            "the CALL fastpath's typed copyout error moved"
        );
        assert_eq!(
            sys.matches("tx_frame.rax=SYS_ERR_IPC_COPYOUT;").count(),
            1,
            "the reply leg's typed copyout error moved (Re-aim a-ipc-corr: non-CALL arm deleted)"
        );
        // r14 is entry-validated on SYS_RECV only — never on the six arms.
        assert_eq!(
            sys.matches("validate_optional_user_output(").count(),
            1,
            "the reply_recv r14 gained entry validation — re-aim"
        );
    }

    /// F-ULIB-REV-1-2 — the `tx_migrating` reply-leg arm carries the
    /// pre-fix wake shape (bare `block_current`, raw `frame.rax`
    /// resume, no pending consume) and is provably unreachable:
    /// `is_migrating` sets only on `state == Ready` threads
    /// (scheduler.rs's source-ready gate) and the picker refuses
    /// `!is_migrating`, so `BlockedOnReceive && is_migrating` can't
    /// hold.
    #[test]
    fn rev1_f_ulib_rev_1_2_tx_migrating_arm_dead() {
        let sys = flat(&read_anchor(SYS));
        assert!(sys.contains("iftx_migrating{"), "the tx_migrating arm moved");
        let arm = sys
            .find("iftx_migrating{")
            .expect("tx_migrating arm gone");
        let abody = &sys[arm..(arm + 3000).min(sys.len())];
        for needle in [
            "tcb.reply_owed=Some(tx_idx);",
            "block_current(ThreadState::BlockedOnReceive)",
            "returnunsafe{core::ptr::read_volatile(&frame.rax)};",
        ] {
            assert!(abody.contains(needle), "tx_migrating arm's `{needle}` moved");
        }
        // Unreachability invariant: is_migrating ⇒ Ready-only setter +
        // the pick filter excludes migrating threads.
        let sched = flat(&read_anchor(SCHED));
        assert!(
            sched.contains("entry.tcb.state!=ThreadState::Ready")
                && sched.contains("\"threadisnotasource-readymigrationcandidate\""),
            "the Ready-only migration precondition moved"
        );
        assert!(
            sched.contains("entry.tcb.state==ThreadState::Ready&&!entry.tcb.is_migrating"),
            "the picker's is_migrating exclusion moved"
        );
    }

    /// F-ULIB-REV-1-3 — the unreachable `tx_frame.rax != SYS_CALL`
    /// reply arm keeps two stale field shapes the corrective fixed on
    /// its CALL twin: `rsi` (a data-input register) read as the out
    /// pointer, and `frame.r12` (the server's cptrs_ptr input) echoed
    /// as the target's slot0. Unreachability: every `reply_owed`
    /// setter is is_call/is_syscall-gated (pair_pending_call's early
    /// return, the `if is_syscall` gates, `next_is_syscall`).
    /// Re-aim (a-ipc-corr): F-IPC-1-11 DELETED the non-CALL arm
    /// outright — the door refuses a non-call reply target
    /// (consume + MAX) and the plan closure rejects a swapped
    /// frame, so the stale-field shapes (rsi-as-out-ptr, the
    /// r12 cptrs echo) are gone with the arm, not just repaired.
    #[test]
    fn rev1_f_ulib_rev_1_3_non_call_reply_arm_stale() {
        let sys = flat(&read_anchor(SYS));
        assert!(
            !sys.contains("iftx_frame.rax!=SYS_CALL{"),
            "the non-CALL reply arm still exists — F-IPC-1-11 deletes it"
        );
        // The refuse anchors that replaced it.
        assert!(sys.contains("if!tx_is_call{"), "the door's non-CALL refuse missing");
        assert!(sys.contains("f.rax!=SYS_CALL"), "the plan-closure reject missing");
        // The stale-field shapes the REV flagged are gone with it.
        assert!(!sys.contains("lettx_out_ptr=tx_frame.rsi;"), "stale rsi-as-out-ptr survives");
        assert!(!sys.contains("tx_frame.r12=frame.r12;"), "stale cptrs-echo survives");
        // The CALL twin's honest shapes beside it.
        assert!(
            sys.contains("lettx_out_ptr=tx_frame.r14;"),
            "the CALL arm's r14 out-ptr moved"
        );
        assert!(
            sys.contains("tx_frame.r12=cap_slots[0];"),
            "the CALL arm's cap_slots[0] write moved"
        );
        // The is_call gates that make the arm dead.
        assert!(
            sys.contains("if!pending.is_call{return;}"),
            "pair_pending_call's is_call gate moved"
        );
        assert!(
            sys.matches("ifis_syscall{").count() >= 3
                && sys.contains("ifnext_is_syscall{"),
            "a reply_owed setter's syscall gate moved"
        );
        assert_eq!(
            sys.matches("reply_owed=Some(").count(),
            9,
            "the reply_owed setter census drifted — re-derive"
        );
    }

    /// F-ULIB-REV-1-4 — the pre-existing endpoint-gone asymmetry
    /// between the two grown arms: Site-A `None => read_volatile`
    /// (raw rax = SYS_REPLY_RECV=34 as word0) vs Site-B's typed
    /// `None => u64::MAX`.
    #[test]
    fn rev1_f_ulib_rev_1_4_endpoint_gone_asymmetry() {
        let sys = flat(&read_anchor(SYS));
        // Re-aim (a-ipc-corr): F-IPC-1-2's symmetric consume ran the
        // eight SYS_CALL resume legs through the shared take()
        // shape — each carries the same raw-frame fallback tail, so
        // the site count grew 2 → 10 legitimately (Site-A +
        // SYS_RECV's own still among them).
        assert_eq!(
            sys.matches("None=>unsafe{core::ptr::read_volatile(&frame.rax)},")
                .count(),
            10,
            "the Site-A raw-rax endpoint-gone leg moved (incl. SYS_RECV's own)"
        );
        assert_eq!(
            sys.matches("None=>u64::MAX,").count(),
            1,
            "the Site-B typed endpoint-gone leg moved"
        );
    }

    /// Verified-good: the full badge-provenance census — every
    /// receiver-visible badge write sources the sender's minted badge
    /// (7 rdi writes + 2 struct stamps + 4 requeue stamps + the
    /// endpoint mint), and no arm sources `ipc_message.badge`, the
    /// receiver's own cap badge on the wrong channel, or a cptr echo.
    #[test]
    fn rev1_verified_good_badge_census() {
        let sys = flat(&read_anchor(SYS));
        for (needle, count) in [
            ("frame.rdi=message.badge;", 2),
            ("frame.rdi=pending.message.badge;", 3),
            ("frame.rdi=next_msg.badge;", 1),
            ("rx_frame.rdi=endpoint_cap.badge;", 1),
            ("delivered.badge=endpoint_cap.badge;", 2),
            ("tcb.ipc_badge=endpoint_cap.badge;", 4),
        ] {
            assert_eq!(
                sys.matches(needle).count(),
                count,
                "badge-provenance census drifted on `{needle}`"
            );
        }
        let ep = flat(&read_anchor(ENDPOINT));
        assert!(
            ep.contains("msg.badge=badge;") && ep.contains("entry.tcb.ipc_badge=badge;"),
            "the endpoint mint moved"
        );
        assert!(
            !sys.contains("ipc_message.badge"),
            "a delivery arm re-sourced the always-0 ipc_message.badge"
        );
        // The CALL pending install carries the provenance + is_call.
        assert_eq!(
            sys.matches("is_call:true,").count(),
            1,
            "the sole is_call:true install moved"
        );
    }

    /// Verified-good: the two grown copyout arms write the committed
    /// deposit through `write_recv_output`/`_to_vspace` (full struct —
    /// sender_tid + message + cap_slots + cap_count), and the wake /
    /// pending-consume arms run take → pair → copyout → word0 with the
    /// volatile fallback only after `take_pending_ipc` returned None.
    #[test]
    fn rev1_verified_good_grown_copyouts_and_wake_consume() {
        let sys = flat(&read_anchor(SYS));
        assert_eq!(
            sys.matches("write_recv_output(rx_out_ptr,").count(),
            6,
            "a grown copyout arm moved"
        );
        // Re-aim (a-ipc-corr): the non-CALL arm's vspace copyout
        // is deleted (F-IPC-1-11) — the CALL arm's remains.
        assert!(
            sys.matches("write_recv_output_to_vspace(tx_vspace,").count() >= 1,
            "a reply-leg vspace copyout moved"
        );
        for site in [
            "write_recv_output(rx_out_ptr,next_tid,&next_msg,&cap_slots,cap_count,)",
            "write_recv_output(rx_out_ptr,sender_tid,&message,&cap_slots,cap_count,)",
            "write_recv_output(rx_out_ptr,sender_tid,&pending.message,",
        ] {
            assert!(sys.contains(site), "copyout site `{site}` moved");
        }
        // Wake consume ordering: take < pair < copyout < word0 <
        // volatile fallback, inside the reply_recv region.
        let region = sys.find("SYS_REPLY_RECV=>{").expect("SYS_REPLY_RECV gone");
        let body = &sys[region..];
        for needle in ["tcb.take_pending_ipc()", "pair_pending_call(&pending,"] {
            assert!(
                body.matches(needle).count() >= 3,
                "a pending-consume site `{needle}` moved"
            );
        }
        let take = body
            .find("tcb.take_pending_ipc()")
            .expect("wake take_pending_ipc gone");
        let pair = body
            .find("pair_pending_call(&pending,")
            .expect("wake pair_pending_call gone");
        assert!(take < pair, "take→pair ordering broke");
        // The commit leg disarms the armed deadline under the same hold.
        let space = flat(&read_anchor(SPACE));
        assert!(
            space.contains("tcb.ipc_deadline=0;"),
            "the commit leg's deadline disarm moved"
        );
    }

    /// Verified-good: the reply-leg narrowing + CALL struct write +
    /// the libveridian/init width fixes.
    #[test]
    fn rev1_verified_good_narrowing_and_width_fixes() {
        let sys = flat(&read_anchor(SYS));
        // Re-aim (a-ipc-corr): the deliverable narrows to the
        // register-reportable slot iff the client carries no r14
        // struct pointer — the non-CALL rsi arm is deleted.
        assert!(
            sys.contains("letdeliverable=iff.r14==0{msg.info.extra_caps.min(1)}else{msg.info.extra_caps};"),
            "the deliverable narrowing closure moved"
        );
        assert_eq!(
            sys.matches("tx_frame.r9=cap_countasu64;").count(),
            1,
            "the deposited-count r9 report moved"
        );
        // libveridian: claim returns the generation; setup_queue
        // returns Ok(ret) with the slot surfaced via `out`.
        let calls = flat(&read_anchor(SYSCALLS));
        for needle in [
            "assert!(namespace<256,",
            "assert!(id<(1<<48),",
            "Ok(generation)",
        ] {
            assert!(calls.contains(needle), "syscalls `{needle}` moved");
        }
        // init: the DDENV generation is bounded into the u32 domain.
        let loader = flat(&read_anchor(LOADER));
        assert!(
            loader.contains("u32::try_from(generation)"),
            "the generation u32-domain bound moved"
        );
        // The plan closure's unsafe frame read is guarded by the
        // frame-identity check immediately above it — anchor on the
        // guard's error string, then the read must follow within the
        // comment block's span.
        let guard = sys
            .find("\"replytargetframemovedbeforeIPCcommit\"")
            .expect("the frame-identity guard moved");
        let before = &sys[(guard.saturating_sub(500))..guard];
        let after = &sys[guard..];
        let read = after
            .find("letf=unsafe{&*(tcb.syscall_frameas*constSyscallFrame)};")
            .expect("the plan-closure frame read moved");
        assert!(
            before.contains("tcb.syscall_frame!=tx_frame_addr||tcb.syscall_frame==0")
                && read < 1200,
            "the plan-closure frame read lost its identity guard"
        );
    }

    /// The audit-pin re-aims are equal-or-greater strength: the
    /// re-aimed `r_ulib_audit1` pins assert post-fix truth at the same
    /// anchors (per-arm badge-source counts, ordering assertions,
    /// absence assertions on every defect marker) — no pin still
    /// asserts a defect's presence.
    #[test]
    fn rev1_re_aimed_audit_pins_strength() {
        let audit = flat(&read_anchor(
            "kernel/tests/r01a-host/src/r_ulib_audit1.rs",
        ));
        for needle in [
            "frame.rdi=endpoint_cap.badge",
            "delivered.badge=endpoint_cap.badge",
            "take_pending_ipc",
            "write_recv_output",
        ] {
            assert!(audit.contains(needle), "re-aimed audit pin `{needle}` moved");
        }
        // The defect markers the base asserted on are gone from source.
        let sys = flat(&read_anchor(SYS));
        for gone in [
            "badge:tcb.ipc_message.badge",
            "NOusercopy",
            "Ok((_,_,is_syscall))=>is_syscall,",
        ] {
            assert!(
                !sys.contains(gone),
                "defect marker `{gone}` resurfaced in mod.rs"
            );
        }
        // Recount + unsafe attribution: the inventory names the added
        // unsafe; R0_14 carries the merge-chronology recount honesty.
        let inv = flat(&read_anchor(UNSAFE_INV));
        let r0 = flat(&read_anchor(R0_14));
        assert!(
            inv.contains("replytarget") || inv.contains("syscall_frame") || inv.contains("a-ulib-corr"),
            "the +1 unsafe attribution moved"
        );
        assert!(
            r0.contains("143,970") || r0.contains("143970"),
            "the hop-(xviii) merge-boundary recount moved"
        );
    }

    /// No-ghost findings: the report's severity cells, finding ids,
    /// census, per-fix dispositions, residuals and evidence record are
    /// internally consistent — every id the table files appears in the
    /// evidence record, and every audit fix carries a verdict.
    #[test]
    fn rev1_report_shape_and_no_ghost() {
        let report = read_anchor(REPORT);
        assert!(report.contains("# REV-ULIB-1"), "report title moved");
        assert!(report.contains("ulib-rev-1"), "lane id moved");
        assert!(report.contains("Verdict: **REVISE**"), "verdict line moved");
        assert!(report.contains("0c/0M/1m/3n"), "severity counts moved");
        assert!(
            report.contains("`ac1529a7`") && report.contains("`63eb70b1`"),
            "the reviewed commits moved"
        );
        for section in [
            "## Badge-provenance census",
            "## Findings",
            "## Per-fix verdicts",
            "## Residuals carried forward",
            "## Evidence record",
        ] {
            assert!(report.contains(section), "report missing `{section}`");
        }
        let rflat = flat(&report);
        assert!(
            rflat.contains("findingsarereported,neverfixed"),
            "the review-lane convention line moved"
        );
        for (id, sev) in [
            ("F-ULIB-REV-1-1", "minor"),
            ("F-ULIB-REV-1-2", "note"),
            ("F-ULIB-REV-1-3", "note"),
            ("F-ULIB-REV-1-4", "note"),
        ] {
            let cell = format!("| {id} | {sev} |");
            assert!(report.contains(&cell), "finding {id} severity cell missing");
            assert!(
                report.matches(id).count() >= 3,
                "finding {id} under-referenced (ghost)"
            );
        }
        for fix in [
            "F-ULIB-1-1", "F-ULIB-1-2", "F-ULIB-1-3", "F-ULIB-1-4",
            "F-ULIB-1-5", "F-ULIB-1-6", "F-ULIB-1-7", "F-ULIB-1-8",
            "Re-aimed audit pins", "Recount", "TCG", "Evasion hunt",
        ] {
            assert!(report.contains(fix), "report missing disposition `{fix}`");
        }
    }

    /// The `| ulib-rev-1 |` row is the LAST row of `## U-ledger`
    /// (successor-family whitelist admits `| ulib-` for the next
    /// ulib-* lane) and the sidecar exists at the convention path
    /// carrying its fields.
    #[test]
    fn rev1_ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| ulib-rev-1 |"))
            .expect("the ulib-rev-1 ledger row is missing");
        assert_eq!(
            rows.iter()
                .filter(|l| l.starts_with("| ulib-rev-1 |"))
                .count(),
            1,
            "ulib-rev-1 row duplicated"
        );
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
                    || next_row.starts_with("| comp-")
                    || next_row.starts_with("| ulib-"),
                "an unexpected U-ledger row follows ulib-rev-1: {next_row:?}"
            );
        }
        let row = rows[pos];
        assert!(row.contains("REV-ULIB-1.md"), "the row lost its report link");
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "ulib-rev-1",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: review/ulib-1",
            "SCOPE:",
            "VERDICT:",
            "REVISE",
            "0c/0M/1m/3n",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }
    }
}
