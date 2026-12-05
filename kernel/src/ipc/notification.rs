//! # Notification
//!
//! Bitwise asynchronous signaling.
//!
//! Uses zero-dynamic-allocation intrusive list queue.

<<<<<<< HEAD
use crate::cap::capability::ObjectHandle;
use crate::ipc::endpoint::PoppedPeer;
=======
use crate::sched::lifetime::TcbIdentity;
>>>>>>> origin/solo-integration
use crate::sched::scheduler::{MAX_THREADS, THREADS};
use crate::sched::tcb::{BlockedOn, ThreadState};

/// A notification object for asynchronous bitwise signaling.
pub struct Notification {
    /// The bitwise-OR'd word containing pending signals.
    pub word: u64,
    /// Queue of thread indices waiting for a signal (intrusive list head/tail).
    head: Option<usize>,
    tail: Option<usize>,
    /// a-sch-corr (F-SCH-1-2): this notification's own registry handle,
    /// stamped by `CapabilitySpace::alloc_notification`. Every queued
    /// waiter's `blocked_on` names this exact (id, generation) — a stale
    /// or relocated link fails the comparison and refuses delivery.
    /// `ObjectHandle::NONE` for a not-registry-allocated fixture.
    self_handle: ObjectHandle,
    /// IPC-FASE4: the bound TCB — `(thread_idx, generation)` installed
    /// by `SYS_TCB_BIND_NOTIFICATION` under one
    /// `CAP_SPACE -> THREADS[target]` hold, 1:1 with
    /// `Tcb.bound_notification`. The signal delivery consult reads it
    /// first: a bound thread blocked in `BlockedOnReceive` on an
    /// endpoint is spliced out of that queue and takes the word.
    bound_tcb: Option<(usize, u64)>,
}

/// IPC-FASE4-corr (F-IPC4-REV-2): the delivery shape
/// `signal_and_consume` reached -- one atomic consult+pop under the
/// caller's CAP_SPACE hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalConsume {
    /// The bound consult hit: the bound TCB sits `BlockedOnReceive`
    /// on `endpoint`. The word is NOT consumed on this leg -- the
    /// caller splices the waiter out of the endpoint queue
    /// (`remove_thread`) and takes the word (`take_word`) under the
    /// same hold, mirroring the door's BoundWaiter arm.
    BoundWaiter {
        thread_idx: usize,
        /// w25-ipc-signal-gen (F-IPC-1): the bound pairing's
        /// generation validated at consult time -- carried to the
        /// caller's write+wake so a slot recycled post-hold drops
        /// the delivery.
        generation: u64,
        endpoint: ObjectHandle,
    },
    /// The head wait-queue waiter popped -- carries the accumulated
    /// word verbatim plus the generation `pop_wait` captured under
    /// the same hold (F-IPC-1): the caller's write+wake revalidates
    /// (thread_idx, generation) so a recycled slot never inherits
    /// the wake.
    QueueWaiter {
        thread_idx: usize,
        generation: u64,
        word: u64,
    },
    /// Nothing consumable -- the word accrued on the object.
    Idle,
}

impl Notification {
    /// Create a new notification object.
    pub const fn new() -> Self {
        Self {
            word: 0,
            head: None,
            tail: None,
            self_handle: ObjectHandle::NONE,
            bound_tcb: None,
        }
    }

    /// IPC-FASE4: bind/unbind the pairing (the kernel side — the TCB
    /// half is written by the same hold in `bind_notification_to_tcb`).
    pub fn set_bound_tcb(&mut self, bound: Option<(usize, u64)>) {
        self.bound_tcb = bound;
    }

    pub fn bound_tcb(&self) -> Option<(usize, u64)> {
        self.bound_tcb
    }

