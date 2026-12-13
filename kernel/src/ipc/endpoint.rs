//! # IPC Endpoint
//!
//! Synchronous rendezvous-based IPC. A sender blocks until a receiver
//! is waiting (and vice versa). When both are present, the message
//! is transferred directly and both threads are unblocked.
//!
//! Uses zero-dynamic-allocation intrusive list queue.

use super::message::MessageRegisters;
use crate::sched::lifetime::{SwitchOut, SwitchTarget};
use crate::sched::scheduler::{ThreadEntry, MAX_THREADS, THREADS};
use crate::sched::tcb::ThreadState;

/// Popped peer descriptor carrying the slot index and the generation that was
/// current at the moment the peer was removed from the queue.
#[derive(Debug, Clone, Copy)]
pub struct PoppedPeer {
    pub idx: usize,
    pub generation: u64,
}

/// Synchronous IPC endpoint.
pub struct IpcEndpoint {
    send_head: Option<usize>,
    send_tail: Option<usize>,
    recv_head: Option<usize>,
    recv_tail: Option<usize>,
    /// Last peer popped by `send()`. Consumed by `take_last_delivered()` so
    /// callers (e.g. `SYS_SEND`) can revalidate the slot before touching it.
    last_delivered: Option<PoppedPeer>,
    /// Last peer popped by `receive()`. Consumed by `take_last_received()` so
    /// callers (e.g. `SYS_RECV`) can revalidate the slot before touching it.
    last_received: Option<PoppedPeer>,
}

impl IpcEndpoint {
    fn switching_toward(switch_out: Option<&SwitchOut>, target: ThreadState) -> bool {
        matches!(
            switch_out.map(|switch| switch.target),
            Some(SwitchTarget::Blocked(state)) if state == target
        )
    }

    /// A recv-queue head is deliverable while it is blocked in receive, or
    /// already switching toward that wait. A `SwitchingOut` receiver has
    /// entered recv and must not be skipped.
    pub(crate) fn is_recv_waiter(state: ThreadState, switch_out: Option<&SwitchOut>) -> bool {
        state == ThreadState::BlockedOnReceive
            || (state == ThreadState::SwitchingOut
                && Self::switching_toward(switch_out, ThreadState::BlockedOnReceive))
    }

    /// A fault sender stays queued until `tcb_fault_reply`. It is not a
    /// `BlockedOnSend` rendezvous and must not be woken by `SYS_RECV`.
    pub(crate) fn is_fault_sender(state: ThreadState, switch_out: Option<&SwitchOut>) -> bool {
        state == ThreadState::Faulted
            || (state == ThreadState::SwitchingOut
                && Self::switching_toward(switch_out, ThreadState::Faulted))
    }

    /// A send-queue head is deliverable while it is blocked in send, or while
    /// a fault send has published `Faulted` (including the switch toward it).
    fn is_send_waiter(state: ThreadState, switch_out: Option<&SwitchOut>) -> bool {
        state == ThreadState::BlockedOnSend || Self::is_fault_sender(state, switch_out)
    }

    /// Create a new empty endpoint.
    pub const fn new() -> Self {
        Self {
            send_head: None,
            send_tail: None,
            recv_head: None,
            recv_tail: None,
            last_delivered: None,
            last_received: None,
        }
    }

    pub fn push_send(&mut self, thread_idx: usize) {
        // T2: a dying thread must never be re-enqueued. Clear its intrusive
        // links and return, treating it as absent. Callers tolerate refusal.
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

        // One pair of blocked links per TCB. Detach a previous membership
        // on this endpoint before linking so a thread is not on both queues,
        // and do not point a tail at itself.
        let _ = Self::remove_from_queue(&mut self.send_head, &mut self.send_tail, thread_idx);
        let _ = Self::remove_from_queue(&mut self.recv_head, &mut self.recv_tail, thread_idx);
        if self.send_tail == Some(thread_idx) {
            if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
                if entry.tcb.next_blocked == Some(thread_idx) {
                    entry.tcb.next_blocked = None;
                }
                if entry.tcb.prev_blocked == Some(thread_idx) {
                    entry.tcb.prev_blocked = None;
                }
            }
            return;
        }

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

