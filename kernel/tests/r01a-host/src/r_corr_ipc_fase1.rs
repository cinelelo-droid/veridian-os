// CORRECTIVE leg — lane `ipc-fase1` (the per-TCB IPC buffer +
// explicit receive window, decision A `SYS_ERR_IPC_NO_RECV_SLOTS` and
// its seven binding rules). Closes all seven findings of
// `docs/reviews/REVIEW_IPC_FASE1.md` (REVIEW PR #105 against impl
// head, REVISE 0c/2M/3m/2n) at `corr/ipc-fase1` merged over
// `rev/ipc-fase1` ∪ `wave1/integration`:
//
//   F-IPC1-REV-1 (M) — `ipc_deposit_commit_leg` consulted
//     `tcb.ipc_buffer` of the commit PEER on every arm, but the four
//     receive-path arms pass peer = the popped sender with
//     `deposit_root = Some(receiver root)` — the RECEIVER's declared
//     window was never consulted on popped-sender delivery. Fixed:
//     the leg now carries a `window_phys` window source; the wrappers
//     resolve it via `ipc_deposit_owner_window_phys` — the DEPOSIT
//     OWNER's binding (the current thread on `Some(root)` arms, the
//     receive-path rule), fetched under `CAP_SPACE` before the leg's
//     `THREADS[peer]` hold — and the leg consults the owner's window
//     vs the peer's `tcb.ipc_buffer` by `deposit_root` shape, always
//     re-read + revalidated inside the same `CAP_SPACE -> THREADS`
//     hold.
//   F-IPC1-REV-2 (M) — the reply leg's `WindowRefused` arm consumed
//     `reply_owed` (the take() upstream) without restoring it, while
//     the generic arm restored it — ADR rule 6 contradiction.
//     Fixed: `scheduler::with_tcb_mut(server_idx, |tcb| {
//     tcb.reply_owed = Some(tx_idx) })` restores it inside the
//     WindowRefused arm before the typed return.
//   F-IPC1-REV-3 (m) — commit-time `WindowRefused` collapsed to
//     `u64::MAX` catch-alls on the SYS_SEND deliver leg and the
//     SYS_RECV leg. Fixed: both legs discriminate
//     `DepositCommitError::WindowRefused(err)` — SYS_SEND requeues
//     the receiver and returns `SYS_ERR_IPC_NO_RECV_SLOTS`; SYS_RECV
//     stamps the refused sender's `pending_send_error` + unblocks it
//     and returns `SYS_ERR_IPC_NO_RECV_SLOTS` to the refusing caller.
//   F-IPC1-REV-4 (m) — `zero_buffer` was dead code and the ABI's
//     "reserved must be zero on bind" contract unenforced. Fixed:
//     `SYS_TCB_SET_IPC_BUFFER`'s bind arm calls
//     `ipc::buffer::zero_buffer(bound.phys)` under the same bind hold
//     before `mem::replace` installs the binding — the recv_* window
//     bytes are never stale user data at first consult.
//   F-IPC1-REV-5 (m) — `ipc_copyout_mitigate` wrote the label to RSI;
//     the contract + ADR bind RDX. Fixed: `frame.rdx =
//     message.info.label`.
//   F-IPC1-REV-6 (n) — the ADR and shared ABI claimed
//     `FrameObject.ipc_buffer_ref_count` gated reclaim. Fixed: both
//     name the shipped `any_ipc_buffer_binding` THREADS scan inside
//     `free_frame_object`/`reclaim_pins` (the binding itself is the
//     pin).
//   F-IPC1-REV-7 (n) — zero host coverage of deposit THROUGH a
//     declared window on the receive-path (owner) shape. Fixed:
//     `recv_side_deposit_lands_through_the_owner_window` +
//     `recv_side_deposit_window_refused_by_the_owner_window` in
//     `r_ipc_fase1.rs` drive `ipc_deposit_and_commit` with
//     `deposit_root = Some(receiver_root)` + the receiver as current,
//     asserting the declared landing slot and the `WindowRefused`
//     refusal.
//
// The review's seven `defect_*` pins assert the fixed shapes and are
// green; zero defect-test edits.
use crate::source_pins::read_anchor;
use crate::successor_admits;

const REVIEW_DOC: &str = "docs/reviews/REVIEW_IPC_FASE1.md";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
const SPACE: &str = "kernel/src/cap/space.rs";
const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
const BUFFER: &str = "kernel/src/ipc/buffer.rs";
const HELPERS: &str = "kernel/src/syscall/helpers.rs";
const ADR: &str = "docs/adr/IPC-FASE1.md";
const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
const LANE_PINS: &str = "kernel/tests/r01a-host/src/r_ipc_fase1.rs";
const LANE_DOC: &str = "docs/tracku/CORR_IPC_FASE1.md";
const SIDECAR: &str = "kernel/logs/solo-integration/corr-ipc-fase1.cmd.txt";

