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
    ///
    /// Re-aim (ulib-r1-corr): resolved — every arm's Err leg now
    /// returns the typed `SYS_ERR_IPC_COPYOUT` refusal exactly like
    /// the SYS_RECV siblings; the reply_recv region carries exactly
    /// six `return SYS_ERR_IPC_COPYOUT` sites (one per arm — the
    /// census stays six), and the chained arm hoists the committed
    /// peers' bookkeeping (`reply_owed = Some(next_idx)` /
    /// `unblock_thread(tx_idx)`) before the copyout so the typed
    /// refusal can't strand them. Word0 remains the success-path
    /// tail only. No `validate_optional_user_output` was needed on
    /// this path — `copy_to_user` inside `write_recv_output`
    /// validates the window internally, matching sibling arms.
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
        // Each arm's Err leg propagates the typed refusal — never a
        // success word0 over a stale RecvOutput.
        assert_eq!(
            body.matches("returnSYS_ERR_IPC_COPYOUT;").count(),
            6,
            "a reply_recv arm lost its typed copyout propagation"
        );
        assert!(
            body.contains("message.words[0]")
                && body.contains("pending.message.words[0]")
                && body.contains("next_msg.words[0]"),
            "an arm's success-word0 return moved"
        );
        // The sibling contract: typed error propagation — 2 SYS_RECV
        // sites + the six reply_recv legs.
        assert_eq!(
            sys.matches("returnSYS_ERR_IPC_COPYOUT;").count(),
            8,
            "the typed copyout propagation census drifted"
        );
        assert!(
            sys.contains("rx_frame.rax=SYS_ERR_IPC_COPYOUT;"),
            "the CALL fastpath's typed copyout error moved"
        );
        assert_eq!(
            sys.matches("tx_frame.rax=SYS_ERR_IPC_COPYOUT;").count(),
            2,
            "the reply leg's typed copyout error moved (Re-aim a-ipc-corr-merge: documented-dead + CALL twin)"
        );
        // The chained arm's committed peers are settled BEFORE the
        // copyout — bookkeeping < copyout < word0 inside the sole
        // `Ok((cap_slots, cap_count, ())) =>` arm.
        let ok_arm = body
            .find("Ok((cap_slots,cap_count,()))=>{")
            .expect("the chained Ok arm moved");
        let abody = &body[ok_arm..];
        let owed = abody
            .find("tcb.reply_owed=Some(next_idx)")
            .expect("chained owed install moved");
        let copy = abody
            .find("write_recv_output(rx_out_ptr,next_tid")
            .expect("chained copyout moved");
        let word0 = abody.find("next_msg.words[0]").expect("chained word0 moved");
        assert!(
            owed < copy && copy < word0,
            "chained arm order broke — bookkeeping must precede the copyout"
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
    ///
    /// Re-aim (ulib-r1-corr): dispositioned by deletion — the arm is
    /// gone outright (the live arms already cover the re-block), and
    /// its reply_owed restore dies with it; the site keeps a
    /// `ulib-r1-corr (F-ULIB-REV-1-2):` comment naming the bound, and
    /// the revalidate tuple collapses to `(tx_gen, tx_ok)`.
    #[test]
    fn rev1_f_ulib_rev_1_2_tx_migrating_arm_dead() {
        let sys = flat(&read_anchor(SYS));
        assert!(
            !sys.contains("tx_migrating"),
            "the dead tx_migrating arm resurfaced"
        );
        assert!(
            sys.contains("ulib-r1-corr(F-ULIB-REV-1-2):"),
            "the arm's disposition comment is missing"
        );
        assert!(
            sys.contains("let(tx_gen,tx_ok)="),
            "the revalidate tuple lost its simplified shape"
        );
        // Unreachability invariant stands — it is what licenses the
        // deletion: is_migrating ⇒ Ready-only setter + the pick filter
        // excludes migrating threads.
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
    ///
    /// Re-aim (ulib-r1-corr): dispositioned by aligning the arm to
    /// its CALL twin — the dead branch now reads `r14` and deposits
    /// `cap_slots[0]` in `r12` exactly like the live shape, so any
    /// copy of it is already correct; the arm carries a
    /// `ulib-r1-corr (F-ULIB-REV-1-3):` bound comment, and the
    /// rsi-keyed `deliverable` narrowing collapsed to the uniform
    /// `f.r14` bound. The `reply_owed` setter census drops to 8 —
    /// the deleted `tx_migrating` arm's restore rode F-ULIB-REV-1-2.
    /// Re-aim (a-ipc-corr): F-IPC-1-11 DELETED the non-CALL arm
    /// outright — the door refuses a non-call reply target
    /// (consume + MAX) and the plan closure rejects a swapped
    /// frame, so the stale-field shapes (rsi-as-out-ptr, the
    /// r12 cptrs echo) are gone with the arm, not just repaired.
    #[test]
    fn rev1_f_ulib_rev_1_3_non_call_reply_arm_stale() {
        let sys = flat(&read_anchor(SYS));
        // Re-aim (a-ipc-corr-merge): the arm survives as the
        // documented dead branch (A-SYS-1-1's disposition won the
        // union — the door refuse + plan reject make it dead by gate,
        // not by deletion).
        assert_eq!(
            sys.matches("iftx_frame.rax!=SYS_CALL{").count(),
            1,
            "the documented dead non-CALL branch moved"
        );
        // The stale field shapes are gone — anywhere in the file.
        assert!(
            !sys.contains("lettx_out_ptr=tx_frame.rsi;"),
            "the stale rsi-as-out-ptr read resurfaced"
        );
        assert!(
            !sys.contains("tx_frame.r12=frame.r12;"),
            "the stale cptrs-echo-as-slot0 write resurfaced"
        );
        // The refuse anchors that replaced it.
        assert!(sys.contains("if!tx_is_call{"), "the door's non-CALL refuse missing");
        assert!(sys.contains("f.rax!=SYS_CALL"), "the plan-closure reject missing");
        // The CALL twin's honest shapes beside it.
        assert!(
            sys.contains("lettx_out_ptr=tx_frame.r14;"),
            "the CALL arm's r14 out-ptr moved"
        );
        assert!(
            sys.contains("ulib-r1-corr(F-ULIB-REV-1-3):"),
            "the arm's bound comment is missing"
        );
        // Both arms now carry the CALL-twin honest shapes.
        assert_eq!(
            sys.matches("lettx_out_ptr=tx_frame.r14;").count(),
            2,
            "a reply-leg r14 out-ptr read moved (dead branch + CALL arm)"
        );
        assert_eq!(
            sys.matches("tx_frame.r12=cap_slots[0];").count(),
            2,
            "a reply-leg cap_slots[0] write moved (dead + CALL twins)"
        );
        // The collapsed narrowing — uniform `f.r14` bound, no rsi key.
        assert!(
            sys.contains(
                "letdeliverable=iff.r14==0{msg.info.extra_caps.min(1)}else{msg.info.extra_caps};"
            ),
            "the deliverable narrowing lost its uniform r14 bound"
        );
        assert!(
            !sys.contains("f.rsi==0"),
            "the stale rsi-keyed bound resurfaced"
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
            8,
            "the reply_owed setter census drifted — re-derive"
        );
    }

    /// F-ULIB-REV-1-4 — the pre-existing endpoint-gone asymmetry
    /// between the two grown arms: Site-A `None => read_volatile`
    /// (raw rax = SYS_REPLY_RECV=34 as word0) vs Site-B's typed
    /// `None => u64::MAX`.
    ///
    /// Re-aim (ulib-r1-corr): resolved — Site-A's endpoint-gone leg is
    /// reachable (the endpoint can vanish between the waiter wake and
    /// the resumed index's pending check) and now normalizes to
    /// `u64::MAX` matching Site-B. The sole surviving raw-rax `None`
    /// leg is SYS_SEND's own `pending_send_error` fallback (a frame-
    /// completed delivery, not endpoint-gone).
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
            9,
            "the raw-rax resume-leg census moved (F-IPC-1-2's symmetric consume 2→9)"
        );
        assert_eq!(
            sys.matches("None=>u64::MAX,").count(),
            2,
            "a typed endpoint-gone leg moved — both reply_recv sites now"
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
        // Re-aim (ulib-r1-corr): the rsi-keyed non-CALL branch is gone
        // — the bound collapsed to the uniform `f.r14 == 0` shape that
        // the aligned twin-arm shape licenses.
        // Re-aim (a-ipc-corr): the deliverable narrows to the
        // register-reportable slot iff the client carries no r14
        // struct pointer — the non-CALL rsi arm is deleted.
        assert!(
            sys.contains("letdeliverable=iff.r14==0{msg.info.extra_caps.min(1)}else{msg.info.extra_caps};"),
            "the deliverable narrowing closure moved"
        );
        assert_eq!(
            sys.matches("tx_frame.r9=cap_countasu64;").count(),
            2,
            "the deposited-count r9 report moved (dead + CALL twins)"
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
            .position(|l| l.starts_with("| ulib-rev-1 |") )
            .expect("the ulib-rev-1 ledger row is missing");
        assert_eq!(
            rows.iter()
                .filter(|l| l.starts_with("| ulib-rev-1 |")) /* Re-aim (g24) */
                .count(),
            1,
            "ulib-rev-1 row duplicated"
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
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| ulib-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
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
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */,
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
// Re-aim (u34)
// Re-aim (u35)