    pub fn pop_send(&mut self) -> Option<PoppedPeer> {
        // T2: skip any dying thread at the head. Remove it from the queue and
        // continue to the next candidate. A dying peer is treated as absent.
        // A head that is already Running/Ready was woken without being
        // unlinked; delivering it fails the sender. T4b: capture generation.
        for _ in 0..MAX_THREADS {
            let Some(idx) = self.send_head else {
                return None;
            };

            let (next, is_dying, generation, stale) = if let Some(ref entry) = *THREADS[idx].lock()
            {
                (
                    entry.tcb.next_blocked,
                    entry.tcb.dying,
                    entry.tcb.generation,
                    !Self::is_send_waiter(entry.tcb.state, entry.tcb.switch_out.as_ref()),
                )
            } else {
                self.send_head = None;
                self.send_tail = None;
                return None;
            };
            // A self-loop is not a successor. Leaving the head on the popped
            // thread makes the next send observe that same slot.
            let next = if next == Some(idx) { None } else { next };

            if is_dying || stale {
                if let Some(next_idx) = next {
                    if let Some(ref mut entry) = *THREADS[next_idx].lock() {
                        entry.tcb.prev_blocked = None;
                    }
                    self.send_head = Some(next_idx);
                } else {
                    self.send_head = None;
                    self.send_tail = None;
                }
                if self.send_tail == Some(idx) {
                    self.send_tail = self.send_head;
                }
                if let Some(ref mut entry) = *THREADS[idx].lock() {
                    entry.tcb.prev_blocked = None;
                    entry.tcb.next_blocked = None;
                }
                continue;
            }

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

            return Some(PoppedPeer { idx, generation });
        }
        self.send_head = None;
        self.send_tail = None;
        None
    }

    pub fn push_recv(&mut self, thread_idx: usize) {
        // T2: a dying thread must never be re-enqueued. Clear its intrusive
        // links and return, treating it as absent. Callers tolerate refusal.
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

        // One pair of blocked links per TCB. Detach a previous membership
        // on this endpoint before linking so a thread is not on both queues,
        // and do not point a tail at itself.
        let _ = Self::remove_from_queue(&mut self.recv_head, &mut self.recv_tail, thread_idx);
        let _ = Self::remove_from_queue(&mut self.send_head, &mut self.send_tail, thread_idx);
        if self.recv_tail == Some(thread_idx) {
            if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
                if entry.tcb.next_blocked == Some(thread_idx) {
                    entry.tcb.next_blocked = None;
                }
                if entry.tcb.prev_blocked == Some(thread_idx) {
                    entry.tcb.prev_blocked = None;
                }
            }
            return;
        }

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

    pub fn pop_recv(&mut self) -> Option<PoppedPeer> {
        // T2: skip any dying thread at the head. Remove it from the queue and
        // continue to the next candidate. A dying peer is treated as absent.
        // A head that is not BlockedOnReceive was woken without being
        // unlinked; skip it and deliver to the next waiter. T4b: capture
        // generation at pop time.
        for _ in 0..MAX_THREADS {
            let Some(idx) = self.recv_head else {
                return None;
            };

            let (next, is_dying, generation, stale) = if let Some(ref entry) = *THREADS[idx].lock()
            {
                (
                    entry.tcb.next_blocked,
                    entry.tcb.dying,
                    entry.tcb.generation,
                    !Self::is_recv_waiter(entry.tcb.state, entry.tcb.switch_out.as_ref()),
                )
            } else {
                self.recv_head = None;
                self.recv_tail = None;
                return None;
            };
            // A self-loop is not a successor. Leaving the head on the popped
            // thread makes the next send observe that same slot.
            let next = if next == Some(idx) { None } else { next };

            if is_dying || stale {
                if let Some(next_idx) = next {
                    if let Some(ref mut entry) = *THREADS[next_idx].lock() {
                        entry.tcb.prev_blocked = None;
                    }
                    self.recv_head = Some(next_idx);
                } else {
                    self.recv_head = None;
                    self.recv_tail = None;
                }
                if self.recv_tail == Some(idx) {
                    self.recv_tail = self.recv_head;
                }
                if let Some(ref mut entry) = *THREADS[idx].lock() {
                    entry.tcb.prev_blocked = None;
                    entry.tcb.next_blocked = None;
                }
                continue;
            }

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

            return Some(PoppedPeer { idx, generation });
        }
        self.recv_head = None;
        self.recv_tail = None;
        None
    }

    pub fn pop_recv_already_locked(
        &mut self,
        idx: usize,
        entry: &mut ThreadEntry,
    ) -> Option<PoppedPeer> {
        let next = entry.tcb.next_blocked;
        let generation = entry.tcb.generation;

        // T2: if the peer we popped is being deleted, drop it from the queue and
        // return None as if no peer were ready.
        if entry.tcb.dying {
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
            return None;
        }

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

        Some(PoppedPeer { idx, generation })
    }

