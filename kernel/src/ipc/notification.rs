//! # Notification
//!
//! Bitwise asynchronous signaling.
//!
//! Uses zero-dynamic-allocation intrusive list queue.

use crate::cap::capability::ObjectHandle;
use crate::ipc::endpoint::PoppedPeer;
use crate::sched::scheduler::{MAX_THREADS, THREADS};
use crate::sched::tcb::{BlockedOn, ThreadState};

/// EXP-IRQ (A-EXP-IRQ-1): one popped notification waiter plus the word
/// handed to it — the identity the wake commit revalidates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotificationWake {
    /// THREADS slot of the popped waiter.
    pub idx: usize,
    /// The waiter's TCB generation at pop.
    pub generation: u64,
    /// The waiter's `ipc_block_seq` (wait instance) at pop.
    pub block_seq: u64,
    /// The accumulated word taken out of the notification.
    pub word: u64,
}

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
}

impl Notification {
    /// Create a new notification object.
    pub const fn new() -> Self {
        Self {
            word: 0,
            head: None,
            tail: None,
            self_handle: ObjectHandle::NONE,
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
                    self.head = None;
                    self.tail = None;
                    return None;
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

    /// Set bits in the notification word and return the first waiting thread (if any).
    pub fn signal(&mut self, bits: u64) -> Option<usize> {
        self.word |= bits;
        if self.word != 0 {
            self.pop_wait().map(|peer| peer.idx)
        } else {
            None
        }
    }

    /// F-20-7: atomic signal+consume — OR the bits, pop the head waiter,
    /// and hand it the accumulated word in ONE operation (the caller
    /// holds CAP_SPACE for the whole call). The old two-step
    /// `signal()`-then-`wait()` ran under two separate holds: a second
    /// signaler could pop another waiter mid-window, leaving the first
    /// signaler's `wait()` to observe word==0 and re-enqueue a popped
    /// thread that was about to be unblocked with a 0-bit wake.
    pub fn signal_and_consume(&mut self, bits: u64) -> Option<(usize, u64)> {
        self.word |= bits;
        if self.word == 0 {
            return None;
        }
        let peer = self.pop_wait()?;
        let word = self.word;
        self.word = 0;
        Some((peer.idx, word))
    }

    /// EXP-IRQ (A-EXP-IRQ-1): the IRQ top-half's atomic OR + take — the
    /// [`signal_and_consume`](Self::signal_and_consume) shape that also
    /// hands back the popped waiter's `(generation, ipc_block_seq)`,
    /// read under the same caller-held `CAP_SPACE` hold that unlinked
    /// it, so the wake can commit instance-exactly. `None` = the bits
    /// are latched in the word (no bound waiter).
    pub fn signal_and_take(&mut self, bits: u64) -> Option<NotificationWake> {
        self.word |= bits;
        if self.word == 0 {
            return None;
        }
        let peer = self.pop_wait()?;
        let block_seq = THREADS[peer.idx]
            .lock()
            .as_ref()
            .map(|entry| entry.tcb.ipc_block_seq)?;
        let word = self.word;
        self.word = 0;
        Some(NotificationWake {
            idx: peer.idx,
            generation: peer.generation,
            block_seq,
            word,
        })
    }

    /// EXP-IRQ (A-EXP-IRQ-1): OR `bits` into the word WITHOUT popping —
    /// the bounded fallback of the IRQ re-post loop. Idempotent.
    pub fn latch(&mut self, bits: u64) {
        self.word |= bits;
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