    /// IPC-FASE4 (ADR-IPC-FASE4, decision B.7): the bound-delivery
    /// consult — returns `(thread_idx, endpoint_handle)` iff the bound
    /// thread is still the recorded incarnation, currently
    /// `BlockedOnReceive` on an endpoint with a clean wait flag set
    /// (no armed cancel/timeout/destroy/reply-loss markers, no reply
    /// binding, not dying). Called under the caller's `CAP_SPACE` hold;
    /// takes `THREADS[idx]` for the consult (the legal order). The
    /// caller splices the thread out of the returned endpoint's queue
    /// with `remove_thread` — the same identity-gated unlink every
    /// purge path uses. Any answer that fails a check returns `None`
    /// and the signal falls through to the wait-queue leg — exactly
    /// the seL4 consult order.
    /// w25-ipc-signal-gen (F-IPC-1): the consult returns the
    /// validated bound generation alongside the (idx, endpoint)
    /// pair so the caller's post-hold write+wake revalidates the
    /// same incarnation -- a slot recycled between this consult and
    /// the delivery's wake is a different thread.
    pub fn bound_endpoint_wait(&self) -> Option<(usize, u64, ObjectHandle)> {
        let (idx, bound_gen) = self.bound_tcb?;
        let guard = THREADS[idx].lock();
        let entry = guard.as_ref()?;
        let t = &entry.tcb;
        if t.generation != bound_gen
            || t.state != ThreadState::BlockedOnReceive
            || t.dying
            || t.reply_thread.is_some()
            || t.ipc_timed_out
            || t.ipc_wait_cancelled
            || t.ipc_object_destroyed
            || t.ipc_reply_lost
            // Pairing symmetry: the TCB half must name THIS
            // notification — a one-sided `bound_tcb` residue never
            // delivers.
            || t.bound_notification != Some(self.self_handle)
        {
            return None;
        }
        match t.blocked_on {
            Some(BlockedOn::Endpoint(handle)) => Some((idx, bound_gen, handle)),
            _ => None,
        }
    }

    /// a-sch-corr (F-SCH-1-2): stamp the registry handle this notification
    /// was allocated under — called once by `alloc_notification`.
    pub fn set_self_handle(&mut self, handle: ObjectHandle) {
        self.self_handle = handle;
    }

    /// a-sch-corr (F-SCH-1-2b): true iff the candidate's blocked links are
    /// bound to THIS notification — a stale/relocated link refuses
    /// delivery and is unlinked like a dying peer.
    fn is_bound_here(&self, bound: Option<BlockedOn>) -> bool {
        bound == Some(BlockedOn::Notification(self.self_handle))
    }

    /// sch-r1-corr (F-SCH-REV-1-1): the append direction of the identity
    /// discipline — a tail cursor is a write-through capability only
    /// while the node it names is still bound to THIS notification. A
    /// stale cursor names a node whose `next_blocked` is its LIVE link
    /// in a foreign queue: writing through it grafts the new waiter
    /// onto that queue.
    fn cursor_bound_here(&self, cursor: Option<usize>) -> bool {
        let Some(idx) = cursor else {
            return false;
        };
        THREADS[idx]
            .lock()
            .as_ref()
            .map(|entry| self.is_bound_here(entry.tcb.blocked_on))
            .unwrap_or(false)
    }

    /// corr-w25-ipc-doors (F-IT-REV-5): the predecessor of cursor `c`
    /// in THIS queue -- the live bound-here node whose `next_blocked`
    /// still names it. An erased entry's `prev_blocked` is unreadable
    /// and a foreign-bound node's is its LIVE link in another queue
    /// (never followed), so the tail-ward reclaim re-derives the
    /// predecessor relation by inversion instead of trusting `c`'s
    /// own links.
    fn bound_pred_here(&self, c: usize) -> Option<usize> {
        (0..MAX_THREADS).find(|&i| {
            i != c
                && THREADS[i]
                    .lock()
                    .as_ref()
                    .map(|e| {
                        e.tcb.next_blocked == Some(c) && self.is_bound_here(e.tcb.blocked_on)
                    })
                    .unwrap_or(false)
        })
    }

    /// sch-r1-corr (F-SCH-REV-1-1): refuse-and-scan — when the tail
    /// cursor fails `cursor_bound_here`, re-derive the append anchor by
    /// walking `next_blocked` forward from the head cursor (bounded,
    /// read-only — the same reachability a pop sees) for the LAST
    /// bound-here node. Foreign nodes are only traversed, never written.
    fn last_bound_from_head(&self) -> Option<usize> {
        let mut anchor = None;
        let mut cur = self.head;
        for _ in 0..MAX_THREADS {
            let Some(idx) = cur else { break };
            let (bound, next) = THREADS[idx]
                .lock()
                .as_ref()
                .map(|entry| {
                    (
                        self.is_bound_here(entry.tcb.blocked_on),
                        entry.tcb.next_blocked,
                    )
                })
                .unwrap_or((false, None));
            if bound {
                anchor = Some(idx);
            }
            cur = next;
        }
        anchor
    }