    pub fn pop_send_already_locked(
        &mut self,
        idx: usize,
        entry: &mut ThreadEntry,
    ) -> Option<PoppedPeer> {
        let next = entry.tcb.next_blocked;
        let generation = entry.tcb.generation;

        // T2: if the peer we popped is being deleted, drop it from the queue and
        // return None as if no peer were ready. The next pop will see the new
        // head (or the same one if try_lock below failed).
        if entry.tcb.dying {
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
            return None;
        }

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

        Some(PoppedPeer { idx, generation })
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
    /// Consume the last peer popped by `send()`. Returns `None` if the last
    /// call did not match a receiver.
    pub fn take_last_delivered(&mut self) -> Option<PoppedPeer> {
        self.last_delivered.take()
    }

    /// Consume the last peer popped by `receive()`. Returns `None` if the last
    /// call did not match a sender.
    pub fn take_last_received(&mut self) -> Option<PoppedPeer> {
        self.last_received.take()
    }

    pub fn send(&mut self, sender_idx: usize, msg: MessageRegisters, badge: u64) -> SendResult {
        self.send_with_block_state(sender_idx, msg, badge, ThreadState::BlockedOnSend)
    }

    /// Queue a faulting sender without publishing `BlockedOnSend`.
    /// `block_current(Faulted)` accepts `Running` or `Faulted` only, so the
    /// parked state is `Faulted`. The message is still stored and the sender
    /// is still queued for a later `pop_send`.
    pub fn send_fault(
        &mut self,
        sender_idx: usize,
        msg: MessageRegisters,
        badge: u64,
    ) -> SendResult {
        self.send_with_block_state(sender_idx, msg, badge, ThreadState::Faulted)
    }

    fn send_with_block_state(
        &mut self,
        sender_idx: usize,
        msg: MessageRegisters,
        badge: u64,
        block_state: ThreadState,
    ) -> SendResult {
        self.last_delivered = None;
        // A thread still queued as BlockedOnReceive must not receive its own
        // send. pop_recv unlinks that head; keep walking. If nobody else is
        // waiting, fall through and block.
        for _ in 0..MAX_THREADS {
            let Some(receiver) = self.pop_recv() else {
                break;
            };
            if receiver.idx == sender_idx {
                continue;
            }
            let mut delivered_msg = msg;
            delivered_msg.badge = badge;
            self.last_delivered = Some(receiver);
            return SendResult::Delivered {
                receiver_idx: receiver.idx,
                receiver_generation: receiver.generation,
                delivered_msg,
            };
        }
        // No receiver — queue the sender. This early blocked publication
        // is fenced by block_current's SwitchingOut handoff; wakes that
        // arrive meanwhile are deferred until the context is saved.
        if let Some(ref mut entry) = *THREADS[sender_idx].lock() {
            // The queued copy must carry the same badge the rendezvous
            // path stamps on delivery: chained readers (SYS_REPLY_RECV)
            // re-read the staged copy instead of ipc_badge.
            let mut queued = msg;
            queued.badge = badge;
            entry.tcb.ipc_message = queued;
            entry.tcb.ipc_badge = badge;
            entry.tcb.state = block_state;
        }
        self.push_send(sender_idx);
        SendResult::Blocked
    }

    /// Receive a message from this endpoint.
    ///
    /// If a sender is already waiting, receive immediately and unblock it.
    /// Otherwise, queue the receiver and block it.
    pub fn receive(&mut self, receiver_idx: usize) -> ReceiveResult {
        self.last_received = None;
        if let Some(sender) = self.pop_send() {
            // Sender is waiting — receive directly
            let mut msg = MessageRegisters::empty();
            let mut badge = 0;
            if let Some(ref entry) = *THREADS[sender.idx].lock() {
                msg = entry.tcb.ipc_message.clone();
                badge = entry.tcb.ipc_badge;
            }
            msg.badge = badge;
            self.last_received = Some(sender);
            ReceiveResult::Received {
                sender_idx: sender.idx,
                sender_generation: sender.generation,
                message: msg,
            }
        } else {
            // No sender — queue the receiver; block_current installs the
            // SwitchingOut fence before any wake may enqueue it.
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
        receiver_generation: u64,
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
        sender_generation: u64,
        message: MessageRegisters,
    },
    /// No sender ready — receiver has been queued and should be blocked.
    Blocked,
}
