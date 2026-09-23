//! # Notification
//!
//! Bitwise asynchronous signaling.
//!
//! Uses zero-dynamic-allocation intrusive list queue.

use crate::cap::capability::ObjectHandle;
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
                // a-sch-corr (F-SCH-1-2): bind the links to this
                // notification's identity before they are written below;
                // a stale cancel marker from an earlier suspended wait
                // must not carry into this wait.
                entry.tcb.blocked_on =
                    Some(BlockedOn::Notification(self.self_handle));
                entry.tcb.ipc_wait_cancelled = false;
            } else {
                return;
            }
        }

        if let Some(tail_idx) = self.tail {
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
    pub fn pop_wait(&mut self) -> Option<usize> {
        // T2 (endpoint parity): skip dying threads at the head — a dying
        // peer is treated as absent and unlinked without delivery.
        loop {
            let idx = self.head?;

            let (next, is_dying, bound_here) = if let Some(ref entry) = *THREADS[idx].lock() {
                (
                    entry.tcb.next_blocked,
                    entry.tcb.dying,
                    self.is_bound_here(entry.tcb.blocked_on),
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
                entry.tcb.blocked_on = None;
            }

            if is_dying {
                continue;
            }
            return Some(idx);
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

        if let Some(prev_idx) = prev {
            if let Some(ref mut entry) = *THREADS[prev_idx].lock() {
                entry.tcb.next_blocked = next;
            }
        }
        if let Some(next_idx) = next {
            if let Some(ref mut entry) = *THREADS[next_idx].lock() {
                entry.tcb.prev_blocked = prev;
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
            self.pop_wait()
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
        let idx = self.pop_wait()?;
        let word = self.word;
        self.word = 0;
        Some((idx, word))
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
