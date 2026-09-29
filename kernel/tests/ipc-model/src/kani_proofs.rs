//! Kani leg — bounded proofs over the reduced model: generation and
//! bound discipline under nondeterministic action sequences.
//!
//! Each proof drives `kani::any()` action choices through `step` for a
//! bounded depth and asserts the invariant the spec names — the model
//! already validates each step's own precondition, so what is proved
//! is that NO reachable trace under the bound violates the property
//! (not merely that the sampled traces avoided it).

use crate::explore::check;
use crate::model::*;

/// Pick an enabled action nondeterministically, bounded to `depth`
/// steps. Actions are indexed over `enabled()` — `kani::any` on the
/// index keeps every step legal.
fn run_nondet(m: &mut Model, depth: usize) {
    for _ in 0..depth {
        let acts = m.enabled();
        if acts.is_empty() {
            return;
        }
        let i: usize = kani::any();
        kani::assume(i < acts.len());
        m.step(acts[i]);
    }
}

/// I2-form: any commit that lands installs `pending` only against the
/// same incarnation the wait was bound under — for every reachable
/// state up to the bound.
#[kani::proof]
#[kani::unwind(96)]
fn commit_never_installs_pending_on_a_stale_generation() {
    let mut m = Model::new();
    // depth 6 covers the full race table: bind, mark, pop, deposit,
    // commit, consume — every ordering of the adversary step vs the
    // commit pipeline lands inside it.
    run_nondet(&mut m, 6);
    for (id, w) in m.waits.iter().enumerate() {
        let Some(w) = w else { continue };
        if m.threads[w.owner].pending == Some(id) {
            assert!(m.threads[w.owner].generation == w.owner_gen);
        }
    }
}

/// I3-form: no wait id appears in two queue positions.
#[kani::proof]
#[kani::unwind(96)]
fn no_waiter_in_two_queues() {
    let mut m = Model::new();
    run_nondet(&mut m, 6);
    let mut flat: Vec<usize> = Vec::new();
    for ep in m.endpoints.iter() {
        flat.extend(ep.send_q.iter().chain(ep.recv_q.iter()).copied());
    }
    for nf in m.notifs.iter() {
        flat.extend(nf.wait_q.iter().copied());
    }
    let mut s = flat.clone();
    s.sort_unstable();
    s.dedup();
    assert!(s.len() == flat.len());
}

/// The full six-invariant check under the same nondeterministic bound —
/// the proof shape the harness also runs (weaker bound here: kani's
/// unrolling cost grows with the queue depth).
#[kani::proof]
#[kani::unwind(96)]
fn six_invariants_hold_under_nondet_steps() {
    let mut m = Model::new();
    run_nondet(&mut m, 6);
    let violations = check(&m);
    assert!(violations.is_empty());
}