/// Whitespace-collapse — the review file's own needle convention.
fn flat(src: &str) -> String {
    src.chars().filter(|c| !c.is_whitespace()).collect()
}

/// F-IPC1-REV-1 — the commit leg carries the DEPOSIT OWNER's window
/// source: `ipc_deposit_commit_leg` has a `window_phys` parameter,
/// the wrappers resolve the owner's binding via
/// `ipc_deposit_owner_window_phys` keyed on `deposit_root.is_some()`
/// (the owner is the current thread on those arms), and the leg
/// consults the owner's window against the peer's own binding by
/// `owner_is_peer`.
#[test]
fn corr_rev1_owner_window_carried_into_the_leg() {
    let space = flat(&read_anchor(SPACE));
    let leg_at = space
        .find("fnipc_deposit_commit_leg")
        .expect("ipc_deposit_commit_leg");
    let sig_end = space[leg_at..]
        .find("->Result")
        .map(|i| leg_at + i)
        .unwrap_or(leg_at + 2500);
    let sig = &space[leg_at..sig_end + 250.min(2500)];
    assert!(
        sig.contains("window_phys:Option<PhysAddr>"),
        "the leg's window source is the owner window"
    );
    assert!(
        space.contains("fnipc_deposit_owner_window_phys("),
        "the owner-window resolver exists"
    );
    assert!(
        space
            .matches("ipc_deposit_owner_window_phys(deposit_root.is_some())")
            .count()
            >= 2,
        "both wrappers resolve the owner's window"
    );
    assert!(
        space.contains("current_thread_idx()")
            && space.contains(
                "with_tcb_mut(idx,|t|{t.ipc_buffer.map(|b|b.phys)})"
                    .replace(' ', "")
                    .as_str()
            ),
        "the resolver reads the OWNER's (current thread's) binding"
    );
    assert!(
        space.contains("letowner_window_phys=ifowner_is_peer")
            && space.contains("tcb.ipc_buffer.as_ref().map(|b|b.phys)")
            && space.contains("window_phys"),
        "the leg consults owner-vs-peer binding by deposit_root"
    );
    // The public wrappers keep their 6-argument signatures — the
    // review corpus's direct calls and impl-lane callers compile
    // unchanged.
    let send_sig_at = space
        .find("pubfnipc_deposit_and_commit")
        .expect("ipc_deposit_and_commit");
    let send_sig = &space[send_sig_at..send_sig_at + 1500];
    assert!(
        !send_sig[..send_sig.find("->Result").unwrap_or(1500)].contains("window_phys"),
        "the public wrapper signature is unchanged"
    );
}

/// F-IPC1-REV-2 — the reply leg's `WindowRefused` arm restores
/// `reply_owed` before the typed return: the reply target is NOT
/// consumed when the reply fails (ADR decision-A rule 6).
#[test]
fn corr_rev2_reply_leg_restores_reply_owed() {
    let m = flat(&read_anchor(SYSCALL_MOD));
    let leg = m
        .find("ipc_reply_deposit_and_commit(tx_idx")
        .expect("the reply leg");
    let after = &m[leg..];
    let refused = after
        .find("Err(crate::cap::space::DepositCommitError::WindowRefused(err))=>{")
        .expect("reply-leg WindowRefused arm");
    let arm = &after[refused..refused + 1800];
    let ret = arm
        .find("ReplyLeg::Refuse(SYS_ERR_IPC_NO_RECV_SLOTS)" /* Re-aim (merge-corr-ipc-fase3): refusal routed through shared ReplyLeg machinery */)
        .expect("typed return");
    assert!(
        arm[..ret].contains("reply_owed=Some(tx_idx)"),
        "reply_owed is restored inside the WindowRefused arm"
    );
    // The generic arm keeps its own restore shape.
    assert!(m.contains("tcb.reply_owed=Some(tx_idx)"));
}

