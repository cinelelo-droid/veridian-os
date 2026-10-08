// CORRECTIVE leg — lane `ipc-fase0` (the reduced executable IPC
// state-machine + directed-interleaving host model, MODEL lane: zero
// kernel/src production bytes). Closes all seven findings of
// `docs/reviews/REVIEW_IPC_FASE0.md` (REVIEW PR #94 against impl PR
// #91 @`2d2783b8`, REVISE 0c/0M/3m/4n) at `corr/ipc-fase0` merged
// over `rev/ipc-fase0` ∪ `wave1/integration`:
//
//   F-IPC0-REV-1 (m) — `TimerFire`'s enablement was `Queued`+orphan
//     `Detached` only; production's drain consults the THREAD
//     (`state ∈ BlockedOnSend|BlockedOnReceive`, `ipc_deadline` +
//     `ipc_wait_seq` still naming this wait), never the queue
//     position — the pop→revalidate→deposit→commit window is
//     markable and `space.rs:10782`'s `|| tcb.ipc_timed_out` is the
//     live refusal. Fixed: the gate admits `Popped` (both in
//     `is_enabled` and `enabled()`); `revalidate`'s marked/flag
//     consults are live code now.
//   F-IPC0-REV-2 (m) — reply waits were born `armed: false` +
//     `committed` — they could never lapse, and a failed
//     `reply_deliver` recheck left a permanently unresolvable bound
//     wait. Production re-arms `arm_ipc_timeout_from_frame` before
//     the reply-wait block (syscall/mod.rs:3681). Fixed: spawned
//     reply waits are `armed: true`/`committed: false`, the morphed
//     (`call_reblock`) form keeps `committed: true` (I1's evidence:
//     its send-phase caps did commit) — both forms now lapse via the
//     `(!committed || reply)` TimerFire consult and fail suspend's
//     `committed` consult on the same exempt.
//   F-IPC0-REV-3 (m) — `dead_link` spliced waits on wake marks
//     (`marked_timeout`, `flag_cancelled`, `flag_timeout`,
//     `run == Suspended`), so mark→pop was unexpressible; production's
//     `pop_recv`/`pop_send` consult `is_bound_here` + `dying` ONLY
//     (endpoint.rs:639+) and hand the doomed peer out exactly once —
//     the commit recheck refuses it. Fixed: `dead_link(id, w)` now
//     consults generation/occupied/`bound_wait == Some(id)` only.
//   F-IPC0-REV-4 (n) — `consume` resolved `pending_err` error-wakes
//     as `Delivered` (success + typed failure on one resolution).
//     Fixed: `pending` → `Delivered`, `pending_err` → new terminal
//     model-internal `WaitState::Erred` (production
//     `SYS_ERR_IPC_COPYOUT`).
//   F-IPC0-REV-5 (n) — `docs/tracku/IPC_FASE0.md` Kani cell claimed
//     unwind 96 + a non-existent I1..I6-nondet proof → re-aimed to
//     unwind 24 + the real proof names.
//   F-IPC0-REV-6 (n) — TRACK-U `| ipc-fase0 |` pins cell undercounted
//     "9 testes"/"7 interleavings dirigidos" + same unwind drift →
//     re-aimed to 12/9 + unwind 24.
//   F-IPC0-REV-7 (n) — dead arms purged: `p.seq == u64::MAX` purge
//     arm + the `(waits.len() < MAX_WAITS || true)` tautology.
//
//   Plus the surfacing fix the explorer forced: `consume` mid-window
//     (owner wakes while the peer's hold is mid-flight) now tears
//     down `peer.in_flight` + logs `RevalidateFail`, and I6's audit
//     consults `!committed` — a reply wait's send-phase caps WERE
//     committed, so its reply-phase timeout is no violation.
//
// The review's three defect-truth `rev_*` legs were re-aimed to the
// post-fix truth (renamed, `Re-aim (corr-ipc-fase0)` markers); the
// seven `defect_*` pins assert the fixed shapes and are green.
use crate::source_pins::read_anchor;
use crate::successor_admits;
use veridian_ipc_model::{Action, Dir, Event, Model, Obj, WaitState};

