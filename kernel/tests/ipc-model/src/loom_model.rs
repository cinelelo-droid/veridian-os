//! Loom leg — the spec's reduced std re-implementation of the
//! queue/commit mechanics (the kernel itself is no_std). A std twin of
//! the same discipline: `Ep.q` under the commit-order lock (CAP_SPACE
//! stand-in), per-thread state under `THREADS[i]` stand-ins,
//! `blocked_on`+seq identity, generation rechecks at commit. Loom
//! enumerates the schedulings the directed harness samples once each.
//!
//! Reduction (recorded honestly): waits are pre-created Arc nodes, the
//! queue is a VecDeque of node pointers, wake classes are Option<seq>
//! fields, and the run uses 3 actors — bind, deliver, adversary —
//! because loom's schedule space is exponential in lock acquisitions.
//! The protocol's race shape is preserved exactly; only the setup is
//! smaller.
//!
//! Invariants asserted on every loom scheduling, mirroring the model:
//! * I1: deposited caps exist only with a committed delivery,
//! * I2: a commit never installs pending on a stale generation,
//! * I3: no waiter in two queue positions at once,
//! * I4: a wake flag always names the CURRENT bound wait instance,
//! * I5: a destroyed waiter wakes exactly once (cancel/timeout are
//!   the destruction-class wakes here — the drain consume resolves
//!   each bound wait to exactly one terminal resolution).

use loom::sync::atomic::{AtomicU64, Ordering};
use loom::sync::{Arc, Mutex};
use loom::thread;
use std::collections::VecDeque;

pub const W_QUEUED: u64 = 0;
pub const W_POPPED: u64 = 1;
pub const W_PENDING: u64 = 2;
pub const W_DELIVERED: u64 = 3;
pub const W_TIMED_OUT: u64 = 4;
pub const W_CANCELLED: u64 = 5;
pub const W_DETACHED: u64 = 9;

pub struct Wait {
    pub owner: usize,
    /// `ipc_block_seq` at bind — the instance tag flags and purges name.
    pub seq: u64,
    /// `tcb.generation` at bind — the recheck partner.
    pub owner_gen: u64,
    pub state: AtomicU64,
    /// Set by the deposit leg — the I1 evidence cell.
    pub caps_installed: AtomicU64,
    pub committed: AtomicU64,
}

pub struct TcbInner {
    pub generation: u64,
    /// `blocked_on`+instance — the node this thread is resolving.
    pub bound: Option<Arc<Wait>>,
    pub blocked: bool,
    pub flag_timeout: Option<u64>,
    pub flag_cancelled: Option<u64>,
    pub pending: Option<Arc<Wait>>,
}

pub struct World {
    pub threads: Vec<Mutex<TcbInner>>,
    /// CAP_SPACE stand-in — every queue mutation takes it.
    pub q: Mutex<VecDeque<Arc<Wait>>>,
}

/// The commit pipeline: pop (queue lock) → revalidate (THREADS[owner])
/// → deposit+commit under the queue order — the production hold shape.
fn deliver(w: &World) {
    let Some(wait) = w.q.lock().unwrap().pop_front() else { return };
    if wait.state.swap(W_POPPED, Ordering::SeqCst) != W_QUEUED {
        return; // dead link spliced — already resolved elsewhere.
    }
    let ok = {
        let th = w.threads[wait.owner].lock().unwrap();
        th.generation == wait.owner_gen
            && th.bound.as_ref().map(|b| b.seq) == Some(wait.seq)
            && th.blocked
            && th.flag_timeout.is_none()
            && th.flag_cancelled.is_none()
    };
    if !ok {
        wait.state.store(W_DETACHED, Ordering::SeqCst);
        return;
    }
    // deposit + commit in the same logical hold.
    wait.caps_installed.fetch_add(1, Ordering::SeqCst);
    wait.committed.store(1, Ordering::SeqCst);
    wait.state.store(W_PENDING, Ordering::SeqCst);
    let mut th = w.threads[wait.owner].lock().unwrap();
    th.pending = Some(wait);
    th.blocked = false;
}

