//! Exhaustive bounded exploration of the reduced model.
//!
//! Depth-first traversal of the transition graph with state dedup
//! (push-time: only unseen fingerprints are queued, so the frontier
//! stores each state once). At every visited state [`check`] runs the
//! eight program invariants plus structural sanity pins; a violation
//! returns the action trace reconstructed from the parent chain as a
//! reproducible counter-example.
//!
//! History invariants (I2's stale-delivery audit, I5's exactly-once
//! drain) consult the transition log — monotone properties over the
//! prefix, so checking at each visited state is correct.

use crate::model::*;
use std::collections::HashSet;

/// One invariant violation with its reproducing trace.
#[derive(Debug)]
pub struct Violation {
    pub invariant: &'static str,
    pub detail: String,
    pub trace: Vec<Action>,
}

pub struct Exploration {
    pub states: u64,
    pub max_depth: usize,
    pub violations: Vec<Violation>,
    /// True when the frontier was exhausted (bounded-complete within
    /// the attempt/recycle/depth limits).
    pub exhausted: bool,
}

/// Run all eight invariants + structural sanity at one state.
pub fn check(m: &Model) -> Vec<(&'static str, String)> {
    let mut v: Vec<(&'static str, String)> = Vec::new();

    // ── I1: no capability deposit without a committed message ────────
    // `caps_installed` is legitimate only as the in-hold transient
    // (the Deposited state between Deposit and Commit); caps that
    // survive a closed window without the commit are the violation.
    for w in m.waits.iter().flatten() {
        if w.caps_installed && !w.committed && w.state != WaitState::Deposited {
            v.push((
                "I1 deposit-without-commit",
                format!(
                    "wait on {:?} has caps installed but never committed (state {:?})",
                    w.on, w.state
                ),
            ));
        }
    }

    // ── I2: no stale delivery to a recycled TCB ─────────────────────
    for e in m.log.iter() {
        if let Event::Commit { wait, gen_at_commit } = e {
            if let Some(w) = m.wait(*wait) {
                if w.owner_gen != *gen_at_commit {
                    v.push((
                        "I2 stale-commit",
                        format!(
                            "wait {} committed against gen {} but bound at {}",
                            wait, gen_at_commit, w.owner_gen
                        ),
                    ));
                }
            }
        }
    }
    // state form: a Pending wait may never name a slot whose current
    // incarnation differs from the wait's.
    for (id, w) in m.waits.iter().enumerate() {
        let Some(w) = w else { continue };
        if w.state == WaitState::Pending
            && m.threads[w.owner].occupied
            && m.threads[w.owner].generation != w.owner_gen
        {
            v.push((
                "I2 pending-to-recycled",
                format!(
                    "wait {} (gen {}) is Pending but slot {} now carries gen {}",
                    id, w.owner_gen, w.owner, m.threads[w.owner].generation
                ),
            ));
        }
    }

    // ── I3: no waiter in two queues ─────────────────────────────────
    let mut seen: Vec<WaitId> = Vec::new();
    for ep in m.endpoints.iter() {
        for id in ep.send_q.iter().chain(ep.recv_q.iter()) {
            if seen.contains(id) {
                v.push(("I3 double-queue", format!("wait {} in two queues", id)));
            }
            seen.push(*id);
        }
    }
    for nf in m.notifs.iter() {
        for id in nf.wait_q.iter() {
            if seen.contains(id) {
                v.push(("I3 double-queue", format!("wait {} in two queues", id)));
            }
            seen.push(*id);
        }
    }
    for (id, w) in m.waits.iter().enumerate() {
        let Some(w) = w else { continue };
        if w.linked {
            if !m.queue(w.on, w.dir).contains(&id) {
                v.push((
                    "I3 linked-not-in-queue",
                    format!("wait {} linked but absent from its queue", id),
                ));
            }
            if m.threads[w.owner].bound_wait != Some(id) {
                v.push((
                    "I3 linked-not-bound",
                    format!(
                        "wait {} linked but owner's bound_wait is {:?}",
                        id, m.threads[w.owner].bound_wait
                    ),
                ));
            }
        }
    }

    // ── I4: cancellation/purges never touch a later wait instance ───
    for e in m.log.iter() {
        if let Event::PurgeHit { wait, seq, .. } = e {
            if let Some(w) = m.wait(*wait) {
                if w.seq != *seq {
                    v.push((
                        "I4 purge-hit-wrong-instance",
                        format!("purge seq {} hit wait {} seq {}", seq, wait, w.seq),
                    ));
                }
            }
        }
    }
    // state form: a wake flag's seq must name the thread's CURRENT
    // bound wait — a flag stamped for an old instance must never
    // survive a rebind (bind clears it).
    for t in m.threads.iter() {
        for flag in [
            t.flag_timeout,
            t.flag_destroyed,
            t.flag_cancelled,
            t.flag_reply_lost,
        ] {
            if let Some(seq) = flag {
                let bound_seq = t.bound_wait.and_then(|w| m.wait(w).map(|w| w.seq));
                if bound_seq != Some(seq) {
                    v.push((
                        "I4 stale-flag-on-later-wait",
                        format!(
                            "thread carries flag seq {} while bound to {:?}",
                            seq, bound_seq
                        ),
                    ));
                }
            }
        }
    }

    // ── I5: destruction wakes every linked waiter exactly once ──────
    for (e, ep) in m.endpoints.iter().enumerate() {
        if !ep.alive && m.hold != Some(Hold::Destroy { obj: Obj::Endpoint(e) }) {
            if !ep.send_q.is_empty() || !ep.recv_q.is_empty() {
                v.push((
                    "I5 dead-object-queue-nonempty",
                    format!("endpoint {} destroyed with linked waits", e),
                ));
            }
        }
    }
    for (n, nf) in m.notifs.iter().enumerate() {
        if !nf.alive && m.hold != Some(Hold::Destroy { obj: Obj::Notif(n) }) && !nf.wait_q.is_empty()
        {
            v.push((
                "I5 dead-object-queue-nonempty",
                format!("notification {} destroyed with linked waits", n),
            ));
        }
    }
    let mut drain_count: Vec<(WaitId, usize)> = Vec::new();
    for e in m.log.iter() {
        if let Event::DrainWake { wait } = e {
            match drain_count.iter_mut().find(|(w, _)| w == wait) {
                Some((_, c)) => *c += 1,
                None => drain_count.push((*wait, 1)),
            }
        }
    }
    for (w, c) in drain_count {
        if c != 1 {
            v.push(("I5 drain-count", format!("wait {} drained {} times", w, c)));
        }
    }

    // ── I6: timeout never leaves deposited caps without contract ────
    // `committed` is the contract: a CALL's reply wait keeps
    // `caps_installed` from its send delivery — the caps transferred
    // under the commit, so the reply phase's timeout is about the
    // reply, not stranded caps. Only an UNCOMMITTED deposit timing
    // out violates.
    for (id, w) in m.waits.iter().enumerate() {
        let Some(w) = w else { continue };
        if w.state == WaitState::TimedOut && w.caps_installed && !w.committed {
            v.push((
                "I6 timeout-with-caps",
                format!("wait {} timed out after deposit", id),
            ));
        }
        if w.state == WaitState::TimedOut && m.threads[w.owner].pending == Some(id) {
            v.push((
                "I6 timeout-with-pending",
                format!("wait {} pending survives timeout", id),
            ));
        }
    }

    // ── I7: a window failure never alters the receiver's queue nor ──
    // the receiver's CSpace. Every `WindowRefused` event snapshots the
    // refused wait's queue length and the receiver's cap ledger at the
    // veto; unless a LATER event legitimately resolved that wait (its
    // own delivery to a fitting sender, a consume, a drain wake, a
    // deferred purge, a suspend unlink, a failed revalidation, or the
    // owner's recycle), the refused receiver must still be linked,
    // still `Queued`, still at its queue, and its cap ledger must be
    // the snapshot's — the veto itself moved nothing.
    for e in m.log.iter() {
        let Event::WindowRefused {
            wait,
            receiver,
            queue_len,
            receiver_caps,
        } = *e
        else {
            continue;
        };
        // Resolver events at ANY index excuse the wait: a Suspend
        // stamped BEFORE the veto may still land its deferred unlink
        // after it — the veto cannot itself unlink (it runs no
        // remover), so any event-driven unlink proves the veto
        // innocent. Pending obligations excuse a not-yet-landed unlink.
        let resolved = m.log.iter().any(|ev| match *ev {
            Event::Pop { wait: x, .. }
            | Event::PurgeHit { wait: x, .. }
            | Event::DrainWake { wait: x }
            | Event::Consume { wait: x, .. }
            | Event::RevalidateFail { wait: x } => x == wait,
            Event::Suspend {
                wait: Some(x), ..
            } => x == wait,
            Event::Recycle { slot, .. } => slot == receiver,
            _ => false,
        });
        let pending_unlink = m.unlinks.contains(&receiver)
            || m.purges.iter().any(|p| p.stamped_for == wait);
        if resolved || pending_unlink {
            // the queue/link assertions are excused, but the cap ledger
            // check still stands — no resolver moves caps either.
            if m.threads[receiver].caps != receiver_caps {
                v.push((
                    "I7 veto-altered-cspace",
                    format!(
                        "receiver {}'s cap ledger moved after a window veto",
                        receiver
                    ),
                ));
            }
            continue;
        }
        match m.wait(wait) {
            Some(w) => {
                if !(w.linked && w.state == WaitState::Queued) {
                    v.push((
                        "I7 veto-altered-receiver",
                        format!(
                            "wait {} unlinked/left Queued after a window veto (state {:?})",
                            wait, w.state
                        ),
                    ));
                } else {
                    let q = m.queue(w.on, Dir::Recv);
                    if q.len() != queue_len || !q.contains(&wait) {
                        v.push((
                            "I7 veto-altered-queue",
                            format!(
                                "wait {}'s recv queue changed after a window veto (len {} -> {})",
                                wait,
                                queue_len,
                                q.len()
                            ),
                        ));
                    }
                }
                if m.threads[receiver].caps != receiver_caps {
                    v.push((
                        "I7 veto-altered-cspace",
                        format!(
                            "receiver {}'s cap ledger moved after a window veto",
                            receiver
                        ),
                    ));
                }
            }
            None => v.push((
                "I7 veto-altered-receiver",
                format!("wait {} destroyed after a window veto", wait),
            )),
        }
    }

    // ── I8: a non-blocking entry never leaves its caller blocked or ──
    // queue-linked (IPC-FASE2). Each `NbWouldBlock` names a caller
    // that MUST NOT have parked: no bound wait, no linked wait
    // record, `run != Blocked` caused by the poll. A later honest
    // `Bind` on the same caller (a subsequent blocking syscall)
    // excuses a currently-blocked state — it was earned afterwards,
    // not by the poll.
    for (i, e) in m.log.iter().enumerate() {
        let Event::NbWouldBlock { t, .. } = *e else {
            continue;
        };
        let rebound = m.log[i + 1..].iter().any(|ev| {
            matches!(ev, Event::Bind { owner, .. } if *owner == t)
        });
        if rebound {
            continue;
        }
        let th = &m.threads[t];
        let linked_wait = m
            .waits
            .iter()
            .flatten()
            .any(|w| w.owner == t && w.linked && !w.state.terminal());
        if th.bound_wait.is_some() || th.run == RunState::Blocked || linked_wait {
            v.push((
                "I8 nb-caller-moved",
                format!(
                    "thread {} blocked/linked after an NbWouldBlock (run {:?}, bound {:?})",
                    t, th.run, th.bound_wait
                ),
            ));
        }
    }

    // ── I9: the TCB↔notification pairing is symmetric and the ─────
    // signal-delivery mark always rides a word (IPC-FASE4).
    // `notifs[n].bound_tcb == Some((t, g))` requires the TCB half to
    // name n back at the same incarnation; `threads[t].bound_notif`
    // requires the object half to name this exact incarnation — a
    // one-sided residue is a violated invariant, not a legal shape.
    for (n, nf) in m.notifs.iter().enumerate() {
        if let Some((t, g)) = nf.bound_tcb {
            let th = &m.threads[t];
            if !(th.occupied && th.generation == g && th.bound_notif == Some(n)) {
                v.push((
                    "I9 broken-bound-pairing",
                    format!(
                        "notif {} bound to t{} gen {} but TCB says {:?} (gen {}, occupied {})",
                        n, t, g, th.bound_notif, th.generation, th.occupied
                    ),
                ));
            }
        }
    }
    for (t, th) in m.threads.iter().enumerate() {
        if let Some(n) = th.bound_notif {
            if m.notifs[n].bound_tcb != Some((t, th.generation)) {
                v.push((
                    "I9 dangling-bound-notif",
                    format!(
                        "thread {} bound to notif {} but object half is {:?}",
                        t, n, m.notifs[n].bound_tcb
                    ),
                ));
            }
        }
        // `ipc_notified` is a delivery, not a decoration: it must ride
        // a pending wait carrying the notification word.
        if th.notified {
            let ok = th
                .pending
                .and_then(|w| m.wait(w))
                .map(|w| w.notif_word.is_some())
                .unwrap_or(false);
            if !ok {
                v.push((
                    "I9 notified-without-word",
                    format!("thread {} notified but pending {:?} carries no word", t, th.pending),
                ));
            }
        }
    }

    // ── I10: a TimerFire may only land at-or-after the armed instant ─
    // (IPC-FASE5). The drain consults the published clock: the fire's
    // own `at` must satisfy `deadline <= at`. An unarmed wait firing,
    // or a fire ahead of the instant, is the drift the absolute
    // deadline was chosen to remove — flag it.
    for e in m.log.iter() {
        let Event::TimerFire { wait, at, .. } = *e else {
            continue;
        };
        let Some(w) = m.wait(wait) else { continue };
        match w.deadline {
            Some(d) if d <= at => {}
            other => v.push((
                "I10 timer-fired-early",
                format!("wait {} fired at {} with deadline {:?}", wait, at, other),
            )),
        }
    }

    // ── I11: a lapsed bind never parks its owner ────────────────────
    // (IPC-FASE5). `BindLapsed` is the arm-time LAPSED leg: the
    // deadline must already be due (`deadline <= at`), no TimerEvent
    // may be queued (`armed == false`), and the owner may never sit
    // `Blocked` on that wait — it is either mid-syscall (Ready with
    // `flag_timeout` armed) or already resolved past it. A parked
    // lapsed wait is the unobservable hang the leg exists to kill.
    for e in m.log.iter() {
        let Event::BindLapsed {
            wait,
            owner,
            deadline,
            at,
        } = *e
        else {
            continue;
        };
        let Some(w) = m.wait(wait) else { continue };
        if w.armed {
            v.push((
                "I11 lapsed-wait-armed",
                format!("wait {} lapsed at bind but carries an armed TimerEvent", wait),
            ));
        }
        if deadline > at {
            v.push((
                "I11 lapsed-before-due",
                format!("wait {} lapsed at {} with future deadline {}", wait, at, deadline),
            ));
        }
        let th = &m.threads[owner];
        if th.bound_wait == Some(wait) && th.run == RunState::Blocked {
            v.push((
                "I11 lapsed-owner-blocked",
                format!("thread {} blocked on lapsed wait {}", owner, wait),
            ));
        }
    }

    // ── structural sanity (model soundness pins) ────────────────────
    for (id, w) in m.waits.iter().enumerate() {
        let Some(w) = w else { continue };
        // IPC-FASE5: an armed TimerEvent rides an instant — `armed`
        // may drop for a dead event, but may never exist without one.
        if w.armed && w.deadline.is_none() {
            v.push((
                "S armed-without-instant",
                format!("wait {} armed but carries no deadline instant", id),
            ));
        }
        if matches!(w.state, WaitState::Validated | WaitState::Deposited)
            && m.hold != Some(Hold::Commit { wait: id, peer: w.owner })
        {
            v.push((
                "S hold-window-leak",
                format!("wait {} is {:?} outside its commit hold", id, w.state),
            ));
        }
        if w.state.terminal() && m.threads[w.owner].bound_wait == Some(id) {
            v.push(("S terminal-still-bound", format!("wait {} terminal but still bound", id)));
        }
    }
    // NB: wake flags CAN coexist on one thread (a cancel may land on
    // an already-timed-out wait) — exclusivity is a consume property,
    // not a flag property, so no pin lives here.
    for (e, ep) in m.endpoints.iter().enumerate() {
        for id in ep.send_q.iter().chain(ep.recv_q.iter()) {
            match m.wait(*id) {
                Some(w) if w.linked && w.on == Obj::Endpoint(e) => {}
                _ => v.push(("S queue-foreign-node", format!("queue e{} holds {}", e, id))),
            }
        }
    }
    for (n, nf) in m.notifs.iter().enumerate() {
        for id in nf.wait_q.iter() {
            match m.wait(*id) {
                Some(w) if w.linked && w.on == Obj::Notif(n) => {}
                _ => v.push(("S queue-foreign-node", format!("queue n{} holds {}", n, id))),
            }
        }
    }
    v
}

impl Model {
    /// Content fingerprint for dedup — the transition log is excluded
    /// (traces differ; states merge).
    fn fingerprint(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        #[derive(Hash)]
        struct Fp<'a> {
            threads: &'a [Thread; N_THREADS],
            endpoints: &'a [Endpoint; N_ENDPOINTS],
            notifs: &'a [Notif; N_NOTIFS],
            waits: &'a Vec<Option<Wait>>,
            purges: &'a Vec<Purge>,
            unlinks: &'a Vec<Tid>,
            hold: &'a Option<Hold>,
            attempts: u8,
            now: u64,
        }
        let fp = Fp {
            threads: &self.threads,
            endpoints: &self.endpoints,
            notifs: &self.notifs,
            waits: &self.waits,
            purges: &self.purges,
            unlinks: &self.unlinks,
            hold: &self.hold,
            attempts: self.attempts,
            now: self.now,
        };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        fp.hash(&mut h);
        h.finish()
    }
}

