// CORRECTIVE leg — lane `ipc-fase3-corr` (IPC Fase 3 corrective:
// the symmetric reply). Closes all three findings of
// `docs/reviews/REVIEW_IPC_FASE3.md` (REVIEW PR #136 against impl
// head `feat/ipc-fase3` @`9df7a0b1a` — PR #132, REVISE
// 0c/0M/2m/1n) at `corr/ipc-fase3` branched off `rev/ipc-fase3`
// fused with `wave1/integration` @`149f2e06b` (merge `0c3deb4f6`):
//
//   F-IPC3-REV-1 (m) — model fidelity: `suspend` armed
//     `flag_cancelled` on a reply-bound wait because `committed =
//     w.committed && !w.reply` stripped the install, where
//     production's gate (`pending_ipc.is_none() &&
//     reply_thread.is_none()`, scheduler.rs ~3459) refuses the arm.
//     Fixed IN THE MODEL (production is sound): `committed` now
//     covers `w.reply` (`w.committed || w.reply`), and the directed
//     torn-pairing leg resolves `WaitState::Erred`
//     (`SYS_ERR_IPC_REPLY_LOST` owns the consume) — never
//     `Cancelled`, no `flag_cancelled` arm.
//   F-IPC3-REV-2 (m) — the reply leg's discard arm stamped
//     `ipc_reply_lost` state-blind: a suspended-then-resumed client
//     exits its wait on the raw `frame.rax` fallback, keeps
//     `reply_thread`, and a later reply landed a stale flag firing
//     on the thread's next unrelated IPC wait. Fixed: the pairing
//     still tears for every matching target, but the loss wake arms
//     only while `state == ThreadState::Suspended` — the only
//     in-wait discard case (a live BlockedOnReceive target
//     revalidates and delivers above). The model's discard arm
//     gained the same `run == Suspended` gate.
//   F-IPC3-REV-3 (n) — doc drift: `docs/tracku/IPC_FASE3.md` said
//     "13 testes" (the pin carries 17) and `docs/adr/IPC-FASE3.md`
//     claimed a "loom twin do sweep" the tree lacks. Fixed: the
//     harness cell names 17 testes and the ADR records the loom
//     leg is unchanged (queue+commit model, no pairing — sem twin
//     do sweep).
//
// Zero edits to `r_rev_ipc_fase3.rs` — its four `defect_*` pins
// assert the FIXED shapes and flip green purely through the
// re-aimed model/production/doc cells.

use crate::source_pins::{anchor_path, read_anchor};
use crate::successor_admits;

const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
const SCHED: &str = "kernel/src/sched/scheduler.rs";
const MODEL: &str = "kernel/tests/ipc-model/src/model.rs";
const ADR: &str = "docs/adr/IPC-FASE3.md";
const LANEDOC: &str = "docs/tracku/IPC_FASE3.md";
const LANE_SIDECAR: &str =
    "kernel/logs/solo-integration/ipc-fase3.cmd.txt";
const REVIEW_DOC: &str = "docs/reviews/REVIEW_IPC_FASE3.md";
const REV_PINS: &str = "kernel/tests/r01a-host/src/r_rev_ipc_fase3.rs";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
const SIDECAR: &str =
    "kernel/logs/solo-integration/corr-ipc-fase3.cmd.txt";
const LANE_DOC: &str = "docs/tracku/IPC_FASE3_CORR.md";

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
        rest[1..]
            .find("fn ")
            .map(|i| i + 1)
            .unwrap_or(rest.len())
    } else {
        rest.find(end_marker).unwrap_or(rest.len())
    };
    &rest[..end]
}