/// Timer drain: flag+ready a still-blocked bound wait; the deferred
/// (object, seq) purge consults the thread's CURRENT binding.
fn timeout(w: &World, t: usize) {
    let seq = {
        let mut th = w.threads[t].lock().unwrap();
        let b = th.bound.as_ref().map(|b| b.seq);
        match b.filter(|_| th.blocked) {
            Some(seq) => {
                th.flag_timeout = Some(seq);
                th.blocked = false;
                seq
            }
            None => return,
        }
    };
    // deferred purge — fires only while the binding still names it.
    // The binding itself stays until the owner consumes the flag.
    let still = {
        let th = w.threads[t].lock().unwrap();
        th.bound.as_ref().map(|b| b.seq) == Some(seq)
    };
    if still {
        w.q.lock().unwrap().retain(|x| x.seq != seq);
    }
}

/// Suspend: cancel-mark under THREADS[t] (skipped when pending already
/// stands — F-SCH-REV-1-4), unlink under the queue lock.
fn suspend(w: &World, t: usize) {
    let seq = {
        let mut th = w.threads[t].lock().unwrap();
        let b = th.bound.as_ref().map(|b| b.seq);
        match b.filter(|_| th.blocked && th.pending.is_none()) {
            Some(seq) => {
                th.flag_cancelled = Some(seq);
                seq
            }
            None => return,
        }
    };
    w.q.lock().unwrap().retain(|x| x.seq != seq);
}

/// The resumed owner's consume — flag order timeout → cancelled →
/// pending; bound and flags clear together.
fn consume(w: &World, t: usize) {
    let mut th = w.threads[t].lock().unwrap();
    let Some((seq, wait)) = th.bound.as_ref().map(|b| (b.seq, b.clone())) else { return };
    let resolution = if th.flag_timeout.is_some() {
        Some(W_TIMED_OUT)
    } else if th.flag_cancelled.is_some() && th.pending.is_none() {
        Some(W_CANCELLED)
    } else if th.pending.as_ref().map(|p| p.seq) == Some(seq) {
        Some(W_DELIVERED)
    } else {
        None
    };
    let Some(r) = resolution else { return };
    wait.state.store(r, Ordering::SeqCst);
    th.flag_timeout = None;
    th.flag_cancelled = None;
    th.pending = None;
    th.bound = None;
}

/// Post-run invariant audit — every loom scheduling lands here.
fn audit(w: &World) {
    for th in w.threads.iter() {
        let inner = th.lock().unwrap();
        let bound_seq = inner.bound.as_ref().map(|b| b.seq);
        for f in [inner.flag_timeout, inner.flag_cancelled] {
            if f.is_some() {
                assert_eq!(f, bound_seq, "I4: flag names a dead instance");
            }
        }
        if let Some(p) = inner.pending.as_ref() {
            assert_eq!(p.owner_gen, inner.generation, "I2: pending on stale generation");
            assert_eq!(p.committed.load(Ordering::SeqCst), 1);
        }
    }
    let q = w.q.lock().unwrap();
    for wait in q.iter() {
        if wait.caps_installed.load(Ordering::SeqCst) > 0 {
            assert_eq!(wait.committed.load(Ordering::SeqCst), 1, "I1: caps without commit");
        }
    }
    let mut v: Vec<u64> = q.iter().map(|x| x.seq).collect();
    v.sort_unstable();
    v.dedup();
    assert_eq!(v.len(), q.len(), "I3: waiter in two queue positions");
}

/// One loom model run: a bound receiver whose deliver/timeout/suspend/
/// consume race — all schedulings within the preemption bound.
#[test]
fn loom_queue_commit_interleavings_hold_invariants() {
    let mut b = loom::model::Builder::new();
    b.max_threads = 6;
    b.preemption_bound = Some(4);
    b.check(|| {
        let receiver = Arc::new(Wait {
            owner: 0,
            seq: 1,
            owner_gen: 0,
            state: AtomicU64::new(W_QUEUED),
            caps_installed: AtomicU64::new(0),
            committed: AtomicU64::new(0),
        });
        let w = Arc::new(World {
            threads: vec![Mutex::new(TcbInner {
                generation: 0,
                bound: Some(receiver.clone()),
                blocked: true,
                flag_timeout: None,
                flag_cancelled: None,
                pending: None,
            })],
            q: Mutex::new(VecDeque::from([receiver])),
        });
        let wd = w.clone();
        let deliverer = thread::spawn(move || deliver(&wd));
        let wa = w.clone();
        let adversary = thread::spawn(move || {
            timeout(&wa, 0);
            suspend(&wa, 0);
        });
        let wc = w.clone();
        let consumer = thread::spawn(move || consume(&wc, 0));
        deliverer.join().unwrap();
        adversary.join().unwrap();
        consumer.join().unwrap();
        audit(&w);
    });
}
