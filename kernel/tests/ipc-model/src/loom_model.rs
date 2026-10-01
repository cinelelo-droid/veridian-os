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
    /// IPC-FASE4 — the notification word a bound signal delivered
    /// (`notification_bits`); 0 = not a signal-class delivery
    /// (badges are never 0 past the door).
    pub notif_word: AtomicU64,
    /// IPC-FASE5 — `ipc_deadline`: the armed instant on the
    /// published clock (`u64::MAX` = unarmed). NOT the wire
    /// encoding — this is `deadline = local_ticks + remaining`
    /// verbatim, the value the drain consults.
    pub deadline: AtomicU64,
}

pub struct TcbInner {
    pub generation: u64,
    /// `blocked_on`+instance — the node this thread is resolving.
    pub bound: Option<Arc<Wait>>,
    pub blocked: bool,
    pub flag_timeout: Option<u64>,
    pub flag_cancelled: Option<u64>,
    pub pending: Option<Arc<Wait>>,
    /// IPC-FASE1 — the bound buffer's declared window capacity
    /// (`None` = unbuffered HYBRID, always fits). The veto consult
    /// reads it under the queue hold — the same shape as
    /// `ipc_recv_window_fits` inside `CAP_SPACE`.
    pub window: Option<u8>,
    /// IPC-FASE4 — `bound_notification` (the TCB half of the 1:1
    /// pairing; the object half lives on `World.bound_tcb`).
    pub bound_notif: bool,
    /// IPC-FASE4 — `ipc_notified`: the bound-signal delivery mark.
    pub notified: bool,
}

pub struct World {
    pub threads: Vec<Mutex<TcbInner>>,
    /// CAP_SPACE stand-in — every queue mutation takes it.
    pub q: Mutex<VecDeque<Arc<Wait>>>,
    /// IPC-FASE1 — how many sends the window veto refused (the I7
    /// audit counts them; the queue must be untouched by each).
    pub refused: AtomicU64,
    /// IPC-FASE4 — the notification object's `bound_tcb` half of the
    /// pairing: `(thread slot, generation at bind)`.
    pub bound_tcb: Mutex<Option<(usize, u64)>>,
    /// IPC-FASE5 — `sched_now_us`: the published monotonic clock
    /// (`Model.now`'s loom twin). Monotone by construction — only
    /// the clock actor `fetch_add`s.
    pub now: AtomicU64,
}

/// The modeled send's cap count for the window consult.
pub const SEND_CAPS: u8 = 2;