/// F-IPC3-REV-1: the model's `suspend` treats a reply-bound wait as
/// a committed install — `committed` covers `w.reply`, matching
/// production's `reply_thread.is_none()` gate which refuses the
/// cancel arm for a paired waiter.
#[test]
fn corr_rev1_model_suspend_covers_reply_bound_waits() {
    let model = flat(&read_anchor(MODEL));
    let suspend = hunk(&model, "fnsuspend(", "th.flag_cancelled=");
    assert!(
        !suspend.contains("w.committed&&!w.reply"),
        "F-IPC3-REV-1 regression: the model's suspend still strips \
         the reply-bound wait's committed install"
    );
    assert!(
        suspend.contains("w.committed||w.reply"),
        "F-IPC3-REV-1: `committed` must cover `w.reply` — a \
         reply-bound wait is a committed install"
    );
    // The production gate the model mirrors is untouched.
    let sched = flat(&read_anchor(SCHED));
    assert!(
        sched.contains(
            "entry.tcb.pending_ipc.is_none()&&entry.tcb.reply_thread.is_none()"
        ),
        "suspend gate lost — the reply-bound wait's committed \
         install must keep outranking the cancel arm"
    );
}

/// F-IPC3-REV-1 (directed leg): the torn-pairing discard resolves
/// the reply-loss class — `WaitState::Erred`, matching production's
/// `ipc_reply_lost` consume — never `Cancelled`, and no
/// `flag_cancelled` is ever armed on the reply-bound waiter.
#[test]
fn corr_rev1_directed_leg_resolves_reply_lost() {
    let model = read_anchor(MODEL);
    let test = flat(hunk(&model, "fn directed_reply_discard_on_torn_pairing", ""));
    assert!(
        !test.contains("flag_cancelled.is_some()"),
        "F-IPC3-REV-1 regression: the directed leg still expects a \
         cancel arm on a suspended reply-bound wait"
    );
    assert!(
        !test.contains("WaitState::Cancelled"),
        "F-IPC3-REV-1 regression: the directed leg still resolves \
         the torn pairing to Cancelled"
    );
    assert!(
        test.contains("WaitState::Erred"),
        "F-IPC3-REV-1: the directed leg must resolve \
         WaitState::Erred — production's ipc_reply_lost consume"
    );
}

/// F-IPC3-REV-2: the discard arm tears the pairing for every
/// matching target but stamps `ipc_reply_lost` (and disarms the
/// armed deadline) only while the target is still parked in the
/// wait — `Suspended` is the only in-wait discard case. Exactly
/// one flag stamp exists inside the arm.
#[test]
fn corr_rev2_discard_stamp_gated_on_suspended() {
    let m = read_anchor(SYSCALL_MOD);
    let discard = flat(hunk(&m, "let discard = |", "ReplyLeg::Refuse(u64::MAX)"));
    assert!(
        discard.contains(
            "iftcb.state==ThreadState::Suspended{tcb.reply_thread=None;\
             tcb.ipc_reply_lost=true;tcb.ipc_deadline=0;}"
        ),
        "F-IPC3-REV-2: the loss wake must arm only inside the \
         Suspended arm — pairing tear + flag + deadline disarm"
    );
    assert!(
        discard.contains("else{tcb.reply_thread=None;}"),
        "F-IPC3-REV-2: the pairing must still tear for a matching \
         target that already left the wait — `reply_thread = None` \
         unconditional across the state split"
    );
    assert_eq!(
        discard.matches("ipc_reply_lost=true").count(),
        1,
        "F-IPC3-REV-2: exactly one ipc_reply_lost stamp inside the \
         discard arm — no state-blind path may arm it"
    );
    // Model fidelity: the ipc-model's discard arm carries the same
    // `run == Suspended` gate.
    let model = flat(&read_anchor(MODEL));
    assert!(
        model.contains("ifth.run==RunState::Suspended{th.flag_reply_lost="),
        "F-IPC3-REV-2: the model's discard arm must gate \
         flag_reply_lost on `run == Suspended` — same state check \
         the pairing demands"
    );
}

/// F-IPC3-REV-3: the docs name the pin's real test count (17) and
/// the ADR no longer claims a loom twin of the sweep the tree
/// lacks — it records the loom leg as unchanged.
#[test]
fn corr_rev3_docs_name_real_counts() {
    let doc = flat(&read_anchor(LANEDOC));
    assert!(
        doc.contains("17testes"),
        "F-IPC3-REV-3: docs/tracku/IPC_FASE3.md must name the pin's \
         17 testes"
    );
    assert!(
        !doc.contains("13testes"),
        "F-IPC3-REV-3 regression: \"13 testes\" back"
    );
    let adr = flat(&read_anchor(ADR));
    assert!(
        !adr.contains("loomtwindosweep"),
        "F-IPC3-REV-3 regression: the ADR still claims a loom twin \
         of the sweep"
    );
    assert!(
        adr.contains("semtwindosweep"),
        "F-IPC3-REV-3: the ADR must record the loom leg is \
         unchanged — sem twin do sweep"
    );
}

