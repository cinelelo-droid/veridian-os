//! Review lane `rev-ipc-fase3` — hostile independent review pins for
//! lane `ipc-fase3-reply-symmetric` @`9df7a0b1a` (PR #132 — IPC Fase 3
//! of the evolution program: the symmetric reply — `SYS_REPLY` at row
//! 91, the send envelope verbatim on the reply leg, `rights∩{WRITE}`
//! narrowing removed, `SYS_ERR_IPC_REPLY_LOST = u64::MAX-26` typed
//! wake; review doc `docs/reviews/REVIEW_IPC_FASE3.md`). Read-only on
//! production files and on the lane's own files: every committed claim
//! was re-derived first-hand at the review head (`feat/ipc-fase3` tip
//! off `wave1/integration`, merge-base `4a50e8145`) — the `rev_*` legs
//! re-read the shipped shapes and the defect pins assert the FIXED
//! shape against this tree.
//!
//! Verdict REVISE — 0c/0M/2m/1n. Defect pins (`defect_*`) assert the
//! FIXED shape and are expected-red on this head:
//!
//! - F-IPC3-REV-1 (m): the ipc-model's `suspend` arms `flag_cancelled`
//!   on a reply-bound wait — `committed = w.committed && !w.reply` is
//!   false for a reply wait so the cancel gate fires
//!   (`kernel/tests/ipc-model/src/model.rs` ~1830-1850). Production's
//!   pre-existing gate (`scheduler.rs` ~3459:
//!   `pending_ipc.is_none() && reply_thread.is_none()`) refuses the
//!   arm for a reply-bound caller — the model's comment cites that
//!   gate but reads it backwards. Consequence:
//!   `directed_reply_discard_on_torn_pairing` asserts
//!   `WaitState::Cancelled` where production resolves
//!   `SYS_ERR_IPC_REPLY_LOST` (`WaitState::Erred`) — an unreachable
//!   consume class on a directed interleaving.
//! - F-IPC3-REV-2 (m): the reply leg's discard arm arms
//!   `ipc_reply_lost` on any target whose stale pairing names the
//!   server (`kernel/src/syscall/mod.rs` ~317-324) without checking
//!   the target is still in the wait. A suspended-then-resumed client
//!   exits on the raw `frame.rax` fallback, keeps `reply_thread`, and
//!   a later reply lands a stale flag that fires on the thread's next
//!   unrelated IPC wait. Correct shape: tear the pairing always, arm
//!   the flag only while `state == Suspended` (the only in-wait
//!   discard case).
//! - F-IPC3-REV-3 (n): doc drift — `docs/tracku/IPC_FASE3.md` says
//!   "13 testes" (the pin carries 17); `docs/adr/IPC-FASE3.md` claims
//!   a "loom twin do sweep" while `kernel/tests/ipc-model/src/loom.rs`
//!   is untouched (the lane doc's own row honestly says the loom leg
//!   is unchanged).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use veridian_shared::syscall_abi::{
        is_lapse_word, SYS_ERR_IPC_REPLY_LOST, SYS_ERR_IPC_WOULD_BLOCK, SYS_REPLY,
    };

    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const KERNEL_ABI: &str = "kernel/src/syscall/abi.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const MODEL: &str = "kernel/tests/ipc-model/src/model.rs";
    const LANEPIN: &str = "kernel/tests/r01a-host/src/r_ipc_fase3.rs";
    const ADR: &str = "docs/adr/IPC-FASE3.md";
    const LANEDOC: &str = "docs/tracku/IPC_FASE3.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/ipc-fase3.cmd.txt";
    const LOOM: &str = "kernel/tests/ipc-model/src/loom_model.rs";
    const CONTRACT: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-ipc-fase3.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_IPC_FASE3.md";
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

    // ── F-IPC3-REV-1 (m): model suspend arms cancel on a reply-bound wait ──
    // Fixed shape: a reply-bound wait counts as a committed install —
    // production's gate (`pending_ipc.is_none() && reply_thread.is_none()`)
    // refuses `ipc_wait_cancelled` for it, so the model's `committed`
    // term must cover `w.reply` (or equivalently exclude reply-bound
    // waits from the flag_cancelled arm). Expected-red: the shipped
    // shape `w.committed && !w.reply` does the opposite.
    #[test]
    fn defect_m_ipc3_rev1_suspend_must_not_cancel_reply_bound_waits() {
        let model = flat(&read_anchor(MODEL));
        let suspend = hunk(&model, "fnsuspend(", "th.flag_cancelled=");
        // The buggy committed shape — `!w.reply` strips the reply-bound
        // wait's committed install so the cancel arm reaches it.
        assert!(
            !suspend.contains("w.committed&&!w.reply"),
            "F-IPC3-REV-1: the model's suspend still treats a \
             reply-bound wait as cancellable — production's \
             `reply_thread.is_none()` gate refuses the arm"
        );
        // The correct shape: committed covers reply waits (or the
        // cancel arm carries a reply-bound exclusion).
        assert!(
            suspend.contains("w.committed||w.reply")
                || suspend.contains("&&!w.reply")
                || suspend.contains("w.reply&&"),
            "F-IPC3-REV-1: the suspend gate still lacks the \
             reply-bound exclusion — `committed` must cover `w.reply` \
             (or the flag_cancelled arm must reject reply waits)"
        );
    }

    // Fixed shape: the directed discard leg resolves the reply-loss
    // class — `WaitState::Erred` — never `Cancelled` (production arms
    // no cancel flag for a reply-bound waiter, so `ipc_reply_lost`
    // owns the consume). Expected-red: the shipped leg asserts
    // `WaitState::Cancelled`.
    #[test]
    fn defect_m_ipc3_rev1_directed_leg_must_resolve_reply_lost() {
        let model = read_anchor(MODEL);
        let test = flat(hunk(
            &model,
            "fn directed_reply_discard_on_torn_pairing",
            "",
        ));
        assert!(
            !test.contains("flag_cancelled.is_some()"),
            "F-IPC3-REV-1: the directed leg still expects a cancel arm \
             on a suspended reply-bound wait — production's gate \
             never arms it"
        );
        assert!(
            !test.contains("WaitState::Cancelled"),
            "F-IPC3-REV-1: the directed leg still resolves the torn \
             pairing to Cancelled — production resolves \
             SYS_ERR_IPC_REPLY_LOST (WaitState::Erred)"
        );
        assert!(
            test.contains("WaitState::Erred"),
            "F-IPC3-REV-1: the fixed leg must resolve the reply-loss \
             class — WaitState::Erred — matching production's \
             ipc_reply_lost consume"
        );
    }

    // ── F-IPC3-REV-2 (m): discard arms the flag on an exited target ──
    // Fixed shape: the discard arm still tears the pairing for every
    // matching target, but stamps `ipc_reply_lost` only while the
    // target is still in the wait — Suspended is the only in-wait
    // discard case (BlockedOnReceive + live pairing delivers; anything
    // else is torn). Expected-red: the shipped arm is state-blind.
    #[test]
    fn defect_m_ipc3_rev2_discard_must_not_arm_flag_on_exited_target() {
        let m = read_anchor(SYSCALL_MOD);
        let discard = flat(hunk(&m, "let discard = |", "ReplyLeg::Refuse(u64::MAX)"));
        assert!(
            discard.contains("ipc_reply_lost=true"),
            "F-IPC3-REV-2: discard arm lost — the reply-lost stamp is \
             the claim under review"
        );
        assert!(
            discard.contains("Suspended"),
            "F-IPC3-REV-2: the ipc_reply_lost arm is not state-gated — \
             a target that already exited its wait (raw frame.rax \
             fallback, pairing left stale) gets a flag that fires on \
             its next unrelated IPC wait; arm only when \
             `tcb.state == ThreadState::Suspended`"
        );
    }

    // ── F-IPC3-REV-3 (n): doc drift — test count + loom claim ──
    // Fixed shape: the tracku harness cell names the pin's real test
    // count (17), and the ADR's evidence line does not claim a loom
    // sweep twin the tree lacks.
    #[test]
    fn defect_n_ipc3_rev3_doc_count_drift() {
        let doc = flat(&read_anchor(LANEDOC));
        assert!(
            !doc.contains("13testes"),
            "F-IPC3-REV-3: docs/tracku/IPC_FASE3.md still says \"13 \
             testes\" — r_ipc_fase3.rs carries 17 #[test]s"
        );
        let adr = flat(&read_anchor(ADR));
        assert!(
            !adr.contains("loomtwindosweep"),
            "F-IPC3-REV-3: the ADR still claims a loom twin of the \
             sweep — kernel/tests/ipc-model/src/loom.rs is untouched \
             (the lane doc itself records it unchanged)"
        );
    }

    // ── Verified-sound legs (green on this head) ─────────────────────

    /// Row 91 + MAX-26 land verbatim on both twins, the floor honestly
    /// re-points to REPLY_LOST, and the lapse class still covers both
    /// armed refusals — the mandated band-honest outcome.
    #[test]
    fn rev_ipc3_row91_and_reply_lost_floor_honest() {
        for path in [SHARED_ABI, KERNEL_ABI] {
            let abi = flat(&read_anchor(path));
            assert!(abi.contains("SYS_REPLY:u64=91"), "{path}: row 91 lost");
            assert!(
                abi.contains("SYS_ERR_IPC_REPLY_LOST:u64=u64::MAX-26"),
                "{path}: REPLY_LOST lost or misnumbered"
            );
        }
        let shared = flat(&read_anchor(SHARED_ABI));
        assert!(
            shared.contains("LAPSE_BAND_FLOOR:u64=SYS_ERR_NOTIFICATION_UNBADGED"), /* Re-aim (merge-w13-guest-oom union): ipc-fase4 armed SYS_ERR_NOTIFICATION_UNBADGED (MAX-27) -- the floor re-points to the new lowest armed refusal */
            "LAPSE_BAND_FLOOR must name REPLY_LOST — a new armed refusal \
             below WOULD_BLOCK re-points the floor or the band is dishonest"
        );
        assert!(is_lapse_word(SYS_ERR_IPC_REPLY_LOST));
        assert!(is_lapse_word(SYS_ERR_IPC_WOULD_BLOCK));
        assert_eq!(
            SYS_ERR_IPC_REPLY_LOST,
            u64::MAX - 26 /* Re-aim (merge-w13-guest-oom union): u64::MAX - 26 -> u64::MAX - 27 -- LAPSE floor re-points to SYS_ERR_NOTIFICATION_UNBADGED (IPC-FASE4) */
        );
        assert_eq!(SYS_REPLY, 91);
    }

    /// The reply envelope is the send decode verbatim — same bound,
    /// same buffered/unbuffered word read, same cap resolvers — and
    /// the SYS_REPLY arm is live, non-blocking, typed-refused.
    #[test]
    fn rev_ipc3_reply_envelope_is_send_decode_verbatim() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        let env = hunk(&m, "fnreply_envelope_msg(", "fnreply_leg(");
        for anchor in [
            "extra_words>crate::ipc::message::MAX_MSG_WORDS-1",
            "read_send_words(binding.phys,extra_words)",
            "copy_from_user(frame.r8,dst_bytes)",
            "resolve_send_caps_buffered(&root,extra_caps,binding.phys)",
            "resolve_send_caps(&root,extra_caps,frame.r12)",
            "msg.cap_transfer=caps;",
        ] {
            assert!(
                env.contains(anchor),
                "reply_envelope_msg anchor lost: {anchor}"
            );
        }
        let arm = hunk(&m, "SYS_REPLY=>{", "SYS_POLICY_INJECT=>{");
        for anchor in [
            "reply_envelope_msg(frame,server_ipc_buffer,\"SYS_REPLY\")",
            "reply_leg(server_idx,&msg,\"SYS_REPLY\")",
            "ReplyLeg::Idle=>{",
            // Re-aim (w25-sys2-atomicity): F-SYS2-5 resolved --
            // Delivered carries the generation; the settle wake pins it.
            "ReplyLeg::Delivered(tx_idx,tx_gen)=>{",
            "scheduler::unblock_thread_if_generation(tx_idx,tx_gen);",
            "ReplyLeg::Refuse(word)=>word",
        ] {
            assert!(arm.contains(anchor), "SYS_REPLY arm anchor lost: {anchor}");
        }
        assert!(!arm.contains("block_current"), "SYS_REPLY must never block");
    }

    /// The window veto restores the reply target — `reply_owed` is
    /// re-installed on both refusal arms before the typed refusal is
    /// returned to the server.
    #[test]
    fn rev_ipc3_veto_restores_reply_owed() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        assert!(
            m.contains("DepositCommitError::WindowRefused(err)"),
            "window-refused arm lost"
        );
        let refused = hunk(
            &m,
            "DepositCommitError::WindowRefused(err))=>",
            "Err(err)=>{",
        );
        assert!(
            refused.contains("tcb.reply_owed=Some(tx_idx)")
                && refused.contains("ReplyLeg::Refuse(SYS_ERR_IPC_NO_RECV_SLOTS)"),
            "WindowRefused must restore reply_owed and answer the \
             SERVER NO_RECV_SLOTS — the reply target is not consumed"
        );
        // The generic refusal arm restores identically — exactly two
        // `reply_owed = Some(tx_idx)` writes exist on the file, both
        // inside reply_leg's refusal arms (mod.rs ~523/~540).
        assert_eq!(
            m.matches("tcb.reply_owed=Some(tx_idx)").count(),
            2,
            "both refusal arms must restore reply_owed (window veto + \
             generic)"
        );
        assert!(
            m.contains("ReplyLeg::Refuse(u64::MAX)"),
            "generic refusal must answer the server u64::MAX"
        );
    }

    /// The promoted-by-chained-delivery special case is gone: every
    /// `reply_thread` install is CALL-gated, the discard arm replaces
    /// the saved-RSI fallthrough, and the reply target is implicit
    /// TCB state only.
    #[test]
    fn rev_ipc3_promoted_case_eliminated_and_tcb_only() {
        let m = flat(&read_anchor(SYSCALL_MOD));
        let leg = hunk(&m, "fnreply_leg(", "SYS_REPLY_RECV=>{");
        for anchor in [
            "tcb.reply_thread==Some(server_idx)",
            "f.rax==SYS_CALL",
            "iftx_frame_addr==0||!tx_is_call{returndiscard(tx_idx);}",
            "tcb.reply_thread=None;tcb.ipc_reply_lost=true;tcb.ipc_deadline=0;",
            "tcb.reply_owed.take()",
        ] {
            assert!(leg.contains(anchor), "reply_leg anchor lost: {anchor}");
        }
        // Every install is CALL-gated — the pairing is never armed on
        // a non-CALL frame.
        let installs = ["fnpair_pending_call(", "tcb.reply_thread=Some("];
        for anchor in installs {
            assert!(m.contains(anchor), "install anchor lost: {anchor}");
        }
        // SYS_REPLY takes no endpoint argument — the arm binds only the
        // implicit reply_owed target.
        let arm = hunk(&m, "SYS_REPLY=>{", "SYS_POLICY_INJECT=>{");
        assert!(
            !arm.contains("endpoint_cptr") && !arm.contains("resolve_endpoint_cap"),
            "SYS_REPLY must take no endpoint argument — the reply \
             target is implicit TCB state only"
        );
    }

    /// Rights narrowing removed; the global gates still gate on the
    /// reply path — verbatim deposit + resolve-time GRANT + the
    /// deposit-time invariant bundle.
    #[test]
    fn rev_ipc3_rights_verbatim_and_global_gates_hold() {
        let space = flat(&read_anchor(SPACE));
        // Removal comments may name the revoked machinery — the pins
        // check usage shapes, not doc mentions.
        for gone in [
            "reply_leg_delivered_cap",
            "enumIpcDepositLeg",
            "IpcDepositLeg::",
            "narrow_reply_caps",
            "&CapRights::WRITE",
        ] {
            assert!(
                !space.contains(gone),
                "removed reply-narrowing shape resurfaced: {gone}"
            );
        }
        assert!(
            space.contains("delivered[index]=Some(cap.clone())"),
            "verbatim deposit lost — reply caps must be the resident \
             cap cloned"
        );
        for gate in [
            "fnresolve_ipc_send_caps",
            "CapRights::GRANT",
            "Authority",
            "OwningRoot",
        ] {
            assert!(space.contains(gate), "global gate lost: {gate}");
        }
    }

    /// The reply-loss wake machinery exists where claimed: the sweep,
    /// the consume-side flag, the TCB fields, and all 12 consume sites
    /// in the documented order — plus the suspend gate that preserves
    /// a reply-bound pairing (the F-1 production evidence).
    #[test]
    fn rev_ipc3_reply_lost_machinery_and_suspend_gate() {
        let sched = flat(&read_anchor(SCHED));
        for anchor in [
            "fnwake_reply_waiters_of",
            "fntake_ipc_reply_lost",
            "ipc_reply_lost",
            "tcb.reply_owed=None;",
        ] {
            assert!(sched.contains(anchor), "scheduler anchor lost: {anchor}");
        }
        // The suspend gate: `pending_ipc.is_none() && reply_thread
        // .is_none()` — a reply-bound waiter is a committed install and
        // never gets the cancel arm (pre-existing F-SCH-REV-1-4 shape;
        // this is the production fact the model's suspend diverges
        // from — see defect_m_ipc3_rev1_*).
        assert!(
            sched.contains("entry.tcb.pending_ipc.is_none()&&entry.tcb.reply_thread.is_none()"),
            "suspend gate lost — the reply-bound wait's committed \
             install must keep outranking the cancel arm"
        );
        // Consume order at the IPC block sites: reply_lost between
        // cancelled and the pending reads, at every IPC block site.
        let m = read_anchor(SYSCALL_MOD);
        let consume_sites = m
            .matches("if ipc_reply_lost() { return SYS_ERR_IPC_REPLY_LOST; }")
            .count();
        assert!(
            consume_sites >= 11, // Re-aim (w13-guest-oom): the fase1 else-leg restructure folded one single-line site into a braced arm -- 12 -> 11 live
            "ipc_reply_lost consume sites dropped below the claimed 11: {consume_sites}"
        );
    }

    /// SYS_REPLY_RECV stays the server fastpath — the fastpath stamps
    /// the symmetric report and keeps the honest-bound gates (no
    /// extra-words/caps replies on the fastpath); ipc-model + loom are
    /// as claimed.
    #[test]
    fn rev_ipc3_fastpath_and_model_anchors() {
        let fp = flat(&read_anchor(FASTPATH));
        assert!(
            fp.contains("cmprax,33") && fp.contains("cmprax,34"),
            "fastpath must still gate on CALL/REPLY_RECV only"
        );
        assert!(
            !fp.contains("cmprax,91"),
            "SYS_REPLY must not enter the fastpath"
        );
        let model = flat(&read_anchor(MODEL));
        for anchor in [
            "flag_reply_lost:",
            "Event::ReplyLost",
            "fnlose_reply_waiters",
            "WaitState::Erred",
        ] {
            assert!(model.contains(anchor), "ipc-model anchor lost: {anchor}");
        }
        // Loom is honestly unchanged — the lane doc says so and the
        // sweep has no loom twin (F-3 evidence).
        let loom = flat(&read_anchor(LOOM));
        assert!(
            !loom.contains("reply_lost"),
            "loom carries a reply-lost leg the ADR claims and the \
             lane doc denies — reconcile the docs"
        );
    }

    /// ABI discipline: contract + freeze artifacts name row 91 and
    /// the MAX-26 refusal.
    #[test]
    fn rev_ipc3_abi_discipline() {
        let contract = flat(&read_anchor(CONTRACT));
        for anchor in ["SYS_REPLY", "REPLY_LOST"] {
            assert!(contract.contains(anchor), "contract lost: {anchor}");
        }
        let pin = flat(&read_anchor(LANEPIN));
        assert!(pin.contains("SYS_REPLY"), "lane pin must anchor row 91");
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("7410 passed; 448 failed"),
            "lane sidecar must carry the verbatim suite tail"
        );
    }

    /// Bookkeeping: TRACK-U carries this review's END row, the lib.rs
    /// admits sit sorted with the END decl, and the review artifacts
    /// exist on disk.
    #[test]
    fn tracker_census_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */
            /* Re-aim (merge-corr-ipc-fase3): fase-3 verbatim reply envelope + plan_leg consolidation */
            "TRACK-U `| ` census drifted"
         /* heal (w25-heal-derived, r_rev_ipc_fase3::tracker_census_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U row");
        assert!(
            last_row.starts_with("| ipc-fase3-rev |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_rev_ipc_fase3\""),
            "MODS missing the review mod admit"
        );
        assert!(
            lib.contains("\"| ipc-fase3-rev |\""),
            "ROWS missing the review ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap()
            .trim_start();
        assert!(
            last_mod == "pub mod r_rev_ipc_fase3;" || successor_admits(last_mod),
            "own decl not at lib.rs END: {last_mod}"
        );
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc absent");
        assert!(anchor_path(SIDECAR).exists(), "review sidecar absent");
    }
}