/// Depth-first exhaustive exploration up to `MAX_DEPTH` transitions,
/// stopping early at `budget` visited states (0 = unbounded).
/// `exhausted=false` means a bound pruned live branches — the caller
/// decides whether that weakens the verdict.
///
/// Memory: the frontier keeps models (DFS ≈ depth × branching); the
/// seen-set and the parent map keep only 64-bit fingerprints, so the
/// explored graph costs ~48 B/state rather than a full model per
/// state. Violation traces are rebuilt by walking the parent map.
pub fn explore() -> Exploration {
    explore_bounded(0)
}

pub fn explore_bounded(budget: u64) -> Exploration {
    let mut seen: HashSet<u64> = HashSet::new();
    // fingerprint -> (parent fingerprint, action taken to reach it)
    let mut parents: std::collections::HashMap<u64, (u64, Action)> =
        std::collections::HashMap::new();
    let mut stack: Vec<(Model, u64, usize)> = Vec::new();
    let mut violations: Vec<Violation> = Vec::new();
    let mut states: u64 = 0;
    let mut max_depth = 0usize;
    let mut exhausted = true;

    let root = Model::new();
    let root_fp = root.fingerprint();
    seen.insert(root_fp);
    stack.push((root, root_fp, 0));

    let trace_of = |mut fp: u64, parents: &std::collections::HashMap<u64, (u64, Action)>| {
        let mut trace = Vec::new();
        while let Some((p, a)) = parents.get(&fp) {
            trace.push(*a);
            fp = *p;
        }
        trace.reverse();
        trace
    };

    while let Some((m, fp, depth)) = stack.pop() {
        states += 1;
        max_depth = max_depth.max(depth);
        for (inv, detail) in check(&m) {
            violations.push(Violation {
                invariant: inv,
                detail,
                trace: trace_of(fp, &parents),
            });
        }
        if depth >= MAX_DEPTH || (budget != 0 && states >= budget) {
            exhausted = false;
            continue;
        }
        for a in m.enabled() {
            let mut next = m.clone();
            next.step(a);
            let nfp = next.fingerprint();
            if !seen.insert(nfp) {
                continue;
            }
            parents.insert(nfp, (fp, a));
            stack.push((next, nfp, depth + 1));
        }
    }
    Exploration { states, max_depth, violations, exhausted }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Debug-profile gate run: 400k visited states (~seconds in debug;
    /// the release probe and the r01a-host pin run deeper). A run is
    /// "bounded-complete within the spec's constants" — `exhausted`
    /// records whether the frontier drained inside `MAX_DEPTH`.
    #[test]
    fn bounded_exploration_finds_no_invariant_violations() {
        let x = explore_bounded(400_000);
        eprintln!(
            "exploration: {} states, depth {}, exhausted={}",
            x.states, x.max_depth, x.exhausted
        );
        for v in x.violations.iter().take(8) {
            eprintln!("VIOLATION {}: {}\ntrace: {:?}", v.invariant, v.detail, v.trace);
        }
        assert!(x.violations.is_empty(), "{} violation(s)", x.violations.len());
        assert!(x.states > 1_000, "model too thin — only {} states", x.states);
    }

    /// The kani leg uses `Model::is_enabled` (predicate form) where the
    /// explorer uses `enabled()` (enum form) — same guards, different
    /// surface. Drift between the two is caught here: on every walked
    /// state, a broad action sample must agree with `enabled()`.
    #[test]
    fn is_enabled_matches_enabled_on_random_walks() {
        fn sample_action(r: &mut impl FnMut() -> u64) -> Action {
            let wmax = MAX_WAITS as u64;
            let obj = if r() % 2 == 0 {
                Obj::Endpoint((r() % (N_ENDPOINTS as u64 + 1)) as usize)
            } else {
                Obj::Notif((r() % (N_NOTIFS as u64 + 1)) as usize)
            };
            let dir = match r() % 4 {
                0 => Dir::Send,
                1 => Dir::Recv,
                2 => Dir::Call,
                _ => Dir::Wait,
            };
            let t = (r() % (N_THREADS as u64 + 1)) as usize;
            let w = (r() % (wmax + 2)) as usize;
            match r() % 20 {
                0 => Action::Attempt {
                    t,
                    obj,
                    dir,
                    // IPC-FASE5: the full R15 domain — forever, the
                    // lapsed class, near instants, and far-future.
                    deadline: [None, Some(0), Some(r() % 4), Some(u64::MAX)]
                        [(r() % 4) as usize],
                },
                19 => Action::NbAttempt { t, obj, dir },
                1 => Action::Revalidate { wait: w },
                2 => Action::Deposit { wait: w },
                3 => Action::AbortDeposit { wait: w },
                4 => Action::Commit { wait: w },
                5 => Action::Unblock { wait: w },
                6 => Action::Consume { wait: w },
                7 => Action::ConsumeCopyoutFail { wait: w },
                8 => Action::TimerFire { wait: w },
                9 => Action::FirePurge { idx: (r() % 6) as usize },
                10 => Action::Suspend { t },
                11 => Action::UnlinkWaiter { t },
                12 => Action::Resume { t },
                13 => Action::Destroy { obj },
                14 => Action::DrainWait { wait: w },
                15 => Action::DestroyComplete { obj },
                16 => Action::Recycle { t },
                17 => Action::SetWindow {
                    t,
                    window: match r() % 3 {
                        0 => None,
                        _ => Some((r() % 2) as u8),
                    },
                },
                18 => match r() % 4 {
                    0 => Action::BindNotif {
                        t,
                        notif: (r() % 2) as usize,
                    },
                    1 => Action::UnbindNotif { t },
                    _ => Action::Tick,
                },
                _ => {
                    if r() % 4 == 0 {
                        // IPC-FASE4-corr (F-IPC4-REV-2): the
                        // kernel-internal signal paths (IRQ drain,
                        // P37 fault) -- a pre-authenticated nonzero
                        // word through the same consult legs.
                        Action::KernelSignal {
                            notif: (r() % 2) as usize,
                            word: [1u64, 2][(r() % 2) as usize],
                        }
                    } else {
                        Action::Signal {
                            notif: (r() % 2) as usize,
                            badge: [0u64, 1, 2][(r() % 3) as usize],
                        }
                    }
                }
            }
        }
        let mut seed = 0x9E3779B9u64;
        let mut rng = move || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            seed >> 33
        };
        for _walk in 0..300 {
            let mut m = Model::new();
            for _step in 0..40 {
                let acts = m.enabled();
                if acts.is_empty() {
                    break;
                }
                for a in acts
                    .iter()
                    .cloned()
                    .chain((0..24).map(|_| sample_action(&mut rng)))
                {
                    assert_eq!(
                        m.is_enabled(&a),
                        acts.contains(&a),
                        "is_enabled drifted from enabled() on {a:?}"
                    );
                }
                m.step(acts[(rng() as usize) % acts.len()]);
            }
        }
    }

    /// The unbounded run — `cargo test --release -- --ignored`. Slow on
    /// purpose: this is the offline deep check, not a gate.
    #[test]
    #[ignore]
    fn exhaustive_exploration_finds_no_invariant_violations() {
        let x = explore();
        eprintln!(
            "exploration: {} states, depth {}, exhausted={}",
            x.states, x.max_depth, x.exhausted
        );
        assert!(x.violations.is_empty(), "{} violation(s)", x.violations.len());
    }
}
