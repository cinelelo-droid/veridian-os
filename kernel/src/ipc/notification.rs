//! # Notification
//!
//! Bitwise asynchronous signaling.
//!
//! Uses zero-dynamic-allocation intrusive list queue.

use crate::sched::lifetime::TcbIdentity;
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
        if let Some(ref entry) = *THREADS[thread_idx].lock() {
            if entry.tcb.dying {
                return;
            }
        } else {
            return;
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

    fn pop_wait(&mut self) -> Option<TcbIdentity> {
        // Notification and endpoint queues share prev_blocked/next_blocked.
        // A waiter is BlockedOnNotification, or SwitchingOut toward that
        // state: block_current publishes SwitchingOut before completion
        // records BlockedOnNotification, and a signal in that window must
        // still hand the identity to unblock_thread_exact so the wake is
        // deferred on the switch fence. Any other head is unlinked and
        // skipped so a signal cannot finish an endpoint receive.
        for _ in 0..MAX_THREADS {
            let idx = self.head?;

            let (next, dying, generation, waiting) = match THREADS[idx].lock().as_ref() {
                Some(entry) => {
                    let switching_to_notification = entry.tcb.state == ThreadState::SwitchingOut
                        && entry
                            .tcb
                            .switch_out
                            .map(|switch| {
                                switch.target.state() == ThreadState::BlockedOnNotification
                            })
                            .unwrap_or(false);
                    (
                        entry.tcb.next_blocked,
                        entry.tcb.dying,
                        entry.tcb.generation,
                        entry.tcb.state == ThreadState::BlockedOnNotification
                            || switching_to_notification,
                    )
                }
                None => {
                    self.head = None;
                    self.tail = None;
                    return None;
                }
            };
            let next = if next == Some(idx) { None } else { next };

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

            if dying || !waiting {
                continue;
            }
            return Some(TcbIdentity::new(idx, generation));
        }
        self.head = None;
        self.tail = None;
        None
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

    /// Set bits in the notification word and return the first waiting thread.
    pub fn signal(&mut self, bits: u64) -> Option<TcbIdentity> {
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
            // A signal pops a waiter, drops the capability lock, then calls
            // wait again. Another CPU can consume the word in that window.
            // The popped thread may still be SwitchingOut toward
            // BlockedOnNotification. Overwriting that state makes
            // complete_switch_out_record treat the fence as stale and the
            // outgoing CPU never publishes the context. Leave SwitchingOut
            // alone and only re-queue the waiter.
            if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
                if entry.tcb.state != ThreadState::SwitchingOut {
                    entry.tcb.state = ThreadState::BlockedOnNotification;
                }
            }
            self.push_wait(thread_idx);
            None
        }
    }
}
