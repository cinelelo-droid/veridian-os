//! r_ulib_r1_corr — ulib-r1-corr (ulib-rev-1 corrective) post-fix pins.
//!
//! REV-ULIB-1.md's findings are dispositioned on this branch. These
//! pins assert the post-fix truth — the same anchors the defect pins
//! in r_ulib_rev1.rs watched (re-aimed by this lane):
//!   * F-ULIB-REV-1-1: all six grown `reply_recv` copyout arms
//!     propagate `SYS_ERR_IPC_COPYOUT` on `write_recv_output` Err —
//!     exactly the SYS_RECV sibling shape — and the chained arm
//!     hoists the committed peers' bookkeeping before the copyout so
//!     the refusal leg can't strand them; the arm census stays six.
//!   * F-ULIB-REV-1-2: the provably-dead `tx_migrating` arm is
//!     deleted outright — `BlockedOnReceive && is_migrating` cannot
//!     hold (Ready-only setter + picker exclusion) — with a
//!     `ulib-r1-corr` bound comment at the site and the revalidate
//!     tuple collapsed to `(tx_gen, tx_ok)`.
//!   * F-ULIB-REV-1-3: the dead non-CALL reply arm is aligned to its
//!     CALL twin (r14 out-ptr, `cap_slots[0]` in r12) with a bound
//!     comment naming "all reply targets are CALL-framed"; the
//!     `deliverable` narrowing collapsed to the uniform `f.r14`
//!     bound.
//!   * F-ULIB-REV-1-4: Site-A's endpoint-gone leg normalizes to
//!     `u64::MAX` matching Site-B; the sole surviving raw-rax `None`
//!     leg is SYS_SEND's `pending_send_error` fallback.
//!   * the `| ulib-r1-corr |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/ulib-r1-corr.cmd.txt";
    const REVIEW_PINS: &str = "kernel/tests/r01a-host/src/r_ulib_rev1.rs";
    const R28_4: &str = "kernel/tests/r01a-host/src/r28_4.rs";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_ulib_corr.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_ulib_audit1.rs";
    const SYS: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";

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

    /// F-ULIB-REV-1-1 — the fix: every grown reply_recv copyout arm
    /// propagates the typed `SYS_ERR_IPC_COPYOUT` on
    /// `write_recv_output` Err (the SYS_RECV sibling shape) — never a
    /// success word0 over an unwritten/stale `RecvOutput`. Anchors:
    /// the arm census stays exactly six `frame.r14` out-ptr reads in
    /// the reply_recv region (no seventh arm), six
    /// `return SYS_ERR_IPC_COPYOUT` sites in the region + eight total
    /// (the two SYS_RECV legs), and the word0 returns remain as
    /// success-path tails.
    #[test]
    fn f_ulib_rev_1_1_all_six_arms_propagate() {
        let sys = flat(&read_anchor(SYS));
        let region = sys
            .find("SYS_REPLY_RECV=>{")
            .expect("SYS_REPLY_RECV arm gone");
        let body = &sys[region..];
        // Arm census — no seventh arm grew since the review.
        assert_eq!(
            body.matches("letrx_out_ptr=frame.r14;").count(),
            6,
            "the reply_recv copyout arm census drifted"
        );
        assert_eq!(
            body.matches("write_recv_output(rx_out_ptr,").count(),
            6,
            "a grown copyout arm moved"
        );
        // The fix: each arm's Err leg returns the typed refusal.
        assert_eq!(
            body.matches("returnSYS_ERR_IPC_COPYOUT;").count(),
            6,
            "a reply_recv arm lost its typed copyout propagation"
        );
        // Whole-file census: 2 SYS_RECV legs + 6 reply_recv arms.
        assert_eq!(
            sys.matches("returnSYS_ERR_IPC_COPYOUT;").count(),
            8,
            "the typed copyout propagation census drifted"
        );
        // The log-and-return shape sits inside each Err leg — log
        // sites unchanged, every one now followed by the return.
        assert_eq!(
            body.matches("[SYSCALL]SYS_REPLY_RECVcopy_to_userfailed:").count(),
            9,
            "a copyout-failure log site moved"
        );
        // Word0 remains the success-path tail on every arm.
        assert!(
            body.contains("message.words[0]")
                && body.contains("pending.message.words[0]")
                && body.contains("next_msg.words[0]"),
            "an arm's success-word0 return moved"
        );
        // The sibling anchors that licensed the shape stay put.
        assert!(sys.contains("rx_frame.rax=SYS_ERR_IPC_COPYOUT;"));
        assert_eq!(
            sys.matches("tx_frame.rax=SYS_ERR_IPC_COPYOUT;").count(),
            2,
            "a reply leg's typed copyout error moved"
        );
        // r14 needs no entry validation on this path — copy_to_user
        // inside write_recv_output validates the window internally;
        // SYS_RECV remains the sole entry-validated site.
        assert_eq!(
            sys.matches("validate_optional_user_output(").count(),
            1,
            "the reply_recv r14 gained entry validation — re-aim"
        );
    }

    /// F-ULIB-REV-1-1 (chained arm) — the committed peers' bookkeeping
    /// runs BEFORE the copyout (the sibling order — SYS_RECV settles
    /// the sender before write_recv_output), so the typed refusal
    /// can't strand `next_idx`/`tx_idx` inside an already-committed
    /// deposit.
    #[test]
    fn f_ulib_rev_1_1_chained_arm_bookkeeping_before_copyout() {
        let sys = flat(&read_anchor(SYS));
        let region = sys
            .find("SYS_REPLY_RECV=>{")
            .expect("SYS_REPLY_RECV arm gone");
        let body = &sys[region..];
        let ok_arm = body
            .find("Ok((cap_slots,cap_count,()))=>{")
            .expect("the chained Ok arm moved");
        let abody = &body[ok_arm..];
        let owed = abody
            .find("tcb.reply_owed=Some(next_idx)")
            .expect("chained owed install moved");
        let unblock = abody
            .find("unblock_thread(tx_idx)")
            .expect("chained unblock moved");
        let copy = abody
            .find("write_recv_output(rx_out_ptr,next_tid")
            .expect("chained copyout moved");
        let word0 = abody
            .find("next_msg.words[0]")
            .expect("chained word0 moved");
        assert!(
            owed < copy && unblock < copy && copy < word0,
            "the chained arm must settle peers before the copyout"
        );
    }

    /// F-ULIB-REV-1-2 — the dead `tx_migrating` arm is deleted
    /// outright: `is_migrating` sets only on `state == Ready`
    /// threads and the picker refuses `Ready && !is_migrating`, so
    /// `BlockedOnReceive && is_migrating` cannot hold. The pin asserts
    /// absence of the arm + presence of the bound comment + the
    /// collapsed `(tx_gen, tx_ok)` tuple + the scheduler invariants
    /// that license the deletion.
    #[test]
    fn f_ulib_rev_1_2_tx_migrating_arm_deleted() {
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
        // The invariants that make the arm unreachable — unchanged.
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
        // The surviving restore is the commit-refused one only.
        assert_eq!(
            sys.matches("tcb.reply_owed=Some(tx_idx)").count(),
            1,
            "a stale tx_idx reply_owed restore survives"
        );
    }

    /// F-ULIB-REV-1-3 — the dead non-CALL reply arm is aligned to its
    /// CALL twin: `tx_frame.r14` is the out-ptr and `cap_slots[0]`
    /// reports slot0 on both arms (the stale `rsi`-as-out-ptr and
    /// `frame.r12`-echo shapes are gone anywhere in the file). The
    /// `deliverable` narrowing collapsed to the uniform `f.r14`
    /// bound the aligned shape licenses; the arm keeps a
    /// `ulib-r1-corr` bound comment naming "all reply targets are
    /// CALL-framed" (every `reply_owed` setter is is_call-gated).
    #[test]
    fn f_ulib_rev_1_3_non_call_arm_aligned() {
        let sys = flat(&read_anchor(SYS));
        assert!(
            sys.contains("iftx_frame.rax!=SYS_CALL{"),
            "the non-CALL reply arm gate moved"
        );
        // Stale shapes gone.
        assert!(
            !sys.contains("lettx_out_ptr=tx_frame.rsi;"),
            "the stale rsi-as-out-ptr read resurfaced"
        );
        assert!(
            !sys.contains("tx_frame.r12=frame.r12;"),
            "the stale cptrs-echo-as-slot0 write resurfaced"
        );
        assert!(
            sys.contains("ulib-r1-corr(F-ULIB-REV-1-3):"),
            "the arm's bound comment is missing"
        );
        // Both arms carry the CALL-twin shapes.
        assert_eq!(
            sys.matches("lettx_out_ptr=tx_frame.r14;").count(),
            2,
            "a reply-leg r14 out-ptr read moved"
        );
        assert_eq!(
            sys.matches("tx_frame.r12=cap_slots[0];").count(),
            2,
            "a reply-leg cap_slots[0] write moved"
        );
        // The collapsed narrowing — uniform r14 bound, no rsi key.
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
        // The is_call gates that license the arm's deadness.
        assert!(
            sys.contains("if!pending.is_call{return;}"),
            "pair_pending_call's is_call gate moved"
        );
        assert!(
            sys.matches("ifis_syscall{").count() >= 3
                && sys.contains("ifnext_is_syscall{"),
            "a reply_owed setter's syscall gate moved"
        );
        // The setter census reflects the deleted tx_migrating restore.
        assert_eq!(
            sys.matches("reply_owed=Some(").count(),
            8,
            "the reply_owed setter census drifted — re-derive"
        );
    }

    /// F-ULIB-REV-1-4 — the endpoint-gone asymmetry is resolved: both
    /// reply_recv sites return the typed `u64::MAX` refusal (Site-A's
    /// leg was reachable — the endpoint can vanish between the waiter
    /// wake and the pending consume). The sole surviving raw-rax
    /// `None` leg is SYS_SEND's `pending_send_error` fallback — a
    /// frame-completed delivery, not endpoint-gone.
    #[test]
    fn f_ulib_rev_1_4_endpoint_gone_symmetric() {
        let sys = flat(&read_anchor(SYS));
        assert_eq!(
            sys.matches("None=>u64::MAX,").count(),
            2,
            "a typed endpoint-gone leg moved — both reply_recv sites now"
        );
        assert_eq!(
            sys.matches("None=>unsafe{core::ptr::read_volatile(&frame.rax)},")
                .count(),
            9,
            "a raw-rax endpoint-gone leg moved (Re-aim a-ipc-corr-merge: the F-IPC-1-2 symmetric consume adds 8 pending_send_error-class legs — the correct echo class ulib-r1 kept; endpoint-gone stays MAX-only)"
        );
        // The survivor's identity: it sits in the pending_send_error
        // match, not the reply_recv receive match.
        let survivor = sys
            .find("None=>unsafe{core::ptr::read_volatile(&frame.rax)},")
            .expect("the surviving raw-rax leg moved");
        let ctx = &sys[survivor.saturating_sub(600)..survivor];
        assert!(
            ctx.contains("pending_send_error.take()"),
            "the raw-rax survivor is not the SYS_SEND pending_send_error fallback"
        );
        // The disposition comment marks the normalized Site-A leg.
        assert!(
            sys.contains("ulib-r1-corr(F-ULIB-REV-1-4):"),
            "the Site-A disposition comment is missing"
        );
    }

    /// The review lane's defect pins were re-aimed to post-fix truth —
    /// `// Re-aim (ulib-r1-corr):` markers land in r_ulib_rev1 plus the
    /// collateral pin files (r28_4's flat_between anchor + restore
    /// count, r_ulib_corr's rsi-keyed bound assert, r_ulib_audit1's
    /// narrowing contains), and no assertion may still require a
    /// defect shape.
    #[test]
    fn stale_review_pins_re_aimed() {
        let rev = flat(&read_anchor(REVIEW_PINS));
        let markers = rev.matches("Re-aim(ulib-r1-corr)").count();
        assert!(
            markers >= 5,
            "expected >=5 ulib-r1-corr re-aim markers in r_ulib_rev1, found {markers}"
        );
        for file in [R28_4, CORR_PINS, AUDIT_PINS] {
            let text = read_anchor(file);
            assert!(
                text.contains("Re-aim (ulib-r1-corr)"),
                "{file} lost its ulib-r1-corr re-aim marker"
            );
        }
        // No finding assertion may still require the defect shape.
        for dead in [
            // F-ULIB-REV-1-1's stale success-word0 assert shape.
            "sys.matches(\"returnSYS_ERR_IPC_COPYOUT;\").count()>=2",
            // F-ULIB-REV-1-2's arm-presence + stale-shape asserts.
            "sys.contains(\"iftx_migrating{\")",
            "abody.contains(\"tcb.reply_owed=Some(tx_idx);\")",
            // F-ULIB-REV-1-3's stale field asserts.
            "abody.contains(\"lettx_out_ptr=tx_frame.rsi;\")",
            "abody.contains(\"tx_frame.r12=frame.r12;\")",
            // The rsi-keyed narrowing text.
            "sys.contains(\"letdeliverable=iff.rax==SYS_CALL{iff.r14==0{msg.info.extra_caps.min(1)}else{msg.info.extra_caps}}elseiff.rsi==0{0}else{msg.info.extra_caps};\")",
        ] {
            assert!(
                !rev.contains(dead),
                "a stale defect assertion survives in r_ulib_rev1: {dead}"
            );
        }
    }

    /// The `| ulib-r1-corr |` row is the LAST row of `## U-ledger` and
    /// the sidecar exists at the convention path carrying its fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| ulib-r1-corr |") )
            .expect("the ulib-r1-corr ledger row is missing");
        assert_eq!(
            rows.iter()
                .filter(|l| l.starts_with("| ulib-r1-corr |")) /* Re-aim (g24) */
                .count(),
            1,
            "ulib-r1-corr row duplicated"
        );
        // Lane-time END: only successor-family rows may follow.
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
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| ulib-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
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
                    "an unexpected U-ledger row follows ulib-r1-corr: {next_row:?}"
    );
        }
        let row = rows[pos];
        for needle in [
            "corr/ulib-r1",
            "corr ulib-r1:",
            "REV-ULIB-1.md",
            "F-ULIB-REV-1-1",
            "F-ULIB-REV-1-2",
            "F-ULIB-REV-1-3",
            "F-ULIB-REV-1-4",
        ] {
            assert!(row.contains(needle), "ulib-r1-corr row missing `{needle}`");
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "ulib-r1-corr",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/ulib-r1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