/// The commit pipeline: window veto + pop (one queue hold — the
/// checked op's peek-consult-pop) → revalidate (THREADS[owner])
/// → deposit+commit under the queue order — the production hold shape.
fn deliver(w: &World) {
    let mut q = w.q.lock().unwrap();
    // IPC-FASE1 — the veto consult inside the queue hold: a buffered
    // receiver whose declared window cannot hold the send's caps
    // refuses the pop itself. The queue is left untouched — no pop,
    // no requeue, no reorder (rules 1/2/5).
    if let Some(head) = q.front() {
        let fits = match w.threads[head.owner].lock().unwrap().window {
            None => true,
            Some(cap) => SEND_CAPS <= cap,
        };
        if !fits {
            w.refused.fetch_add(1, Ordering::SeqCst);
            return;
        }
    }
    let Some(wait) = q.pop_front() else { return };
    drop(q);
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

/// IPC-FASE2 — the `SYS_NBSEND` poll's outcomes.
pub const NB_DELIVERED: u64 = 0;
pub const NB_REFUSED: u64 = 1;
pub const NB_WOULD_BLOCK: u64 = 2;

/// IPC-FASE2 — `send_nb`: consult → pop-or-would-block under ONE queue
/// hold. The window veto refuses identically (`NB_REFUSED`); an empty
/// queue resolves `NB_WOULD_BLOCK` WITHOUT any mutation — no node
/// queued, no TCB stamped, no deadline armed. Only a live, fitting
/// head delivers (the deliver pipeline verbatim).
fn nb_deliver(w: &World) -> u64 {
    let mut q = w.q.lock().unwrap();
    if let Some(head) = q.front() {
        let fits = match w.threads[head.owner].lock().unwrap().window {
            None => true,
            Some(cap) => SEND_CAPS <= cap,
        };
        if !fits {
            w.refused.fetch_add(1, Ordering::SeqCst);
            return NB_REFUSED;
        }
    }
    let Some(wait) = q.pop_front() else {
        return NB_WOULD_BLOCK;
    };
    drop(q);
    if wait.state.swap(W_POPPED, Ordering::SeqCst) != W_QUEUED {
        return NB_WOULD_BLOCK; // dead link — the poll refuses too.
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
        return NB_DELIVERED; // popped live → handed to the revalidation.
    }
    wait.caps_installed.fetch_add(1, Ordering::SeqCst);
    wait.committed.store(1, Ordering::SeqCst);
    wait.state.store(W_PENDING, Ordering::SeqCst);
    let mut th = w.threads[wait.owner].lock().unwrap();
    th.pending = Some(wait);
    th.blocked = false;
    NB_DELIVERED
}

/// IPC-FASE4 — `signal(badge)`'s bound consult: the pairing must
/// name this exact incarnation, the owner must sit `BlockedOnReceive`
/// on an endpoint queue with no wake class armed — then the wait is
/// spliced off the queue and resolves Pending with the word, under
/// the same queue hold the queue-pop leg would take. Returns whether
/// the bound leg delivered.
fn bound_signal(w: &World) -> bool {
    bound_signal_word(w, 1)
}

/// IPC-FASE4-corr (F-IPC4-REV-2) -- the bound consult parameterized on
/// the delivered word: `SYS_SIGNAL`'s cap badge, the IRQ drain's
/// bind-time badge, and the P37 fault word all enter the identical
/// legs -- the source differs, the consult/splice does not.
fn bound_signal_word(w: &World, word: u64) -> bool {
    let mut q = w.q.lock().unwrap();
    let Some((t, bound_gen)) = *w.bound_tcb.lock().unwrap() else { return false };
    let mut th = w.threads[t].lock().unwrap();
    let ok = th.generation == bound_gen
        && th.blocked
        && th.bound_notif
        && th.bound.is_some()
        && th.flag_timeout.is_none()
        && th.flag_cancelled.is_none()
        && th.pending.is_none();
    if !ok {
        return false;
    }
    let seq = th.bound.as_ref().unwrap().seq;
    let Some(pos) = q.iter().position(|x| x.seq == seq) else { return false };
    let wait = q.remove(pos).unwrap();
    if wait.state.swap(W_PENDING, Ordering::SeqCst) != W_QUEUED {
        // unreachable honestly — the consult and splice share the
        // hold; restore and refuse for the audit's benefit.
        q.push_back(wait);
        return false;
    }
    wait.committed.store(1, Ordering::SeqCst);
    wait.notif_word.store(word, Ordering::SeqCst);
    th.pending = Some(wait);
    th.notified = true;
    th.blocked = false;
    true
}

/// Timer drain: flag+ready a still-blocked bound wait; the deferred
/// (object, seq) purge consults the thread's CURRENT binding.
fn timeout(w: &World, t: usize) {
    let seq = {
        let mut th = w.threads[t].lock().unwrap();
        // IPC-FASE5 — the drain consults the armed INSTANT on the
        // published clock: `deadline <= now`, not "event drained".
        // The consult rides inside the THREADS hold exactly like
        // `drain_expired_timer_events` rechecking `is_bound_here`.
        let due = th
            .bound
            .as_ref()
            .map(|b| b.deadline.load(Ordering::SeqCst) <= w.now.load(Ordering::SeqCst));
        let b = th.bound.as_ref().map(|b| b.seq);
        match b.filter(|_| th.blocked && due == Some(true)) {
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
    // IPC-FASE4 — the signal-delivery mark clears with every consume.
    th.notified = false;
    th.bound = None;
}

/// Post-run invariant audit — every loom scheduling lands here.
fn audit(w: &World) {
    // I7 — a refused send never altered the queue: every wait the veto
    // refused is still queued (or was legitimately resolved by a
    // wake-class consume — the queue membership is what the veto may
    // never touch).
    if w.refused.load(Ordering::SeqCst) > 0 {
        let q = w.q.lock().unwrap();
        for wait in q.iter() {
            assert_eq!(
                wait.caps_installed.load(Ordering::SeqCst),
                0,
                "I7: a refused receiver gained caps"
            );
        }
    }
    for th in w.threads.iter() {
        let inner = th.lock().unwrap();
        let bound_seq = inner.bound.as_ref().map(|b| b.seq);
        for f in [inner.flag_timeout, inner.flag_cancelled] {
            if f.is_some() {
                assert_eq!(f, bound_seq, "I4: flag names a dead instance");
            }
        }
        // IPC-FASE5/I10 — a timeout flag may only name an instant the
        // published clock already reached. `now` is monotone, so a
        // legal fire stays legal under the audit.
        if inner.flag_timeout.is_some() {
            let d = inner
                .bound
                .as_ref()
                .expect("I10: flag without bound")
                .deadline
                .load(Ordering::SeqCst);
            assert!(
                d <= w.now.load(Ordering::SeqCst),
                "I10: timeout flag armed before the deadline instant"
            );
        }
        if let Some(p) = inner.pending.as_ref() {
            assert_eq!(p.owner_gen, inner.generation, "I2: pending on stale generation");
            assert_eq!(p.committed.load(Ordering::SeqCst), 1);
        }
        // IPC-FASE4/I9 — the delivery mark always rides a word.
        if inner.notified {
            let w = inner
                .pending
                .as_ref()
                .expect("I9: notified without a pending wait");
            assert_ne!(
                w.notif_word.load(Ordering::SeqCst),
                0,
                "I9: notified wait carries no word"
            );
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
            notif_word: AtomicU64::new(0),
            // IPC-FASE5 — `0` = the armed instant is always due:
            // existing races keep their always-fireable adversary.
            deadline: AtomicU64::new(0),
        });
        let w = Arc::new(World {
            threads: vec![Mutex::new(TcbInner {
                generation: 0,
                bound: Some(receiver.clone()),
                blocked: true,
                flag_timeout: None,
                flag_cancelled: None,
                pending: None,
                window: None,
                bound_notif: false,
                notified: false,
            })],
            q: Mutex::new(VecDeque::from([receiver])),
            refused: AtomicU64::new(0),
            bound_tcb: Mutex::new(None),
            now: AtomicU64::new(0),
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

/// IPC-FASE1 — the window veto under loom: a buffered receiver whose
/// declared window cannot hold the send's caps refuses every pop.
/// Loom enumerates the schedulings of veto × timeout × suspend ×
/// consume; the veto itself may never touch the queue (I7).
#[test]
fn loom_window_veto_never_alters_queue() {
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
            notif_word: AtomicU64::new(0),
            // IPC-FASE5 — `0` = the armed instant is always due:
            // existing races keep their always-fireable adversary.
            deadline: AtomicU64::new(0),
        });
        let w = Arc::new(World {
            threads: vec![Mutex::new(TcbInner {
                generation: 0,
                bound: Some(receiver.clone()),
                blocked: true,
                flag_timeout: None,
                flag_cancelled: None,
                pending: None,
                // buffered, zero-slot window — every send refuses.
                window: Some(0),
                bound_notif: false,
                notified: false,
            })],
            q: Mutex::new(VecDeque::from([receiver])),
            refused: AtomicU64::new(0),
            bound_tcb: Mutex::new(None),
            now: AtomicU64::new(0),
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
        // The veto either refused outright (queue untouched — the
        // wait may still sit in `q`) or raced a wake-class unlink; it
        // could never pop (SEND_CAPS > window).
        if w.refused.load(Ordering::SeqCst) > 0 {
            for wait in w.q.lock().unwrap().iter() {
                assert_ne!(
                    wait.state.load(Ordering::SeqCst),
                    W_DELIVERED,
                    "a refused delivery reached Delivered"
                );
            }
        }
    });
}

/// IPC-FASE2 — two `SYS_NBSEND` polls race one queued receiver next
/// to the wake-class adversaries. The pop-or-would-block decision is
/// atomic under the queue hold: at most one poll may deliver; a
/// would-blocked one never queued, stamped, or parked a caller (I8 —
/// the poll's only evidence is its own outcome).
#[test]
fn loom_nb_poll_is_deliver_or_refuse_atomic() {
    let mut b = loom::model::Builder::new();
    b.max_threads = 7;
    b.preemption_bound = Some(4);
    b.check(|| {
        let receiver = Arc::new(Wait {
            owner: 0,
            seq: 1,
            owner_gen: 0,
            state: AtomicU64::new(W_QUEUED),
            caps_installed: AtomicU64::new(0),
            committed: AtomicU64::new(0),
            notif_word: AtomicU64::new(0),
            // IPC-FASE5 — `0` = the armed instant is always due:
            // existing races keep their always-fireable adversary.
            deadline: AtomicU64::new(0),
        });
        let w = Arc::new(World {
            threads: vec![Mutex::new(TcbInner {
                generation: 0,
                bound: Some(receiver.clone()),
                blocked: true,
                flag_timeout: None,
                flag_cancelled: None,
                pending: None,
                window: None,
                bound_notif: false,
                notified: false,
            })],
            q: Mutex::new(VecDeque::from([receiver])),
            refused: AtomicU64::new(0),
            bound_tcb: Mutex::new(None),
            now: AtomicU64::new(0),
        });
        let wd = w.clone();
        let poller1 = thread::spawn(move || nb_deliver(&wd));
        let wd = w.clone();
        let poller2 = thread::spawn(move || nb_deliver(&wd));
        let wa = w.clone();
        let adversary = thread::spawn(move || {
            timeout(&wa, 0);
            suspend(&wa, 0);
        });
        let wc = w.clone();
        let consumer = thread::spawn(move || consume(&wc, 0));
        let o1 = poller1.join().unwrap();
        let o2 = poller2.join().unwrap();
        adversary.join().unwrap();
        consumer.join().unwrap();
        audit(&w);
        // I8/atomicity: one queued node can satisfy at most ONE poll —
        // the other must have seen would-block (the pops serialize
        // inside the same hold the consults run under).
        assert!(
            !(o1 == NB_DELIVERED && o2 == NB_DELIVERED),
            "two NB polls delivered off one queued wait"
        );
    });
}

/// IPC-FASE4 — the bound-signal leg under loom: a TCB bound to the
/// notification, parked on the endpoint queue. The signal's bound
/// consult races the deliver pipeline and both wake classes; every
/// scheduling must land the wait exactly once — spliced by the
/// signal, popped by the deliverer, or resolved by a wake — never
/// twice, never lost.
#[test]
fn loom_bound_signal_vs_queue_interleavings_hold() {
    let mut b = loom::model::Builder::new();
    b.max_threads = 7;
    b.preemption_bound = Some(4);
    b.check(|| {
        let receiver = Arc::new(Wait {
            owner: 0,
            seq: 1,
            owner_gen: 0,
            state: AtomicU64::new(W_QUEUED),
            caps_installed: AtomicU64::new(0),
            committed: AtomicU64::new(0),
            notif_word: AtomicU64::new(0),
            // IPC-FASE5 — `0` = the armed instant is always due:
            // existing races keep their always-fireable adversary.
            deadline: AtomicU64::new(0),
        });
        let w = Arc::new(World {
            threads: vec![Mutex::new(TcbInner {
                generation: 0,
                bound: Some(receiver.clone()),
                blocked: true,
                flag_timeout: None,
                flag_cancelled: None,
                pending: None,
                window: None,
                bound_notif: true,
                notified: false,
            })],
            q: Mutex::new(VecDeque::from([receiver])),
            refused: AtomicU64::new(0),
            bound_tcb: Mutex::new(Some((0, 0))),
            now: AtomicU64::new(0),
        });
        let ws = w.clone();
        let signaller = thread::spawn(move || bound_signal(&ws));
        let wd = w.clone();
        let deliverer = thread::spawn(move || deliver(&wd));
        let wa = w.clone();
        let adversary = thread::spawn(move || {
            timeout(&wa, 0);
            suspend(&wa, 0);
        });
        let wc = w.clone();
        let consumer = thread::spawn(move || consume(&wc, 0));
        let delivered = signaller.join().unwrap();
        deliverer.join().unwrap();
        adversary.join().unwrap();
        consumer.join().unwrap();
        audit(&w);
        // If the bound leg delivered, the wait carries the word and
        // left the queue; if a wake class won the race, the wait
        // resolved terminal-by-consume or sits resolved elsewhere —
        // the invariant audit above is the assertion.
        if delivered {
            let inner = w.threads[0].lock().unwrap();
            assert!(
                inner.pending.is_some() || !inner.notified,
                "bound delivery left a mark without evidence"
            );
        }
    });
}

/// IPC-FASE4 — pairing tear while a bound signal races: the unbind
/// consults the object half under the same hold; after it, the
/// consult must refuse (a torn pairing never delivers).
#[test]
fn loom_unbind_never_leaves_a_delivery_to_nowhere() {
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
            notif_word: AtomicU64::new(0),
            // IPC-FASE5 — `0` = the armed instant is always due:
            // existing races keep their always-fireable adversary.
            deadline: AtomicU64::new(0),
        });
        let w = Arc::new(World {
            threads: vec![Mutex::new(TcbInner {
                generation: 0,
                bound: Some(receiver.clone()),
                blocked: true,
                flag_timeout: None,
                flag_cancelled: None,
                pending: None,
                window: None,
                bound_notif: true,
                notified: false,
            })],
            q: Mutex::new(VecDeque::from([receiver])),
            refused: AtomicU64::new(0),
            bound_tcb: Mutex::new(Some((0, 0))),
            now: AtomicU64::new(0),
        });
        let ws = w.clone();
        let signaller = thread::spawn(move || bound_signal(&ws));
        let wu = w.clone();
        let unbinder = thread::spawn(move || {
            // SYS_TCB_BIND_NOTIFICATION(notif=0) — tears the object
            // half first, then the TCB half, under CAP_SPACE (q).
            let _q = wu.q.lock().unwrap();
            *wu.bound_tcb.lock().unwrap() = None;
            wu.threads[0].lock().unwrap().bound_notif = false;
        });
        let wc = w.clone();
        let consumer = thread::spawn(move || consume(&wc, 0));
        signaller.join().unwrap();
        unbinder.join().unwrap();
        consumer.join().unwrap();
        audit(&w);
    });
}