/// F-IPC1-REV-3 — commit-time `WindowRefused` is typed on the SEND
/// deliver leg and the RECV leg: `DepositCommitError::WindowRefused`
/// discrimination lands at ≥4 sites (the leg's own raise + the three
/// syscall-side arms) in `syscall/mod.rs`, each returning
/// `SYS_ERR_IPC_NO_RECV_SLOTS`.
#[test]
fn corr_rev3_commit_window_refusal_is_typed() {
    let m = flat(&read_anchor(SYSCALL_MOD));
    assert!(
        m.matches("DepositCommitError::WindowRefused").count() >= 4,
        "WindowRefused discriminated at the send/recv commit sites"
    );
    // SYS_SEND deliver leg: restore the popped receiver + typed error.
    let send_leg = m
        .find("ipc_deposit_and_commit(receiver.idx")
        .expect("SYS_SEND deliver leg");
    let after = &m[send_leg..send_leg + 4000];
    let arm_at = after
        .find("Err(crate::cap::space::DepositCommitError::WindowRefused(err))")
        .expect("send-leg WindowRefused arm");
    let arm = &after[arm_at..arm_at + 1200];
    assert!(
        arm.contains("push_recv_front(receiver.idx)")
            && arm.contains("returnSYS_ERR_IPC_NO_RECV_SLOTS"),
        "refused deliver restores the receiver and types the error"
    );
    // SYS_RECV leg: the refused sender is stamped + unblocked, the
    // refusing caller returns the typed error.
    let recv_leg = m
        .find("ipc_deposit_and_commit(sender_idx,sender.generation,ThreadState::BlockedOnSend,Some(receiver_root)")
        .expect("SYS_RECV commit leg");
    let rafter = &m[recv_leg..recv_leg + 9000];
    let rarm_at = rafter
        .find("Err(crate::cap::space::DepositCommitError::WindowRefused(err))")
        .expect("recv-leg WindowRefused arm");
    let rarm = &rafter[rarm_at..rarm_at + 2000];
    assert!(
        rarm.contains("pending_send_error=Some(SYS_ERR_IPC_NO_RECV_SLOTS)")
            && rarm.contains("returnSYS_ERR_IPC_NO_RECV_SLOTS"),
        "the refused sender is stamped and the caller returns the typed error"
    );
}

/// F-IPC1-REV-4 — `zero_buffer` is live: the bind arm scrubs the
/// frame's `IpcBufferAbi` under the same bind hold before the
/// `mem::replace` installs the binding (the ABI's "reserved must be
/// zero on bind" contract).
#[test]
fn corr_rev4_bind_scrubs_the_buffer() {
    let m = flat(&read_anchor(SYSCALL_MOD));
    let buf = flat(&read_anchor(BUFFER));
    assert!(
        buf.contains("pubfnzero_buffer("),
        "zero_buffer exists in kernel/src/ipc/buffer.rs"
    );
    let bind_arm = m
        .find("resolve_ipc_buffer_frame(target_root.id,frame.rsi)")
        .expect("SYS_TCB_SET_IPC_BUFFER bind arm");
    let after = &m[bind_arm..bind_arm + 2000];
    let replace_at = after
        .find("core::mem::replace(&muttcb.ipc_buffer,binding)")
        .expect("the bind replace");
    assert!(
        after[..replace_at].contains("crate::ipc::buffer::zero_buffer(bound.phys)"),
        "the bind arm scrubs the buffer before the replace"
    );
}

/// F-IPC1-REV-5 — `ipc_copyout_mitigate` writes the label to RDX, the
/// register the contract + ADR bind for it.
#[test]
fn corr_rev5_mitigate_writes_label_to_rdx() {
    let helpers = flat(&read_anchor(HELPERS));
    assert!(
        helpers.contains("frame.rdx=message.info.label"),
        "the mitigate writes the label to RDX"
    );
    assert!(
        !helpers.contains("frame.rsi=message.info.label"),
        "the RSI label write is gone"
    );
}

/// F-IPC1-REV-6 — no stale `ipc_buffer_ref_count` claims: the ADR and
/// the shared ABI name `any_ipc_buffer_binding` (the THREADS binding
/// scan inside `free_frame_object`/`reclaim_pins`) as the reclaim
/// gate.
#[test]
fn corr_rev6_binding_scan_is_the_documented_pin() {
    let adr = read_anchor(ADR);
    let abi = read_anchor(SHARED_ABI);
    for (name, doc) in [("ADR", &adr), ("shared ABI", &abi)] {
        assert!(
            !doc.contains("ipc_buffer_ref_count"),
            "{name} still claims ipc_buffer_ref_count"
        );
        assert!(
            doc.contains("any_ipc_buffer_binding"),
            "{name} must name the THREADS binding scan"
        );
    }
}

