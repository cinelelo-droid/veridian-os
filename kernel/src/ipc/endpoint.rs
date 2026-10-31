//! # IPC Endpoint
//!
//! Synchronous rendezvous-based IPC. A sender blocks until a receiver
//! is waiting (and vice versa). When both are present, the message
//! is transferred directly and both threads are unblocked.
//!
//! Uses zero-dynamic-allocation intrusive list queue.

use super::message::MessageRegisters;
use crate::sched::scheduler::{MAX_THREADS, THREADS, ThreadEntry};
use crate::sched::tcb::ThreadState;

/// Synchronous IPC endpoint.
pub struct IpcEndpoint {
    send_head: Option<usize>,
    send_tail: Option<usize>,
    recv_head: Option<usize>,
    recv_tail: Option<usize>,
}

impl IpcEndpoint {
    /// Create a new empty endpoint.
    pub const fn new() -> Self {
        Self {
            send_head: None,
            send_tail: None,
            recv_head: None,
            recv_tail: None,
        }
    }

    pub fn push_send(&mut self, thread_idx: usize) {
        if let Some(tail_idx) = self.send_tail {
            if let Some(ref mut entry) = *THREADS[tail_idx].lock() {
                entry.tcb.next_blocked = Some(thread_idx);
            }
            if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
                entry.tcb.prev_blocked = Some(tail_idx);
                entry.tcb.next_blocked = None;
            }
            self.send_tail = Some(thread_idx);
        } else {
            if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
                entry.tcb.prev_blocked = None;
                entry.tcb.next_blocked = None;
            }
            self.send_head = Some(thread_idx);
            self.send_tail = Some(thread_idx);
        }
    }

    pub fn pop_send(&mut self) -> Option<usize> {
        let idx = self.send_head?;

        let next = if let Some(ref entry) = *THREADS[idx].lock() {
            entry.tcb.next_blocked
        } else {
            None
        };

        if let Some(next_idx) = next {
            if let Some(ref mut entry) = *THREADS[next_idx].lock() {
                entry.tcb.prev_blocked = None;
            }
            self.send_head = Some(next_idx);
        } else {
            self.send_head = None;
            self.send_tail = None;
        }

        if let Some(ref mut entry) = *THREADS[idx].lock() {
            entry.tcb.prev_blocked = None;
            entry.tcb.next_blocked = None;
        }

        Some(idx)
    }

    pub fn push_recv(&mut self, thread_idx: usize) {
        if let Some(tail_idx) = self.recv_tail {
            if let Some(ref mut entry) = *THREADS[tail_idx].lock() {
                entry.tcb.next_blocked = Some(thread_idx);
            }
            if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
                entry.tcb.prev_blocked = Some(tail_idx);
                entry.tcb.next_blocked = None;
            }
            self.recv_tail = Some(thread_idx);
        } else {
            if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
                entry.tcb.prev_blocked = None;
                entry.tcb.next_blocked = None;
            }
            self.recv_head = Some(thread_idx);
            self.recv_tail = Some(thread_idx);
        }
    }

    pub fn pop_recv(&mut self) -> Option<usize> {
        let idx = self.recv_head?;

        let next = if let Some(ref entry) = *THREADS[idx].lock() {
            entry.tcb.next_blocked
        } else {
            None
        };

        if let Some(next_idx) = next {
            if let Some(ref mut entry) = *THREADS[next_idx].lock() {
                entry.tcb.prev_blocked = None;
            }
            self.recv_head = Some(next_idx);
        } else {
            self.recv_head = None;
            self.recv_tail = None;
        }

        if let Some(ref mut entry) = *THREADS[idx].lock() {
            entry.tcb.prev_blocked = None;
            entry.tcb.next_blocked = None;
        }

        Some(idx)
    }

    pub fn pop_recv_already_locked(
        &mut self,
        idx: usize,
        entry: &mut ThreadEntry,
    ) -> Option<usize> {
        let next = entry.tcb.next_blocked;

        if let Some(next_idx) = next {
            let mut next_guard = THREADS[next_idx].try_lock()?;
            if let Some(ref mut next_entry) = *next_guard {
                next_entry.tcb.prev_blocked = None;
            }
            self.recv_head = Some(next_idx);
        } else {
            self.recv_head = None;
            self.recv_tail = None;
        }

        entry.tcb.prev_blocked = None;
        entry.tcb.next_blocked = None;

        Some(idx)
    }

    pub fn pop_send_already_locked(
        &mut self,
        idx: usize,
        entry: &mut ThreadEntry,
    ) -> Option<usize> {
        let next = entry.tcb.next_blocked;

        if let Some(next_idx) = next {
            let mut next_guard = THREADS[next_idx].try_lock()?;
            if let Some(ref mut next_entry) = *next_guard {
                next_entry.tcb.prev_blocked = None;
            }
            self.send_head = Some(next_idx);
        } else {
            self.send_head = None;
            self.send_tail = None;
        }

        entry.tcb.prev_blocked = None;
        entry.tcb.next_blocked = None;

        Some(idx)
    }

    fn remove_from_queue(
        head: &mut Option<usize>,
        tail: &mut Option<usize>,
        thread_idx: usize,
    ) -> bool {
        let mut contains = false;
        let mut current = *head;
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

        if *head == Some(thread_idx) {
            *head = next;
        }
        if *tail == Some(thread_idx) {
            *tail = prev;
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

    pub fn remove_thread(&mut self, thread_idx: usize) -> bool {
        let removed_send =
            Self::remove_from_queue(&mut self.send_head, &mut self.send_tail, thread_idx);
        let removed_recv =
            Self::remove_from_queue(&mut self.recv_head, &mut self.recv_tail, thread_idx);
        removed_send || removed_recv
    }

    pub fn recv_head(&self) -> Option<usize> {
        self.recv_head
    }

    pub fn send_head(&self) -> Option<usize> {
        self.send_head
    }

    /// Bounded diagnostic snapshot for feature-gated IPC tracing.
    pub fn queue_lengths(&self) -> (usize, usize) {
        fn count_from(mut current: Option<usize>) -> usize {
            let mut count = 0;
            for _ in 0..MAX_THREADS {
                let Some(idx) = current else {
                    break;
                };
                count += 1;
                current = THREADS[idx]
                    .lock()
                    .as_ref()
                    .and_then(|entry| entry.tcb.next_blocked);
            }
            count
        }
        (count_from(self.send_head), count_from(self.recv_head))
    }

    /// Send a message on this endpoint.
    ///
    /// If a receiver is already waiting, deliver immediately and unblock it.
    /// Otherwise, queue the sender and block it.
    pub fn send(&mut self, sender_idx: usize, msg: MessageRegisters, badge: u64) -> SendResult {
        if let Some(receiver_idx) = self.pop_recv() {
            // Receiver is waiting — deliver directly
            let mut delivered_msg = msg;
            delivered_msg.badge = badge;
            SendResult::Delivered {
                receiver_idx,
                delivered_msg,
            }
        } else {
            // No receiver — queue the sender
            if let Some(ref mut entry) = *THREADS[sender_idx].lock() {
                entry.tcb.ipc_message = msg;
                entry.tcb.ipc_badge = badge;
                entry.tcb.state = ThreadState::BlockedOnSend;
            }
            self.push_send(sender_idx);
            SendResult::Blocked
        }
    }

    /// Receive a message from this endpoint.
    ///
    /// If a sender is already waiting, receive immediately and unblock it.
    /// Otherwise, queue the receiver and block it.
    pub fn receive(&mut self, receiver_idx: usize) -> ReceiveResult {
        if let Some(sender_idx) = self.pop_send() {
            // Sender is waiting — receive directly
            let mut msg = MessageRegisters::empty();
            let mut badge = 0;
            if let Some(ref entry) = *THREADS[sender_idx].lock() {
                msg = entry.tcb.ipc_message.clone();
                badge = entry.tcb.ipc_badge;
            }
            msg.badge = badge;
            ReceiveResult::Received {
                sender_idx,
                message: msg,
            }
        } else {
            // No sender — queue the receiver
            if let Some(ref mut entry) = *THREADS[receiver_idx].lock() {
                entry.tcb.state = ThreadState::BlockedOnReceive;
            }
            self.push_recv(receiver_idx);
            ReceiveResult::Blocked
        }
    }
}

/// Result of a send operation.
#[derive(Debug)]
pub enum SendResult {
    /// Message delivered to a waiting receiver.
    Delivered {
        receiver_idx: usize,
        delivered_msg: MessageRegisters,
    },
    /// No receiver ready — sender has been queued and should be blocked.
    Blocked,
}

/// Result of a receive operation.
#[derive(Debug)]
pub enum ReceiveResult {
    /// Message received from a waiting sender.
    Received {
        sender_idx: usize,
        message: MessageRegisters,
    },
    /// No sender ready — receiver has been queued and should be blocked.
    Blocked,
}