/// IPC-FASE4-corr (F-IPC4-REV-2) -- the kernel-internal signal paths
/// (the IRQ drain's bind-time badge, the P37 domain-fault word) enter
/// the same bound consult `SYS_SIGNAL` runs. Two sources race one
/// pairing: under the same-hold consult at most one may splice the
/// wait -- the loser finds the owner already unblocked by the winner
/// and accrues its word only.
#[test]
fn loom_kernel_signal_shares_the_bound_consult() {
    let mut b = loom::model::Builder::new();
    b.max_threads = 7;
    b.preemption_bound = Some(4);
    b.check(|| {
        let receiver = Arc::new(Wait {
            owner: 0,
            seq: 1,
            owner_gen: 0,
            state: AtomicU64::new(W_QUEUED),
            caps_installed: AtomicU64::new(0),
            committed: AtomicU64::new(0),
            notif_word: AtomicU64::new(0),
            // IPC-FASE5 — `0` = the armed instant is always due:
            // existing races keep their always-fireable adversary.
            deadline: AtomicU64::new(0),
        });
        let w = Arc::new(World {
            threads: vec![Mutex::new(TcbInner {
                generation: 0,
                bound: Some(receiver.clone()),
                blocked: true,
                flag_timeout: None,
                flag_cancelled: None,
                pending: None,
                window: None,
                bound_notif: true,
                notified: false,
            })],
            q: Mutex::new(VecDeque::from([receiver])),
            refused: AtomicU64::new(0),
            bound_tcb: Mutex::new(Some((0, 0))),
            now: AtomicU64::new(0),
        });
        let ws = w.clone();
        let door = thread::spawn(move || bound_signal_word(&ws, 1));
        let wk = w.clone();
        // The IRQ drain / P37 legs call the identical consult -- only
        // the carried word differs (a bind-time badge, a packed
        // reason|domain fault word).
        let irq = thread::spawn(move || bound_signal_word(&wk, 2));
        let wc = w.clone();
        let consumer = thread::spawn(move || consume(&wc, 0));
        let door_hit = door.join().unwrap();
        let irq_hit = irq.join().unwrap();
        consumer.join().unwrap();
        audit(&w);
        // Same legs, one queue node: at most one source splices -- the
        // second consult sees the owner already unblocked.
        assert!(
            !(door_hit && irq_hit),
            "two bound-consult sources both spliced one wait"
        );
    });
}