/// F-IPC1-REV-7 — host coverage of deposit THROUGH a declared window
/// on the receive-path (owner) shape lives in the lane pin corpus:
/// `ipc_deposit_and_commit` driven with `deposit_root =
/// Some(receiver_root)` + the receiver as current asserts the
/// declared landing slot, and the refused-window leg returns
/// `WindowRefused`.
#[test]
fn corr_rev7_window_deposit_is_pinned() {
    let pin = read_anchor(LANE_PINS);
    assert!(pin.contains("recv_side_deposit_lands_through_the_owner_window"));
    assert!(pin.contains("recv_side_deposit_window_refused_by_the_owner_window"));
    assert!(pin.contains("ipc_deposit_and_commit("));
    assert!(pin.contains("Some(root_handle)"));
}

/// The review doc carries the corrective addendum recording all
/// seven closures under this lane.
#[test]
fn review_addendum_records_closure() {
    let doc = read_anchor(REVIEW_DOC);
    for needle in [
        "Corrective",
        "corr-ipc-fase1",
        "F-IPC1-REV-1",
        "F-IPC1-REV-2",
        "F-IPC1-REV-3",
        "F-IPC1-REV-4",
        "F-IPC1-REV-5",
        "F-IPC1-REV-6",
        "F-IPC1-REV-7",
        "Closed",
    ] {
        assert!(doc.contains(needle), "review addendum missing {needle}");
    }
}

/// TRACK-U `| ` census at the merged head: the last row is this
/// lane's (or a successor's own END append).
#[test]
fn tracker_census() {
    let tracker = read_anchor(TRACKER);
    let rows = tracker
        .lines()
        .filter(|line| line.starts_with("| "))
        .count();
    assert!(
        rows >= 
        625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
        /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-exp-revoke): merged-tip ledger census re-derived first-hand */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        "TRACK-U `| ` census drifted"
     /* heal (w25-heal-derived, r_corr_ipc_fase1::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    let last_row = tracker
        .lines()
        .filter(|line| line.starts_with("| "))
        .last()
        .expect("TRACK-U rows");
    assert!(
        last_row.starts_with("| corr-ipc-fase1 |") || successor_admits(last_row),
        "TRACK-U END row drifted: {last_row}"
    );
}

/// Bookkeeping: TRACK-U corr END row + amended impl/rev Evidence
/// cells, sorted MODS/ROWS inserts + END decl in lib.rs, lane doc +
/// sidecar, and the merged-tip census literals.
#[test]
fn evidence_and_bookkeeping() {
    let tracker = read_anchor(TRACKER);
    let corr_row = tracker
        .lines()
        .find(|l| l.starts_with("| corr-ipc-fase1 |"))
        .expect("corr END row");
    assert!(
        corr_row.contains("corr/ipc-fase1") && corr_row.contains("REVIEW_IPC_FASE1.md"),
        "corr END row names the branch + review doc"
    );
    for row_label in ["| ipc-fase1 |", "| rev-ipc-fase1 |"] {
        let row = tracker
            .lines()
            .find(|l| l.starts_with(row_label))
            .unwrap_or_else(|| panic!("missing {row_label}"));
        assert!(
            row.contains("correction landed via corr-ipc-fase1"),
            "{row_label} Evidence cell missing corr amendment"
        );
    }
    let lib = read_anchor(LIB);
    assert!(
        lib.contains("\"r_corr_ipc_fase1\""),
        "MODS missing the corr pin mod"
    );
    assert!(
        lib.contains("\"| corr-ipc-fase1 |\""),
        "ROWS missing the corr ledger admit"
    );
    let last_mod = lib
        .lines()
        .filter(|line| line.trim_start().starts_with("pub mod "))
        .last()
        .expect("lib.rs mod decls");
    assert!(
        last_mod == "pub mod r_corr_ipc_fase1;" || successor_admits(last_mod),
        "lib.rs END decl drifted"
    );
    // The merged-tip census literals ride the sidecar.
    let sidecar = read_anchor(SIDECAR);
    for needle in [
        "BASE:",
        "BRANCH: corr/ipc-fase1",
        "VERDICT: CLOSED",
        "GATES:",
        "158,670", // Re-aim (merge-exp-revoke): merged-tip kernel/src LoC, first-hand recount
        "17,898",  // Re-aim (merge-exp-revoke): merged-tip cap/ LoC
        "15,968",  // Re-aim (merge-exp-revoke): merged-tip space.rs LoC
        "corr-ipc-fase1",
    ] {
        assert!(sidecar.contains(needle), "sidecar missing {needle}");
    }
    let doc = read_anchor(LANE_DOC);
    for needle in ["F-IPC1-REV-1", "F-IPC1-REV-7", "REVISE"] {
        assert!(doc.contains(needle), "lane doc missing {needle}");
    }
}
