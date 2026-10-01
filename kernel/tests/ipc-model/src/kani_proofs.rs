//! Kani leg — bounded proofs over the reduced model: the pipeline's
//! order bound and the generation/identity consults under fully
//! symbolic states.
//!
//! Proof shape: symbolic gate truth-tables — one spliced state,
//! `assert` that an action's enablement equals its documented gate
//! (commit window opens only past Validated(+0 caps)/Deposited; the
//! timer consults the owner's CURRENT binding; a bound thread can
//! never queue a second wait). These are the bounds/generation
//! checks in machine-checkable form.
//!
//! What is NOT claimed here, honestly: multi-step `step()` under
//! CBMC is infeasible in this environment — the Vec-heavy transition
//! (retain/remove/push under nondeterministic state) does not unwind
//! in usable time even at depth 1. Deep state-space coverage lives
//! in the DFS explorer (`explore_bounded`, millions of states), the
//! loom twin, and the directed r01a-host harness. `is_enabled`
//! exists so a future environment with cheaper Vec encoding can
//! re-run bounded nondeterministic sequences; its equivalence to
//! `enabled()` is proven by test on random walks.

use crate::model::*;

/// A wait spliced into a symbolic state — the literal stands for a
/// bound recv instance on endpoint 0 (the gate proofs are
/// kind-agnostic; the enumeration proof is what exercises the rest).
fn wait_at(state: WaitState, owner: Tid) -> Wait {
    Wait {
        owner,
        owner_gen: 0,
        seq: 1,
        on: Obj::Endpoint(0),
        dir: Dir::Recv,
        state,
        linked: true,
        armed: true,
        // IPC-FASE5 — the armed instant the gate consults.
        deadline: Some(1),
        caps: 0,
        reply: false,
        is_call: false,
        peer_call: false,
        peer: None,
        peer_gen: None,
        caps_installed: false,
        installed_on: None,
        committed: false,
        gen_at_commit: None,
        marked_timeout: false,
        copyout_ok: None,
        notif_word: None,
    }
}

fn model_with_wait(w: Wait) -> Model {
    let mut m = Model::new();
    m.waits.push(Some(w));
    m
}

/// Pipeline order (I1's pre-state): `Commit` can only open the commit
/// window on a wait that reached Validated(+0 caps)/Deposited — never
/// straight off the queue, the pop, or any terminal state.
#[kani::proof]
#[kani::unwind(24)]
fn commit_window_is_order_gated() {
    let st: u8 = kani::any();
    let (state, caps) = match st % 9 {
        0 => (WaitState::Queued, 0),
        1 => (WaitState::Popped, 0),
        2 => (WaitState::Validated, 1),
        3 => (WaitState::Validated, 0),
        4 => (WaitState::Deposited, 0),
        5 => (WaitState::Pending, 0),
        6 => (WaitState::Delivered, 0),
        7 => (WaitState::TimedOut, 0),
        _ => (WaitState::Cancelled, 0),
    };
    let mut w = wait_at(state, 0);
    w.caps = caps;
    let m = model_with_wait(w);
    let open = m.is_enabled(&Action::Commit { wait: 0 });
    let legal = (state == WaitState::Validated && caps == 0)
        || state == WaitState::Deposited;
    assert_eq!(open, legal, "commit window opened off the pipeline");
}

/// The drain's identity consult (I4/I6): a deadline event only fires
/// for the wait the owner is CURRENTLY bound to — a stale instance
/// (rebound seq, suspended owner, consumed flag) can never fire.
#[kani::proof]
#[kani::unwind(24)]
fn timer_fire_gate_is_identity_keyed() {
    let mut w = wait_at(WaitState::Queued, 0);
    w.armed = kani::any();
    w.committed = kani::any();
    w.marked_timeout = kani::any();
    // IPC-FASE5 — the instant itself is symbolic: the gate may only
    // open once the published clock reached it (`deadline <= now`).
    w.deadline = if kani::any() { Some(kani::any::<u8>() as u64 % 4) } else { None };
    let armed = w.armed;
    let committed = w.committed;
    let marked = w.marked_timeout;
    let deadline = w.deadline;
    let mut m = model_with_wait(w);
    m.now = kani::any::<u8>() as u64 % 5;
    let run: u8 = kani::any();
    m.threads[0].run = match run % 3 {
        0 => RunState::Ready,
        1 => RunState::Blocked,
        _ => RunState::Suspended,
    };
    m.threads[0].occupied = true;
    let b: u8 = kani::any();
    m.threads[0].bound_wait = match b % 3 {
        0 => Some(0),
        1 => Some(1),
        _ => None,
    };
    let legal = armed
        && deadline.is_some_and(|d| d <= m.now)
        && !committed
        && !marked
        && m.threads[0].run == RunState::Blocked
        && m.threads[0].bound_wait == Some(0);
    assert_eq!(
        m.is_enabled(&Action::TimerFire { wait: 0 }),
        legal,
        "the timer consult fired against a stale or unbound wait"
    );
}

/// One-waiter-one-queue (I3's gate): a thread already bound cannot
/// enter another wait — `prepare_waiter` refuses while `blocked_on`
/// names a live binding; attempts are gated on `bound_wait.is_none()`.
#[kani::proof]
#[kani::unwind(24)]
fn bound_thread_cannot_attempt_a_second_wait() {
    let mut m = Model::new();
    m.threads[0].occupied = true;
    m.threads[0].run = RunState::Ready;
    let bound: bool = kani::any();
    m.threads[0].bound_wait = if bound { Some(0) } else { None };
    let d: u8 = kani::any();
    let dir = match d % 3 {
        0 => Dir::Send,
        1 => Dir::Recv,
        _ => Dir::Call,
    };
    let a = Action::Attempt {
        t: 0,
        obj: Obj::Endpoint(0),
        dir,
        // IPC-FASE5 — forever: the binding gate is deadline-blind.
        deadline: None,
    };
    assert_eq!(m.is_enabled(&a), !bound);
}