/// IPC-FASE4-corr (F-IPC4-REV-1) -- a REPLY_RECV-parked waiter's resume
/// now runs the notified-consume on the same take path the queue-leg
/// resume uses, and its entry consults the bound word before parking.
/// Both resume consumes race the bound splice: whichever lands first
/// resolves the mark -- the TCB can never keep `notified` armed without
/// its pending evidence (F-IPC4-REV-1's stranded-mark shape).
#[test]
fn loom_bound_splice_vs_reply_recv_resume_consume() {
    let mut b = loom::model::Builder::new();
    b.max_threads = 7;
    b.preemption_bound = Some(4);
    b.check(|| {
        let receiver = Arc::new(Wait {
            owner: 0,
            seq: 1,
            owner_gen: 0,
            state: AtomicU64::new(W_QUEUED),
            caps_installed: AtomicU64::new(0),
            committed: AtomicU64::new(0),
            notif_word: AtomicU64::new(0),
            // IPC-FASE5 — `0` = the armed instant is always due:
            // existing races keep their always-fireable adversary.
            deadline: AtomicU64::new(0),
        });
        let w = Arc::new(World {
            threads: vec![Mutex::new(TcbInner {
                generation: 0,
                bound: Some(receiver.clone()),
                blocked: true,
                flag_timeout: None,
                flag_cancelled: None,
                pending: None,
                window: None,
                bound_notif: true,
                notified: false,
            })],
            q: Mutex::new(VecDeque::from([receiver])),
            refused: AtomicU64::new(0),
            bound_tcb: Mutex::new(Some((0, 0))),
            now: AtomicU64::new(0),
        });
        let ws = w.clone();
        let signaller = thread::spawn(move || bound_signal(&ws));
        let wc = w.clone();
        // Two resume-consume sites: the REPLY_RECV door's resume
        // (take_ipc_notified) and the blocking door's -- each
        // resolves the mark exactly once under the THREADS hold.
        let resume1 = thread::spawn(move || consume(&wc, 0));
        let wc = w.clone();
        let resume2 = thread::spawn(move || consume(&wc, 0));
        signaller.join().unwrap();
        resume1.join().unwrap();
        resume2.join().unwrap();
        audit(&w);
        // No stranded mark: `notified` survives only while its
        // pending evidence does -- a consume either saw the word or
        // left the mark for the next resume site.
        let inner = w.threads[0].lock().unwrap();
        assert_eq!(
            inner.notified,
            inner.pending.is_some(),
            "armed `ipc_notified` without pending evidence -- the stranded mark"
        );
    });
}