    fn push_wait(&mut self, thread_idx: usize) {
<<<<<<< HEAD
        // T2 (endpoint parity): a dying thread must never be re-enqueued.
        // Clear its intrusive links and return, treating it as absent.
        {
            let mut guard = THREADS[thread_idx].lock();
            if let Some(ref mut entry) = *guard {
                if entry.tcb.dying {
                    entry.tcb.prev_blocked = None;
                    entry.tcb.next_blocked = None;
                    entry.tcb.blocked_on = None;
                    return;
                }
                // a-ipc-corr (F-IPC-1-1): endpoint parity — a Suspended
                // mark names a wait that is already cancelled or never
                // committed, and an armed cancel flag at bind is
                // instance-true, not stale: leave both standing so the
                // consume reports the typed error. Never commit this
                // wait.
                if entry.tcb.state == ThreadState::Suspended
                    || entry.tcb.ipc_wait_cancelled
                {
                    return;
                }
                // a-sch-corr (F-SCH-1-2): bind the links to this
                // notification's identity before they are written below;
                // a stale cancel marker from an earlier suspended wait
                // must not carry into this wait.
                entry.tcb.blocked_on =
                    Some(BlockedOn::Notification(self.self_handle));
                // sch-r1-corr (F-SCH-REV-1-6): stamp the fresh wait
                // instance — a deferred purge keyed on an earlier
                // instance of this same object must not cut this wait.
                entry.tcb.ipc_block_seq = entry.tcb.ipc_block_seq.wrapping_add(1);
                entry.tcb.ipc_wait_cancelled = false;
            } else {
                return;
            }
        }

        // sch-r1-corr (F-SCH-REV-1-1): validate the tail cursor's
        // binding BEFORE writing through it — a stale tail names a node
        // whose next_blocked is its LIVE link in a foreign queue. On
        // mismatch refuse the cursor and scan for the last bound-here
        // node; none found means the queue holds no bound member.
        let anchor = if self.cursor_bound_here(self.tail) {
            self.tail
        } else {
            self.last_bound_from_head()
        };
        if let Some(tail_idx) = anchor {
=======
        if let Some(ref entry) = *THREADS[thread_idx].lock() {
            if entry.tcb.dying {
                return;
            }
        } else {
            return;
        }
        if let Some(tail_idx) = self.tail {
>>>>>>> origin/solo-integration
            if let Some(ref mut entry) = *THREADS[tail_idx].lock() {
                entry.tcb.next_blocked = Some(thread_idx);
            }
            if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
                entry.tcb.prev_blocked = Some(tail_idx);
                entry.tcb.next_blocked = None;
            }
            self.tail = Some(thread_idx);
        } else {
            if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
                entry.tcb.prev_blocked = None;
                entry.tcb.next_blocked = None;
            }
            self.head = Some(thread_idx);
            self.tail = Some(thread_idx);
        }
    }

