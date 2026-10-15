//! # Notification
//!
//! Bitwise asynchronous signaling.
//!
//! Uses zero-dynamic-allocation intrusive list queue.

use crate::sched::scheduler::{MAX_THREADS, THREADS};
use crate::sched::tcb::ThreadState;

/// A notification object for asynchronous bitwise signaling.
pub struct Notification {
    /// The bitwise-OR'd word containing pending signals.
    pub word: u64,
    /// Queue of thread indices waiting for a signal (intrusive list head/tail).
    head: Option<usize>,
    tail: Option<usize>,
}

impl Notification {
    /// Create a new notification object.
    pub const fn new() -> Self {
        Self {
            word: 0,
            head: None,
            tail: None,
        }
    }

    fn push_wait(&mut self, thread_idx: usize) {
        // L03-IPC (T2 symmetry with the endpoint send/recv queues): a
        // dying thread must never be (re-)enqueued. Clear its intrusive
        // links and return; callers tolerate refusal — `wait()` still
        // returns `None` and the thread blocks, and the delete path owns
        // its lifecycle from here.
        {
            let mut guard = THREADS[thread_idx].lock();
            if let Some(ref mut entry) = *guard {
                if entry.tcb.dying {
                    entry.tcb.prev_blocked = None;
                    entry.tcb.next_blocked = None;
                    return;
                }
            } else {
                return;
            }
        }
        // L03-IPC: same already-linked refusal as the endpoint pushes —
        // the intrusive wait links are shared across every IPC queue; a
        // thread linked anywhere must never be linked a second time.
        {
            let guard = THREADS[thread_idx].lock();
            if let Some(ref entry) = *guard {
                if self.head == Some(thread_idx)
                    || entry.tcb.prev_blocked.is_some()
                    || entry.tcb.next_blocked.is_some()
                {
                    return;
                }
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

    fn pop_wait(&mut self) -> Option<usize> {
        // L03-IPC: skip stale heads — a waiter that died (delete path),
        // was suspended, or already left the wait before
        // `remove_thread_from_ipc_queues` ran is unlinked and dropped,
        // never returned to the signal path for a wake. A dead slot at
        // the head leaves no readable forward link: the rest of the
        // queue is unrecoverable, so the queue is truncated (same rule
        // the endpoint pops apply).
        loop {
            let idx = self.head?;

            let (next, live) = if let Some(ref entry) = *THREADS[idx].lock() {
                (
                    entry.tcb.next_blocked,
                    !entry.tcb.dying
                        && entry.tcb.state == ThreadState::BlockedOnNotification,
                )
            } else {
                self.head = None;
                self.tail = None;
                return None;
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

            if live {
                return Some(idx);
            }
            // Stale head dropped — loop and try the new head.
        }
    }

    pub fn remove_thread(&mut self, thread_idx: usize) -> bool {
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