/// Bookkeeping: TRACK-U carries this corr lane's END row, the
/// impl/rev rows record the correction, lib.rs admits the pin
/// (sorted MODS/ROWS + END decl), the review file is untouched
/// (its defect pins assert the FIXED shape), and the merged-tip
/// census literals ride the sidecar.
#[test]
fn corr_evidence_and_bookkeeping() {
    let tracker = read_anchor(TRACKER);
    let own_row = tracker
        .lines()
        .find(|l| l.starts_with("| ipc-fase3-corr |"))
        .expect("ipc-fase3-corr row missing");
    for needle in [
        "F-IPC3-REV-1",
        "F-IPC3-REV-2",
        "F-IPC3-REV-3",
        "corr/ipc-fase3",
        "553" /* Re-aim (ipc-fase3-corr): +1 END row at merged head */,
    ] {
        assert!(own_row.contains(needle), "corr row missing {needle}");
    }
    let last_row = tracker
        .lines()
        .filter(|l| l.starts_with("| "))
        .last()
        .expect("last row");
    assert!(
        last_row.starts_with("| ipc-fase3-corr |")
            || successor_admits(last_row),
        "the corr row must sit at END (or an admitted successor)"
    );
    for row_label in ["| ipc-fase3-reply-symmetric |", "| ipc-fase3-rev |"] {
        let row = tracker
            .lines()
            .find(|l| l.starts_with(row_label))
            .unwrap_or_else(|| panic!("missing {row_label}"));
        assert!(
            row.contains("correction landed via corr-ipc-fase3"),
            "{row_label} Evidence cell missing corr amendment"
        );
    }
    let lib = read_anchor(LIB);
    assert!(
        lib.contains("\"r_corr_ipc_fase3\""),
        "MODS missing the corr pin mod"
    );
    assert!(
        lib.contains("\"| ipc-fase3-corr |\""),
        "ROWS missing the corr ledger admit"
    );
    let last_mod = lib
        .lines()
        .filter(|line| line.trim_start().starts_with("pub mod "))
        .last()
        .expect("lib.rs mod decls");
    assert!(
        last_mod == "pub mod r_corr_ipc_fase3;"
            || successor_admits(last_mod),
        "lib.rs END decl drifted"
    );
    // The review file is untouched — its defect pins assert the
    // FIXED shapes and flip green purely through the re-aimed
    // model/production/doc cells.
    let review = read_anchor(REVIEW_DOC);
    for needle in ["F-IPC3-REV-1", "F-IPC3-REV-2", "F-IPC3-REV-3", "REVISE"] {
        assert!(review.contains(needle), "review doc missing {needle}");
    }
    let _ = read_anchor(REV_PINS); // zero-edit constraint: compiles as-is
    // Merged-tip census literals ride the sidecar.
    let sidecar = read_anchor(SIDECAR);
    for needle in [
        "BASE:",
        "BRANCH: corr/ipc-fase3",
        "VERDICT: CLOSED",
        "GATES:",
        "160_153",
        "ipc-fase3-corr",
    ] {
        assert!(sidecar.contains(needle), "sidecar missing {needle}");
    }
    // The lane sidecar still carries the suite tail.
    let lane_sidecar = read_anchor(LANE_SIDECAR);
    assert!(
        lane_sidecar.contains("7410 passed; 448 failed"),
        "lane sidecar must carry the verbatim suite tail"
    );
    let doc = read_anchor(LANE_DOC);
    for needle in ["F-IPC3-REV-1", "F-IPC3-REV-2", "F-IPC3-REV-3", "REVISE"] {
        assert!(doc.contains(needle), "lane doc missing {needle}");
    }
    let _ = anchor_path(TRACKER);
}