<<<<<<< HEAD
    /// F-20-6: pub so the destroy path can drain queued waiters.
    /// F-EXP-REV-2: returns the waiter's generation captured under the
    /// same hold that unlinked it — the destroy wake is generation-exact
    /// so a recycled TCB slot can never inherit a destroy wake.
    pub fn pop_wait(&mut self) -> Option<PoppedPeer> {
        // T2 (endpoint parity): skip dying threads at the head — a dying
        // peer is treated as absent and unlinked without delivery.
        loop {
            let idx = self.head?;

            let (next, is_dying, bound_here, generation) =
                if let Some(ref entry) = *THREADS[idx].lock() {
                    (
                        entry.tcb.next_blocked,
                        entry.tcb.dying,
                        self.is_bound_here(entry.tcb.blocked_on),
                        entry.tcb.generation,
                    )
                } else {
                    // fix-w25-ipc-threads (F-IT-4): the head's ThreadEntry
                    // is erased -- its `next_blocked` is unreadable, so
                    // the old arm guessed the queue empty and orphaned
                    // every live node behind it. Reclaim instead:
                    // bound-walk `prev_blocked` backward from the tail
                    // cursor; the deepest live bound node becomes the
                    // new head and the tail cursor keeps naming the
                    // live tail. Only when nothing bound is reachable
                    // do both cursors die -- honest truncation, no
                    // orphaning.
                    // corr-w25-ipc-doors (F-IT-REV-5): a dead or
                    // foreign link no longer stops the walk -- an
                    // erased entry's `prev_blocked` is unreadable and a
                    // foreign node's is its LIVE link elsewhere (never
                    // followed), so the predecessor is re-derived by
                    // inversion from the bound members' `next_blocked`.
                    // The walk skips every dead link until it reaches
                    // the deepest live bound node.
                    let mut new_head = None;
                    let mut cur = self.tail;
                    for _ in 0..MAX_THREADS {
                        let Some(c) = cur else { break };
                        let (prev, bound) = THREADS[c]
                            .lock()
                            .as_ref()
                            .map(|e| {
                                (e.tcb.prev_blocked, self.is_bound_here(e.tcb.blocked_on))
                            })
                            .unwrap_or((None, false));
                        if bound {
                            new_head = Some(c);
                            cur = prev;
                        } else {
                            cur = self.bound_pred_here(c);
                        }
                    }
                    self.head = new_head;
                    if new_head.is_none() {
                        self.tail = None;
                    }
                    continue;
                };

            // a-sch-corr (F-SCH-1-2b): a stale/relocated link (bound to
            // another object) is refused at delivery — this queue's head
            // cursor is shed past it, but the node's own links are left
            // untouched: they are its LIVE links in the foreign queue,
            // and clearing or splicing them would truncate that queue.
            if !bound_here {
                if let Some(next_idx) = next {
                    self.head = Some(next_idx);
                } else {
                    self.head = None;
                    self.tail = None;
                }
                continue;
            }

            if let Some(next_idx) = next {
                if let Some(ref mut entry) = *THREADS[next_idx].lock() {
                    // a-ipc-corr (F-IPC-1-9): gate the head-advance write
                    // on the neighbor's binding — a foreign-bound next's
                    // prev_blocked is its LIVE link in a foreign queue.
                    if self.is_bound_here(entry.tcb.blocked_on) {
                        entry.tcb.prev_blocked = None;
                    }
                }
                self.head = Some(next_idx);
            } else {
                self.head = None;
                self.tail = None;
            }

            if let Some(ref mut entry) = *THREADS[idx].lock() {
                entry.tcb.prev_blocked = None;
                entry.tcb.next_blocked = None;
                entry.tcb.blocked_on = None;
            }

            if is_dying {
                continue;
            }
            return Some(PoppedPeer { idx, generation });
=======
    fn pop_wait(&mut self) -> Option<TcbIdentity> {
        loop {
            let idx = self.head?;

            let (next, dying, generation) = match THREADS[idx].lock().as_ref() {
                Some(entry) => (entry.tcb.next_blocked, entry.tcb.dying, entry.tcb.generation),
                None => {
                    self.head = None;
                    self.tail = None;
                    return None;
                }
            };

            if let Some(next_idx) = next {
                if let Some(ref mut entry) = *THREADS[next_idx].lock() {
                    entry.tcb.prev_blocked = None;
                }
                self.head = Some(next_idx);
            } else {
                self.head = None;
                self.tail = None;
            }

            if let Some(ref mut entry) = *THREADS[idx].lock() {
                entry.tcb.prev_blocked = None;
                entry.tcb.next_blocked = None;
            }

            if dying {
                continue;
            }
            return Some(TcbIdentity::new(idx, generation));
>>>>>>> origin/solo-integration
        }
    }

    pub fn remove_thread(&mut self, thread_idx: usize) -> bool {
        // a-sch-corr (F-SCH-1-2a): identity match before removal — a
        // purge may only unlink a node whose `blocked_on` names THIS
        // notification. A node bound to a different object is never
        // spliced here; an unbound node (torn legacy state) falls back
        // to the membership walk.
        {
            let thread = THREADS[thread_idx].lock();
            match thread.as_ref().map(|entry| entry.tcb.blocked_on) {
                None => return false,
                Some(Some(bound)) if !self.is_bound_here(Some(bound)) => return false,
                _ => {}
            }
        }
        let mut contains = false;
        let mut current = self.head;
        for _ in 0..MAX_THREADS {
            let Some(idx) = current else {
                break;
            };
            if idx == thread_idx {
                contains = true;
                break;
            }
            current = {
                let thread = THREADS[idx].lock();
                thread.as_ref().and_then(|entry| entry.tcb.next_blocked)
            };
        }
        if !contains {
            return false;
        }

        let (prev, next) = {
            let thread = THREADS[thread_idx].lock();
            if let Some(ref entry) = *thread {
                (entry.tcb.prev_blocked, entry.tcb.next_blocked)
            } else {
                (None, None)
            }
        };

        if self.head == Some(thread_idx) {
            self.head = next;
        }
        if self.tail == Some(thread_idx) {
            self.tail = prev;
        }

        // sch-r1-corr (F-SCH-REV-1-1): the second-order neighbour splice
        // consults identity — a neighbour bound to a different object is
        // never written: its `prev`/`next` are its LIVE links in that
        // foreign queue and splicing them would truncate it. The
        // surviving stale `prev`/`next` residue is inert (pops follow
        // `next` from the head only, revalidating binding at each step).
        if let Some(prev_idx) = prev {
            if let Some(ref mut entry) = *THREADS[prev_idx].lock() {
                if entry.tcb.blocked_on == Some(BlockedOn::Notification(self.self_handle)) {
                    entry.tcb.next_blocked = next;
                }
            }
        }
        if let Some(next_idx) = next {
            if let Some(ref mut entry) = *THREADS[next_idx].lock() {
                if entry.tcb.blocked_on == Some(BlockedOn::Notification(self.self_handle)) {
                    entry.tcb.prev_blocked = prev;
                }
            }
        }
        if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
            entry.tcb.prev_blocked = None;
            entry.tcb.next_blocked = None;
            entry.tcb.blocked_on = None;
        }

        true
    }

    /// Set bits in the notification word and return the first waiting thread.
    pub fn signal(&mut self, bits: u64) -> Option<TcbIdentity> {
        self.word |= bits;
        if self.word != 0 {
            self.pop_wait().map(|peer| peer.idx)
        } else {
            None
        }
    }

    /// IPC-FASE4: read-and-clear the accumulated word (the bound
    /// thread's RECV-entry consult — a pending signal is consumed
    /// before the thread ever enqueues).
    pub fn take_word(&mut self) -> Option<u64> {
        if self.word == 0 {
            None
        } else {
            let w = self.word;
            self.word = 0;
            Some(w)
        }
    }

    /// F-20-7 + IPC-FASE4-corr (F-IPC4-REV-2): atomic signal+consume --
    /// OR the bits, then run the bound consult BEFORE the wait-queue
    /// pop (the same `bound_endpoint_wait` gate list the SYS_SIGNAL
    /// door runs -- kernel-internal signalers share the consult order,
    /// there is no second semantics). The bound hit surfaces as a
    /// `SignalConsume::BoundWaiter` naming the waiter and the endpoint
    /// it sits in: the word stays accrued and the caller completes the
    /// splice (`remove_thread` + `take_word`) under its own CAP_SPACE
    /// hold -- this object cannot reach the endpoint registry itself.
    /// The old two-step `signal()`-then-`wait()` ran under two
    /// separate holds: a second signaler could pop another waiter
    /// mid-window, leaving the first signaler's `wait()` to observe
    /// word==0 and re-enqueue a popped thread that was about to be
    /// unblocked with a 0-bit wake.
    pub fn signal_and_consume(&mut self, bits: u64) -> SignalConsume {
        self.word |= bits;
        if self.word == 0 {
            return SignalConsume::Idle;
        }
        if let Some((idx, bound_gen, ep_handle)) = self.bound_endpoint_wait() {
            return SignalConsume::BoundWaiter {
                thread_idx: idx,
                generation: bound_gen,
                endpoint: ep_handle,
            };
        }
        match self.pop_wait() {
            Some(peer) => {
                let word = self.word;
                self.word = 0;
                SignalConsume::QueueWaiter {
                    thread_idx: peer.idx,
                    generation: peer.generation,
                    word,
                }
            }
            None => SignalConsume::Idle,
        }
    }

    /// Read and clear the notification word if it's non-zero. Otherwise, enqueue the thread.
    pub fn wait(&mut self, thread_idx: usize) -> Option<u64> {
        if self.word != 0 {
            let val = self.word;
            self.word = 0;
            Some(val)
        } else {
            if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
                entry.tcb.state = ThreadState::BlockedOnNotification;
            }
            self.push_wait(thread_idx);
            None
        }
    }
}