const REVIEW_DOC: &str = "docs/reviews/REVIEW_IPC_FASE0.md";
const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
const MODEL_RS: &str = "kernel/tests/ipc-model/src/model.rs";
const EXPLORE_RS: &str = "kernel/tests/ipc-model/src/explore.rs";
const LANE_DOC: &str = "docs/tracku/CORR_IPC_FASE0.md";
const SIDECAR: &str = "kernel/logs/solo-integration/corr-ipc-fase0.cmd.txt";
const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
const REV_PINS: &str = "kernel/tests/r01a-host/src/r_rev_ipc_fase0.rs";

/// Whitespace-collapse — the review file's own needle convention.
fn flat(src: &str) -> String {
    src.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Drive the recv-bind → send-pop prefix shared by the mark-in-window
/// legs: t0 binds a recv wait on ep0, t1 pops it (in_flight).
fn popped_recv() -> Model {
    let mut m = Model::new();
    /* Re-aim (ipc-fase5): waits are born armed only when the attempt
    carries a deadline — Some(1) arms, Tick brings now to the
    instant where TimerFire is enabled. */
    m.step(Action::Attempt {
        t: 0,
        obj: Obj::Endpoint(0),
        dir: Dir::Recv,
        deadline: Some(1),
    });
    m.step(Action::Attempt {
        t: 1,
        obj: Obj::Endpoint(0),
        dir: Dir::Send,
        deadline: None,
    });
    assert_eq!(m.wait(0).unwrap().state, WaitState::Popped);
    assert_eq!(m.threads[1].in_flight, Some(0));
    m
}

/// Drive a completed CALL: t0 recv-binds on ep0, t1 calls through
/// (pop → revalidate → deposit → commit spawns the reply wait w1).
fn committed_call() -> Model {
    let mut m = Model::new();
    m.step(Action::Attempt {
        t: 0,
        obj: Obj::Endpoint(0),
        dir: Dir::Recv,
        deadline: None,
    });
    /* Re-aim (ipc-fase5): the spawned reply wait inherits the call's
    instant via call_deadline — the Call carries Some(1) so the
    wait is born armed as the pin intends. */
    m.step(Action::Attempt {
        t: 1,
        obj: Obj::Endpoint(0),
        dir: Dir::Call,
        deadline: Some(1),
    });
    m.step(Action::Revalidate { wait: 0 });
    m.step(Action::Deposit { wait: 0 });
    m.step(Action::Commit { wait: 0 });
    assert_eq!(m.waits.len(), 2, "the call spawns one reply wait");
    m
}

/// F-IPC0-REV-1 — the mark lands INSIDE the commit window: a `Popped`
/// wait is TimerFire-enabled, the mark persists, the commit leg's
/// recheck refuses the doomed delivery, and the owner consumes to
/// `TimedOut`. This is the ADR's I6 mechanism, exercised end-to-end.
#[test]
fn corr_f1_mark_in_commit_window_fails_the_recheck() {
    let mut m = popped_recv();
    m.step(Action::Tick); /* Re-aim (ipc-fase5): now=1 reaches the armed instant */
    assert!(m.is_enabled(&Action::TimerFire { wait: 0 }));
    m.step(Action::TimerFire { wait: 0 });
    let w = m.wait(0).unwrap();
    assert!(w.marked_timeout && w.state == WaitState::Popped);
    assert!(m.threads[0].flag_timeout.is_some());
    m.step(Action::Revalidate { wait: 0 });
    assert_eq!(m.wait(0).unwrap().state, WaitState::Detached);
    assert!(m.threads[1].in_flight.is_none());
    assert!(
        m.log
            .iter()
            .any(|e| matches!(e, Event::RevalidateFail { wait } if *wait == 0)),
        "the mark reaches the recheck — RevalidateFail is logged"
    );
    m.step(Action::Consume { wait: 0 });
    assert_eq!(m.wait(0).unwrap().state, WaitState::TimedOut);
}

/// F-IPC0-REV-1 surfaced: while a `Popped` wait sits mid-window the
/// OWNER may wake and consume first (drain/consume consult the thread
/// only) — the peer's in-flight hold must not wedge. Consume on a
/// `Popped` wait tears down `peer.in_flight` and logs `RevalidateFail`,
/// so the sender's later `Revalidate`/`Deposit`/`Commit` recheck dies
/// cleanly (hold target no longer matches).
#[test]
fn corr_f1_consume_mid_window_releases_the_peers_hold() {
    let mut m = popped_recv();
    m.step(Action::TimerFire { wait: 0 });
    m.step(Action::Consume { wait: 0 });
    assert_eq!(m.wait(0).unwrap().state, WaitState::TimedOut);
    assert_eq!(
        m.threads[1].in_flight, None,
        "the peer's hold is torn down — no stuck in_flight"
    );
    assert!(
        m.log
            .iter()
            .any(|e| matches!(e, Event::RevalidateFail { wait } if *wait == 0)),
        "the peeled race is recorded"
    );
    assert!(
        !m.is_enabled(&Action::Revalidate { wait: 0 })
            && !m.is_enabled(&Action::Deposit { wait: 0 }),
        "the doomed peer's commit legs die on the cleared hold"
    );
}

/// F-IPC0-REV-1 — suspend lands in the same window and the same
/// recheck refuses: mark via `Suspend` while `Popped`, revalidate
/// fails, resume+consume resolves `Cancelled`.
#[test]
fn corr_f1_suspend_mark_in_window_cancels() {
    let mut m = popped_recv();
    m.step(Action::Suspend { t: 0 });
    assert!(m.threads[0].flag_cancelled.is_some());
    m.step(Action::Revalidate { wait: 0 });
    assert_eq!(m.wait(0).unwrap().state, WaitState::Detached);
    m.step(Action::Resume { t: 0 });
    m.step(Action::Consume { wait: 0 });
    assert_eq!(m.wait(0).unwrap().state, WaitState::Cancelled);
}

/// F-IPC0-REV-2 — the SPAWNED reply wait (Call into a bound receiver):
/// born `armed: true`/`committed: false`, TimerFire-enabled, lapses to
/// `TimedOut` — matching production's re-arm before the reply block.
#[test]
fn corr_f2_spawned_reply_wait_arms_and_lapses() {
    let mut m = committed_call();
    let rw = m.wait(1).unwrap();
    assert!(rw.armed && !rw.committed && rw.reply);
    m.step(Action::Tick); /* Re-aim (ipc-fase5): now=1 reaches the armed instant */
    assert!(m.is_enabled(&Action::TimerFire { wait: 1 }));
    m.step(Action::TimerFire { wait: 1 });
    m.step(Action::Consume { wait: 1 });
    assert_eq!(m.wait(1).unwrap().state, WaitState::TimedOut);
}

/// F-IPC0-REV-2 — the MORPHED reply wait (call_reblock): keeps
/// `committed` (I1's evidence — its send caps committed), still
/// arms+ lapses via the `|| w.reply` consult, and the failed
/// `reply_deliver` recheck leaves a wait the flag can still resolve —
/// no wedge.
#[test]
fn corr_f2_morphed_reply_wait_arms_and_lapses() {
    let mut m = Model::new();
    /* Re-aim (ipc-fase5): the morphed reply wait keeps the call's
    instant — Some(1) arms it; Tick reaches the instant. */
    m.step(Action::Attempt {
        t: 0,
        obj: Obj::Endpoint(0),
        dir: Dir::Call,
        deadline: Some(1),
    });
    m.step(Action::Attempt {
        t: 1,
        obj: Obj::Endpoint(0),
        dir: Dir::Recv,
        deadline: None,
    });
    m.step(Action::Revalidate { wait: 0 });
    m.step(Action::Deposit { wait: 0 });
    m.step(Action::Commit { wait: 0 });
    let w = m.wait(0).unwrap();
    assert!(w.reply && w.committed && w.armed);
    m.step(Action::Tick);
    assert!(m.is_enabled(&Action::TimerFire { wait: 0 }));
    m.step(Action::TimerFire { wait: 0 });
    // The reply delivery's recheck now fails — the flag resolves the
    // wait instead of leaving it bound forever.
    assert!(m.is_enabled(&Action::ReplyDeliver { wait: 0 }));
    m.step(Action::ReplyDeliver { wait: 0 });
    assert_eq!(
        m.threads[1].reply_owed, None,
        "the receiver's reply debt clears"
    );
    m.step(Action::Consume { wait: 0 });
    assert_eq!(m.wait(0).unwrap().state, WaitState::TimedOut);
}

/// F-IPC0-REV-2 — suspend on a reply-blocked caller: the `committed`
/// consult exempts reply waits, so the cancel flag lands and consume
/// resolves `Cancelled` (production: `reply_thread.is_none()` on the
/// suspended caller drains through the same wake).
#[test]
fn corr_f2_suspended_reply_waiter_cancels() {
    let mut m = committed_call();
    m.step(Action::Suspend { t: 1 });
    /* Re-aim (merge-corr-ipc-fase3): F-IPC3-REV-1 — a reply wait is a
    committed install; suspend exempts it from the cancel mark and
    the reply deliver's recheck tears the pairing into the typed
    reply-loss wake instead. */
    assert!(m.threads[1].flag_cancelled.is_none());
    // The reply deliver's recheck fails on the suspended owner.
    m.step(Action::ReplyDeliver { wait: 1 });
    assert_eq!(m.threads[0].reply_owed, None);
    m.step(Action::Resume { t: 1 });
    m.step(Action::Consume { wait: 1 });
    assert_eq!(m.wait(1).unwrap().state, WaitState::Erred); /* Re-aim (merge-corr-ipc-fase3): SYS_ERR_IPC_REPLY_LOST */
}

/// F-IPC0-REV-3 — a marked waiter is handed out exactly once: mark a
/// queued recv, a send pops it (the pop consults the bound identity
/// only), the commit recheck refuses, consume resolves `TimedOut`,
/// and a second send finds nothing live — binds fresh.
#[test]
fn corr_f3_marked_waiter_pops_once_and_refuses() {
    let mut m = Model::new();
    m.step(Action::Attempt {
        t: 0,
        obj: Obj::Endpoint(0),
        dir: Dir::Recv,
        deadline: None,
    });
    m.step(Action::TimerFire { wait: 0 });
    m.step(Action::Attempt {
        t: 1,
        obj: Obj::Endpoint(0),
        dir: Dir::Send,
        deadline: None,
    });
    assert_eq!(m.wait(0).unwrap().state, WaitState::Popped);
    m.step(Action::Revalidate { wait: 0 });
    assert_eq!(m.wait(0).unwrap().state, WaitState::Detached);
    m.step(Action::Consume { wait: 0 });
    m.step(Action::Attempt {
        t: 2,
        obj: Obj::Endpoint(0),
        dir: Dir::Send,
        deadline: None,
    });
    assert_eq!(m.waits.len(), 2, "the second send binds — no live recv");
}

/// F-IPC0-REV-3 — a suspended waiter's cancel mark does not unpop it:
/// suspended owner, still bound → popped → recheck refuses on
/// `Suspended`+`flag_cancelled` → resume → `Cancelled`.
#[test]
fn corr_f3_suspended_waiter_pops_and_refuses() {
    let mut m = Model::new();
    m.step(Action::Attempt {
        t: 0,
        obj: Obj::Endpoint(0),
        dir: Dir::Recv,
        deadline: None,
    });
    m.step(Action::Suspend { t: 0 });
    m.step(Action::Attempt {
        t: 1,
        obj: Obj::Endpoint(0),
        dir: Dir::Send,
        deadline: None,
    });
    assert_eq!(m.wait(0).unwrap().state, WaitState::Popped);
    m.step(Action::Revalidate { wait: 0 });
    assert_eq!(m.wait(0).unwrap().state, WaitState::Detached);
    m.step(Action::UnlinkWaiter { t: 0 });
    m.step(Action::Resume { t: 0 });
    m.step(Action::Consume { wait: 0 });
    assert_eq!(m.wait(0).unwrap().state, WaitState::Cancelled);
}

/// F-IPC0-REV-4 — the typed error wake resolves to `Erred`, never
/// `Delivered`: abort a deposit so `pending_err` is pending, then
/// consume resolves the model-internal typed failure
/// (`SYS_ERR_IPC_COPYOUT` in production).
#[test]
fn corr_f4_error_wake_resolves_erred() {
    let mut m = Model::new();
    m.step(Action::Attempt {
        t: 0,
        obj: Obj::Endpoint(0),
        dir: Dir::Send,
        deadline: None,
    });
    m.step(Action::Attempt {
        t: 1,
        obj: Obj::Endpoint(0),
        dir: Dir::Recv,
        deadline: None,
    });
    m.step(Action::Revalidate { wait: 0 });
    m.step(Action::AbortDeposit { wait: 0 });
    let th = &m.threads[0];
    assert!(th.pending_err.is_some() && th.pending.is_none());
    m.step(Action::Consume { wait: 0 });
    assert_eq!(
        m.wait(0).unwrap().state,
        WaitState::Erred,
        "the copyout failure is a typed resolution, not a delivery"
    );
}

/// The seven `defect_*` pins in `r_rev_ipc_fase0.rs` assert the FIXED
/// shapes — they are green on this head. Re-derive their needles at
/// the source: the TimerFire gate admits Popped, reply waits arm,
/// `dead_link` consults only the bound identity, `pending_err`
/// resolves `Erred`, and the dead arms are gone.
#[test]
fn corr_defect_pins_flip_green() {
    let rev = read_anchor(REV_PINS);
    for name in [
        "defect_m_ipc0_rev1",
        "defect_m_ipc0_rev2",
        "defect_m_ipc0_rev3",
        "defect_n_ipc0_rev4",
        "defect_n_ipc0_rev5",
        "defect_n_ipc0_rev6",
        "defect_n_ipc0_rev7",
    ] {
        assert!(rev.contains(name), "review pins file missing {name}");
    }
    // The defect-truth legs were re-aimed (renamed) to post-fix truth.
    for name in [
        "rev_model_timerfire_gate_marks_popped_waits",
        "rev_model_marked_waiter_is_handed_out_once",
        "rev_model_reply_wait_is_born_armed",
    ] {
        assert!(rev.contains(name), "re-aimed leg missing {name}");
    }
    let model = flat(&read_anchor(MODEL_RS));
    // F-1: the TimerFire consult admits Popped.
    assert!(
        model.contains("WaitState::Queued | WaitState::Popped | WaitState::Detached"),
        "TimerFire gate admits the commit window"
    );
    // F-2: spawned reply waits born armed; committed exempt via reply.
    /* Re-aim (ipc-fase5): armed is computed from the carried instant —
    `deadline.is_some() && !lapsed` at both the bind and the
    reply-spawn legs. */
    assert!(
        model.contains("armed: deadline.is_some() && !lapsed"),
        "reply waits carry a deadline"
    );
    assert!(
        model.contains("!w.committed || w.reply"),
        "the commit consult exempts the reply phase"
    );
    // F-3: dead_link consults gen/occupied/bound only — no wake marks.
    let dl =
        &model[model.find("fn dead_link(").unwrap()..model.find("fn dead_link(").unwrap() + 700];
    for absent in [
        "marked_timeout",
        "flag_cancelled",
        "Suspended",
        "flag_timeout",
    ] {
        assert!(!dl.contains(absent), "dead_link still consults {absent}");
    }
    assert!(dl.contains("t.bound_wait != Some(id)"));
    // F-4/F-7: Erred arm + dead arms purged.
    assert!(model.contains("WaitState::Erred"));
    assert!(!model.contains("p.seq == u64::MAX") && !model.contains("MAX_WAITS || true)"));
    let explore = flat(&read_anchor(EXPLORE_RS));
    /* Re-aim (ipc-fase5): the explorer now legitimately carries
    `u64::MAX` — the far-future deadline domain variant — so the
    assertion narrows to the stale-seq arm's own shape. */
    assert!(
        !explore.contains("seq == u64::MAX"),
        "explorer's stale-seq arm gone"
    );
    // The I6 audit consults the commit contract for reply waits.
    assert!(explore.contains("w.caps_installed && !w.committed"));
}

/// The review doc carries the corrective addendum recording all
/// seven closures under this lane.
#[test]
fn review_addendum_records_closure() {
    let doc = read_anchor(REVIEW_DOC);
    for needle in [
        "Corrective",
        "corr-ipc-fase0",
        "F-IPC0-REV-1",
        "F-IPC0-REV-2",
        "F-IPC0-REV-3",
        "F-IPC0-REV-4",
        "F-IPC0-REV-5",
        "F-IPC0-REV-6",
        "F-IPC0-REV-7",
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
    let last_row = tracker
        .lines()
        .filter(|line| line.starts_with("| "))
        .last()
        .expect("TRACK-U rows");
    assert!(
        last_row.starts_with("| corr-ipc-fase0 |") || successor_admits(last_row),
        "TRACK-U END row drifted: {last_row}"
    );
}

/// Bookkeeping: TRACK-U corr END row + amended impl/rev Evidence
/// cells, sorted MODS/ROWS inserts + END decl in lib.rs, R0_14 total
/// at live recount (zero production bytes), lane doc + sidecar.
#[test]
fn evidence_and_bookkeeping() {
    let tracker = read_anchor(TRACKER);
    let corr_row = tracker
        .lines()
        .find(|l| l.starts_with("| corr-ipc-fase0 |"))
        .expect("corr END row");
    assert!(
        corr_row.contains("corr/ipc-fase0") && corr_row.contains("REVIEW_IPC_FASE0.md"),
        "corr END row names the branch + review doc"
    );
    for row_label in ["| ipc-fase0 |", "| rev-ipc-fase0 |"] {
        let row = tracker
            .lines()
            .find(|l| l.starts_with(row_label))
            .unwrap_or_else(|| panic!("missing {row_label}"));
        assert!(
            row.contains("correction landed via corr-ipc-fase0"),
            "{row_label} Evidence cell missing corr amendment"
        );
    }
    let lib = read_anchor(LIB);
    assert!(
        lib.contains("\"r_corr_ipc_fase0\""),
        "MODS missing the corr pin mod"
    );
    assert!(
        lib.contains("\"| corr-ipc-fase0 |\""),
        "ROWS missing the corr ledger admit"
    );
    let last_mod = lib
        .lines()
        .filter(|line| line.trim_start().starts_with("pub mod "))
        .last()
        .expect("lib.rs mod decls");
    assert!(
        last_mod == "pub mod r_corr_ipc_fase0;" || successor_admits(last_mod),
        "lib.rs END decl drifted"
    );
    // Zero production bytes: R0_14's `**total**` cell still matches the
    // live kernel/src census — the lane's whole diff is model+harness+doc.
    let r0 = read_anchor(R0_14);
    let total_row = r0
        .lines()
        .find(|l| l.contains("**total**"))
        .expect("total row");
    let loc = total_row
        .split('|')
        .nth(3)
        .expect("loc cell")
        .trim()
        .replace(',', "")
        .replace('*', "")
        .parse::<u64>()
        .expect("loc parse");
    assert_eq!(
        loc,
        kernel_src_loc(),
        "kernel/src drifted — this lane is model-only"
    );
    let doc = read_anchor(LANE_DOC);
    for needle in ["F-IPC0-REV-1", "F-IPC0-REV-7", "REVISE"] {
        assert!(doc.contains(needle), "lane doc missing {needle}");
    }
    let sidecar = read_anchor(SIDECAR);
    for needle in [
        "BASE:",
        "BRANCH: corr/ipc-fase0",
        "VERDICT: CLOSED",
        "GATES:",
    ] {
        assert!(sidecar.contains(needle), "sidecar missing {needle}");
    }
    // F-IPC0-REV-5's doc cell re-aim is pinned at source.
    let lane_doc_impl = read_anchor("docs/tracku/IPC_FASE0.md");
    assert!(lane_doc_impl.contains("unwind 24") && !lane_doc_impl.contains("unwind 96"));
}

/// Live newline census of `kernel/src` (R0_14 §1's `find | cat | wc
/// -l` convention) — the zero-production-bytes proof.
fn kernel_src_loc() -> u64 {
    let root = crate::source_pins::repo_root();
    let mut loc = 0u64;
    let mut stack = vec![root.join("kernel/src")];
    while let Some(dir) = stack.pop() {
        for ent in std::fs::read_dir(dir).expect("cluster walk") {
            let path = ent.expect("dir entry").path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                loc += std::fs::read(&path)
                    .expect("source read")
                    .iter()
                    .filter(|b| **b == b'\n')
                    .count() as u64;
            }
        }
    }
    loc
}
