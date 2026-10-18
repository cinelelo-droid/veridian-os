//! # Notification
//!
//! Bitwise asynchronous signaling.
//!
//! Uses zero-dynamic-allocation intrusive list queue.

use crate::ipc::endpoint::PoppedPeer;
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
        // L03-IPC (apex parity with the endpoint send/recv pushes): a
        // dying thread, or a thread still linked on ANY IPC wait-queue,
        // must never be (re-)enqueued — the intrusive links are shared,
        // so a second link would splice two queues into one corrupted
        // list. Refusal leaves an existing link INTACT: the queue that
        // owns it still pops (or stale-drops) it. `wait()` pre-checks
        // this same gate before parking, so a refusal here can never
        // strand a thread in BlockedOnNotification unlinked.
        {
            let guard = THREADS[thread_idx].lock();
            let Some(entry) = guard.as_ref() else {
                return;
            };
            if entry.tcb.dying
                || self.head == Some(thread_idx)
                || entry.tcb.prev_blocked.is_some()
                || entry.tcb.next_blocked.is_some()
            {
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

    /// L07 object-death drain: the notification object is being torn
    /// down — its last capability was removed (revoke/destroy/orphan
    /// sweep) and `free_residual_object` clears the registry slot right
    /// after this call. A `BlockedOnNotification` waiter has NO armed
    /// timeout (the wait is unbounded by contract), so leaving one
    /// parked on a dead object is a permanent wedge — every waiter is
    /// unlinked and collected into `woken` for the caller's
    /// generation-gated unblock after CAP_SPACE is released.
    ///
    /// A woken waiter observes an empty word (`notification_bits` stays
    /// 0) — the same bounded spurious-wake shape `wait()` already uses
    /// for an ineligible enqueue — and its next `SYS_WAIT` on the dead
    /// cap fails at cptr lookup. Dead or recycled entries are unlinked
    /// without a wake: their own delete/timeout path owns them.
    ///
    /// Must be called under the CAP_SPACE hold that owns
    /// `space.notifications` — the `THREADS[i].lock()` pairs taken here
    /// honour the CAP_SPACE -> THREADS order.
    pub fn object_dead_drain(
        &mut self,
        woken: &mut heapless::Vec<PoppedPeer, MAX_THREADS>,
    ) -> usize {
        let mut count = 0usize;
        let mut cur = self.head;
        self.head = None;
        self.tail = None;
        for _ in 0..MAX_THREADS {
            let Some(idx) = cur else { break };
            let next = if let Some(ref mut entry) = *THREADS[idx].lock() {
                let next = entry.tcb.next_blocked;
                entry.tcb.prev_blocked = None;
                entry.tcb.next_blocked = None;
                if !entry.tcb.dying && entry.tcb.state == ThreadState::BlockedOnNotification {
                    let _ = woken.push(PoppedPeer {
                        idx,
                        generation: entry.tcb.generation,
                    });
                    count += 1;
                }
                Some(next)
            } else {
                // An empty THREADS slot mid-queue breaks the forward
                // walk — its own delete path already unlinked it under
                // this same CAP_SPACE hold; stop here.
                None
            };
            let Some(next) = next else { break };
            cur = next;
        }
        count
    }

    /// Read and clear the notification word if it's non-zero. Otherwise, enqueue the thread.
    pub fn wait(&mut self, thread_idx: usize) -> Option<u64> {
        if self.word != 0 {
            let val = self.word;
            self.word = 0;
            Some(val)
        } else {
            // L03-IPC: the eligibility gate runs BEFORE the state write —
            // a refused `push_wait` must never leave the caller in
            // BlockedOnNotification with no queue link behind it (that
            // wait arms no IPC timeout, so the hang would be unbounded).
            // Some(0) reports an empty word: a bounded spurious wake
            // rather than a deadlock over a stale-link inconsistency.
            let eligible = if let Some(ref entry) = *THREADS[thread_idx].lock() {
                !entry.tcb.dying
                    && self.head != Some(thread_idx)
                    && entry.tcb.prev_blocked.is_none()
                    && entry.tcb.next_blocked.is_none()
            } else {
                false
            };
            if !eligible {
                return Some(0);
            }
            if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
                entry.tcb.state = ThreadState::BlockedOnNotification;
            }
            self.push_wait(thread_idx);
            None
        }
    }
}