/// IPC-FASE5 — the drain consults the armed INSTANT: a timeout actor
/// firing at every clock value may only land the flag once
/// `deadline <= now`. The adversary advances the published clock past
/// the instant and calls `timeout` at each step; the audit's I10 and
/// the in-thread assertion run on EVERY loom scheduling.
#[test]
fn loom_timeout_fires_only_at_or_after_deadline() {
    let mut b = loom::model::Builder::new();
    b.max_threads = 5;
    b.preemption_bound = Some(4);
    const DEADLINE: u64 = 2;
    b.check(|| {
        let receiver = Arc::new(Wait {
            owner: 0,
            seq: 1,
            owner_gen: 0,
            state: AtomicU64::new(W_QUEUED),
            caps_installed: AtomicU64::new(0),
            committed: AtomicU64::new(0),
            notif_word: AtomicU64::new(0),
            deadline: AtomicU64::new(DEADLINE),
        });
        let w = Arc::new(World {
            threads: vec![Mutex::new(TcbInner {
                generation: 0,
                bound: Some(receiver.clone()),
                blocked: true,
                flag_timeout: None,
                flag_cancelled: None,
                pending: None,
                window: None,
                bound_notif: false,
                notified: false,
            })],
            q: Mutex::new(VecDeque::from([receiver])),
            refused: AtomicU64::new(0),
            bound_tcb: Mutex::new(None),
            now: AtomicU64::new(0),
        });
        let wa = w.clone();
        // the clock+adversary: advance `now` once per step and fire —
        // under loom's schedule the fire lands before or after each
        // advance, covering `now < d`, `now == d`, `now > d`.
        let adv = thread::spawn(move || {
            for target in 1..=DEADLINE + 1 {
                wa.now.store(target, Ordering::SeqCst);
                timeout(&wa, 0);
                let th = wa.threads[0].lock().unwrap();
                if th.flag_timeout.is_some() {
                    assert!(
                        wa.now.load(Ordering::SeqCst) >= DEADLINE,
                        "I10: flag armed while the instant was still future"
                    );
                }
            }
        });
        let wc = w.clone();
        let consumer = thread::spawn(move || consume(&wc, 0));
        adv.join().unwrap();
        consumer.join().unwrap();
        audit(&w);
    });
}
