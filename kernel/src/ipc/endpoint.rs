//! # IPC Endpoint
//!
//! Synchronous rendezvous-based IPC. A sender blocks until a receiver
//! is waiting (and vice versa). When both are present, the message
//! is transferred directly and both threads are unblocked.
//!
//! Uses zero-dynamic-allocation intrusive list queue.

use super::message::MessageRegisters;
use crate::sched::scheduler::{ThreadEntry, MAX_THREADS, THREADS};
use crate::sched::tcb::ThreadState;

/// Popped peer descriptor carrying the slot index and the generation that was
/// current at the moment the peer was removed from the queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    /// C2-D3 (feature `pi-inheritance`): the endpoint's current counterpart —
    /// the thread most recently popped from the receive queue for a delivery
    /// and still engaged (not yet re-queued or purged). A send-queue head
    /// waiter donates its effective priority to this peer: it is the thread
    /// whose progress services the wait (the documented "client C SENDs to
    /// a busy endpoint while low-priority server S runs" inversion).
    /// A recv-queue waiter has no identifiable counterpart — the thread it
    /// waits for (a future sender) is unknowable at publish time, so the
    /// recv side never donates through this edge.
    #[cfg(feature = "pi-inheritance")]
    pi_counterpart: Option<usize>,
    /// L07 dead-endpoint delivery: the thread that most recently
    /// expressed receive intent on this endpoint (`receive`/`push_recv`)
    /// — a hint naming the serving thread, not ownership. `delete_thread`
    /// uses it to find the endpoints a dying thread served so their
    /// queued senders can be failed instead of wedged.
    last_receiver: Option<usize>,
    /// L07: latched when the last engaged receiver died leaving queued
    /// senders unservable — new `send()`s fail `PeerDead` instead of
    /// queueing onto a dead letter. Cleared when a receiver re-engages
    /// (a respawned service's first `receive`/`push_recv` reopens it).
    server_dead: bool,
}

impl IpcEndpoint {
    /// Create a new empty endpoint.
    pub const fn new() -> Self {
        Self {
            send_head: None,
            send_tail: None,
            recv_head: None,
            recv_tail: None,
            last_delivered: None,
            last_received: None,
            #[cfg(feature = "pi-inheritance")]
            pi_counterpart: None,
            last_receiver: None,
            server_dead: false,
        }
    }

    /// C2-D3/D4 (feature `pi-inheritance`): re-derive the send-queue
    /// donation edge — the head waiter (single-donor, head-waiter-only)
    /// donates to the endpoint's current counterpart. Called after every
    /// queue-affecting event so a new head or a changed counterpart
    /// re-establishes the edge; a `None` counterpart releases it.
    /// `pi_move_donation` takes only the involved THREADS locks, honouring
    /// the CAP_SPACE -> THREADS order already in force here (D7).
    #[cfg(feature = "pi-inheritance")]
    fn pi_reassess_send_head(&mut self) {
        if let Some(head) = self.send_head {
            crate::sched::scheduler::pi_move_donation(head, self.pi_counterpart);
        }
    }

    fn is_live_waiter(entry: &ThreadEntry, sending: bool) -> bool {
        !entry.tcb.dying
            && !entry.tcb.ipc_timed_out
            && if sending {
                matches!(entry.tcb.state, ThreadState::BlockedOnSend | ThreadState::Faulted)
            } else {
                entry.tcb.state == ThreadState::BlockedOnReceive
            }
    }

    pub fn push_send(&mut self, thread_idx: usize) {
        {
            let guard = THREADS[thread_idx].lock();
            let Some(entry) = guard.as_ref() else { return };
            if !Self::is_live_waiter(entry, true)
                || self.send_head == Some(thread_idx)
                || self.recv_head == Some(thread_idx)
                || entry.tcb.prev_blocked.is_some()
                || entry.tcb.next_blocked.is_some()
            {
                return;
            }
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

        // C2-D3 (feature `pi-inheritance`): publish event — if the pushed
        // thread became the send head, it donates to the current
        // counterpart; otherwise the reassess is a no-op refresh of the
        // existing head's edge.
        #[cfg(feature = "pi-inheritance")]
        self.pi_reassess_send_head();
    }

    /// C2-D5 (feature `pi-inheritance-order`): scan a FIFO-linked wait
    /// queue and return the LIVE (non-dying) waiter with the highest
    /// `effective_priority` — the FIRST among equals (FIFO tie-break).
    /// The queue stays FIFO-linked; only the delivery selection changes.
    /// Dying entries are skipped, not unlinked — the delete path purges
    /// them (`remove_thread_from_ipc_queues` → `remove_thread`).
    ///
    /// Lock order (F-14): the walk order is QUEUE order, an arbitrary index
    /// order, while `do_switch_inner` takes `THREADS` pairs strictly
    /// index-ordered. Callers reach this walk holding `THREADS[current]`
    /// (and often `CAP_SPACE`), so a blocking lock here would close a
    /// `THREADS[a] ⇄ THREADS[b]` cycle. Every read below is `try_lock` —
    /// contention fails the selection (`None`) and the caller falls back
    /// to the slowpath, matching the six neighbouring fastpath sites.
    #[cfg(feature = "pi-inheritance-order")]
    fn select_max_effective(head: Option<usize>, sending: bool) -> Option<usize> {
        let mut best: Option<(usize, u8)> = None;
        let mut cur = head;
        for _ in 0..MAX_THREADS {
            let Some(idx) = cur else { break };
            let (eff, stale, next) = {
                let g = THREADS[idx].try_lock()?;
                match g.as_ref() {
                    Some(entry) => (
                        entry.tcb.effective_priority,
                        !Self::is_live_waiter(entry, sending),
                        entry.tcb.next_blocked,
                    ),
                    None => (0, true, None),
                }
            };
            cur = next;
            if stale {
                continue;
            }
            match best {
                Some((_, b_eff)) if b_eff >= eff => {}
                _ => best = Some((idx, eff)),
            }
        }
        best.map(|(i, _)| i)
    }

    /// C2-D5: ordered selection over the receive queue — the fastpath
    /// picks the receiver through this instead of `recv_head()`.
    #[cfg(feature = "pi-inheritance-order")]
    pub fn select_recv_ordered(&self) -> Option<usize> {
        Self::select_max_effective(self.recv_head, false)
    }

    /// C2-D5: ordered selection over the send queue — the chained-
    /// delivery fastpath picks the next client through this instead of
    /// `send_head()`.
    #[cfg(feature = "pi-inheritance-order")]
    pub fn select_send_ordered(&self) -> Option<usize> {
        Self::select_max_effective(self.send_head, true)
    }

    /// C2-D5: unlink a caller-selected waiter that is NOT at the head —
    /// the entry is already locked by the caller. Neighbor fix-ups use
    /// try_lock exactly like the head path: contention fails the pop and
    /// the caller falls back to the slowpath.
    ///
    /// F-15: BOTH neighbour locks are acquired before ANY link is mutated.
    /// Writing `prev.next_blocked` before the `next` try_lock could fail
    /// would leave the forward chain skipping `idx` while `idx`'s own
    /// links still point into the queue and head/tail still reference it —
    /// a corrupted queue the slowpath cannot repair (lost wakeup). On a
    /// failed second `try_lock` the first guard simply drops: the queue
    /// is entirely unchanged.
    #[cfg(feature = "pi-inheritance-order")]
    fn unlink_ordered_already_locked(
        head: &mut Option<usize>,
        tail: &mut Option<usize>,
        idx: usize,
        entry: &mut ThreadEntry,
    ) -> Option<()> {
        let prev = entry.tcb.prev_blocked;
        let next = entry.tcb.next_blocked;
        let mut prev_guard = match prev {
            Some(p) => Some(THREADS[p].try_lock()?),
            None => None,
        };
        let mut next_guard = match next {
            Some(n) => Some(THREADS[n].try_lock()?),
            None => None,
        };
        if let Some(e) = prev_guard.as_mut().and_then(|g| g.as_mut()) {
            e.tcb.next_blocked = next;
        }
        if let Some(e) = next_guard.as_mut().and_then(|g| g.as_mut()) {
            e.tcb.prev_blocked = prev;
        }
        if *head == Some(idx) {
            *head = next;
        }
        if *tail == Some(idx) {
            *tail = prev;
        }
        entry.tcb.prev_blocked = None;
        entry.tcb.next_blocked = None;
        Some(())
    }

    pub fn pop_send(&mut self) -> Option<PoppedPeer> {
        // C2-D5 (feature `pi-inheritance-order`): delivery selection picks
        // the highest-effective live waiter (FIFO tie-break); the queue
        // stays FIFO-linked and removal reuses remove_from_queue.
        #[cfg(feature = "pi-inheritance-order")]
        {
            let idx = Self::select_max_effective(self.send_head, true)?;
            let generation = THREADS[idx]
                .lock()
                .as_ref()
                .map(|entry| entry.tcb.generation)
                .unwrap_or(0);
            // The wait ends at delivery: take the donor edge for release
            // after unlink (same contract as the FIFO pop).
            let donate_peer = THREADS[idx]
                .lock()
                .as_mut()
                .and_then(|entry| entry.tcb.pi_donated_to.take());
            Self::remove_from_queue(&mut self.send_head, &mut self.send_tail, idx);
            if let Some(peer) = donate_peer {
                crate::sched::scheduler::pi_release_at(idx, peer, 0);
            }
            self.pi_reassess_send_head();
            return Some(PoppedPeer { idx, generation });
        }
        #[cfg(not(feature = "pi-inheritance-order"))]
        {
        // T2: skip any dying thread at the head. Remove it from the queue and
        // continue to the next candidate. A dying peer is treated as absent.
        // T4b: capture the peer's generation at pop time.
        loop {
            let idx = self.send_head?;

            let (next, is_stale, generation) = if let Some(ref entry) = *THREADS[idx].lock() {
                (
                    entry.tcb.next_blocked,
                    !Self::is_live_waiter(entry, true),
                    entry.tcb.generation,
                )
            } else {
                self.send_head = None;
                self.send_tail = None;
                return None;
            };

            // C2-D3/D7 (feature `pi-inheritance`): the wait ends at delivery
            // pop — take the donor's recorded edge; the peer-side record is
            // released below, once no THREADS guard is held for `idx`.
            #[cfg(feature = "pi-inheritance")]
            let donate_peer = THREADS[idx]
                .lock()
                .as_mut()
                .and_then(|entry| entry.tcb.pi_donated_to.take());

            if is_stale {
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
                #[cfg(feature = "pi-inheritance")]
                if let Some(peer) = donate_peer {
                    crate::sched::scheduler::pi_release_at(idx, peer, 0);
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

            // C2-D3/D4: the delivered waiter's donation is released and the
            // new head re-donates to the current counterpart ("a delivery
            // pops a waiter; a new head donates").
            #[cfg(feature = "pi-inheritance")]
            {
                if let Some(peer) = donate_peer {
                    crate::sched::scheduler::pi_release_at(idx, peer, 0);
                }
                self.pi_reassess_send_head();
            }

            return Some(PoppedPeer { idx, generation });
        }
        }
    }

    pub fn push_recv(&mut self, thread_idx: usize) {
        // L07: a receive-side engage is the endpoint's server mark —
        // record it and reopen a dead-latched endpoint (the respawned
        // service's first wait makes it servable again).
        self.last_receiver = Some(thread_idx);
        self.server_dead = false;
        {
            let guard = THREADS[thread_idx].lock();
            let Some(entry) = guard.as_ref() else { return };
            if !Self::is_live_waiter(entry, false)
                || self.recv_head == Some(thread_idx)
                || self.send_head == Some(thread_idx)
                || entry.tcb.prev_blocked.is_some()
                || entry.tcb.next_blocked.is_some()
            {
                return;
            }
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

        // C2-D4 (feature `pi-inheritance`): if the thread re-entering the
        // receive queue was this endpoint's engaged counterpart, the
        // endpoint is no longer busy — drop the counterpart and release the
        // send head's donation edge ("re-established when the peer
        // changes").
        #[cfg(feature = "pi-inheritance")]
        if self.pi_counterpart == Some(thread_idx) {
            self.pi_counterpart = None;
            self.pi_reassess_send_head();
        }
    }

    pub fn pop_recv(&mut self) -> Option<PoppedPeer> {
        // C2-D5 (feature `pi-inheritance-order`): delivery selection picks
        // the highest-effective live receiver (FIFO tie-break); the queue
        // stays FIFO-linked and removal reuses remove_from_queue.
        #[cfg(feature = "pi-inheritance-order")]
        {
            let idx = Self::select_max_effective(self.recv_head, false)?;
            let generation = THREADS[idx]
                .lock()
                .as_ref()
                .map(|entry| entry.tcb.generation)
                .unwrap_or(0);
            // Defensive: a recv waiter never donates, but a stale edge is
            // released rather than left behind (same as the FIFO pop).
            let donate_peer = THREADS[idx]
                .lock()
                .as_mut()
                .and_then(|entry| entry.tcb.pi_donated_to.take());
            Self::remove_from_queue(&mut self.recv_head, &mut self.recv_tail, idx);
            if let Some(peer) = donate_peer {
                crate::sched::scheduler::pi_release_at(idx, peer, 0);
            }
            self.pi_counterpart = Some(idx);
            self.pi_reassess_send_head();
            return Some(PoppedPeer { idx, generation });
        }
        #[cfg(not(feature = "pi-inheritance-order"))]
        {
        // T2: skip any dying thread at the head. Remove it from the queue and
        // continue to the next candidate. A dying peer is treated as absent.
        // T4b: capture the peer's generation at pop time.
        loop {
            let idx = self.recv_head?;

            let (next, is_stale, generation) = if let Some(ref entry) = *THREADS[idx].lock() {
                (
                    entry.tcb.next_blocked,
                    !Self::is_live_waiter(entry, false),
                    entry.tcb.generation,
                )
            } else {
                self.recv_head = None;
                self.recv_tail = None;
                return None;
            };

            // C2-D7 (feature `pi-inheritance`): defensive take of the popped
            // receiver's recorded donation edge — a recv waiter never
            // donates, but a stale edge is released rather than left behind.
            #[cfg(feature = "pi-inheritance")]
            let donate_peer = THREADS[idx]
                .lock()
                .as_mut()
                .and_then(|entry| entry.tcb.pi_donated_to.take());

            if is_stale {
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
                #[cfg(feature = "pi-inheritance")]
                {
                    if let Some(peer) = donate_peer {
                        crate::sched::scheduler::pi_release_at(idx, peer, 0);
                    }
                    if self.pi_counterpart == Some(idx) {
                        self.pi_counterpart = None;
                        self.pi_reassess_send_head();
                    }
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

            // C2-D3: the popped receiver becomes the endpoint's engaged
            // counterpart — a queued send head now donates to it.
            #[cfg(feature = "pi-inheritance")]
            {
                if let Some(peer) = donate_peer {
                    crate::sched::scheduler::pi_release_at(idx, peer, 0);
                }
                self.pi_counterpart = Some(idx);
                self.pi_reassess_send_head();
            }

            return Some(PoppedPeer { idx, generation });
        }
        }
    }

    pub fn pop_recv_already_locked(
        &mut self,
        idx: usize,
        entry: &mut ThreadEntry,
    ) -> Option<PoppedPeer> {
        // C2-D5 (feature `pi-inheritance-order`): the caller's ordered
        // selection may be a mid-queue waiter — unlink it from its
        // recorded position instead of assuming it is the head.
        #[cfg(feature = "pi-inheritance-order")]
        if self.recv_head != Some(idx) {
            if !Self::is_live_waiter(entry, false) {
                Self::unlink_ordered_already_locked(
                    &mut self.recv_head,
                    &mut self.recv_tail,
                    idx,
                    entry,
                );
                entry.tcb.pi_donated_to = None;
                if self.pi_counterpart == Some(idx) {
                    self.pi_counterpart = None;
                }
                return None;
            }
            let generation = entry.tcb.generation;
            Self::unlink_ordered_already_locked(
                &mut self.recv_head,
                &mut self.recv_tail,
                idx,
                entry,
            )?;
            entry.tcb.pi_donated_to = None;
            self.pi_counterpart = Some(idx);
            return Some(PoppedPeer { idx, generation });
        }

        let next = entry.tcb.next_blocked;
        let generation = entry.tcb.generation;

        // T2: if the peer we popped is being deleted, drop it from the queue and
        // return None as if no peer were ready.
        if !Self::is_live_waiter(entry, false) {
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
            #[cfg(feature = "pi-inheritance")]
            {
                entry.tcb.pi_donated_to = None;
                if self.pi_counterpart == Some(idx) {
                    self.pi_counterpart = None;
                }
            }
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
        // C2-D3 (feature `pi-inheritance`): the popped receiver is now the
        // engaged counterpart. The peer-record side of any queue-edge
        // donation and the send-head re-donation are completed by the
        // caller, which already holds the relevant THREADS locks.
        #[cfg(feature = "pi-inheritance")]
        {
            entry.tcb.pi_donated_to = None;
            self.pi_counterpart = Some(idx);
        }

        Some(PoppedPeer { idx, generation })
    }

    pub fn pop_send_already_locked(
        &mut self,
        idx: usize,
        entry: &mut ThreadEntry,
    ) -> Option<PoppedPeer> {
        // C2-D5 (feature `pi-inheritance-order`): the caller's ordered
        // selection may be a mid-queue waiter — unlink it from its
        // recorded position instead of assuming it is the head.
        #[cfg(feature = "pi-inheritance-order")]
        if self.send_head != Some(idx) {
            if !Self::is_live_waiter(entry, true) {
                Self::unlink_ordered_already_locked(
                    &mut self.send_head,
                    &mut self.send_tail,
                    idx,
                    entry,
                );
                entry.tcb.pi_donated_to = None;
                return None;
            }
            let generation = entry.tcb.generation;
            Self::unlink_ordered_already_locked(
                &mut self.send_head,
                &mut self.send_tail,
                idx,
                entry,
            )?;
            // The queue edge ends at delivery pop; the caller either
            // re-establishes it as a reply edge or releases it on the
            // recorded peer — same contract as the head path.
            entry.tcb.pi_donated_to = None;
            return Some(PoppedPeer { idx, generation });
        }

        let next = entry.tcb.next_blocked;
        let generation = entry.tcb.generation;

        // T2: if the peer we popped is being deleted, drop it from the queue and
        // return None as if no peer were ready. The next pop will see the new
        // head (or the same one if try_lock below failed).
        if !Self::is_live_waiter(entry, true) {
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
            // C2-D7 (feature `pi-inheritance`): the donor-side edge ends
            // here; the peer-side record clears at the counterpart's next
            // donation event (bounded staleness — the caller cannot take
            // further THREADS locks without risking a lock-order cycle).
            #[cfg(feature = "pi-inheritance")]
            {
                entry.tcb.pi_donated_to = None;
            }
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
        // C2-D3 (feature `pi-inheritance`): the queue edge ends at delivery
        // pop; the caller either re-establishes it as a reply edge (refresh
        // of the same record) or releases it on the recorded peer.
        #[cfg(feature = "pi-inheritance")]
        {
            entry.tcb.pi_donated_to = None;
        }

        Some(PoppedPeer { idx, generation })
    }

    /// L03-IPC (apex residual): generation-gated requeue of a previously
    /// popped receive waiter. The `PoppedPeer` receipt pins the slot's
    /// generation at pop time; the re-check under the same CAP_SPACE
    /// hold refuses a slot that turned over, woke, or went stale — it is
    /// never re-linked. (The syscall layer's `requeue_ipc_receiver`
    /// additionally gates on `pending_ipc` — a delivery-payload concern
    /// above this queue primitive.) Returns true only when the waiter is
    /// linked again.
    ///
    /// Exercised by the r01a-host lane03_ipc_stale_queue suite; the
    /// in-kernel receiver-requeue path uses `requeue_ipc_receiver` in
    /// syscall/mod.rs, which performs the same gate inline.
    #[allow(dead_code)]
    pub fn push_recv_if_waiter(&mut self, peer: PoppedPeer) -> bool {
        let live = if let Some(ref entry) = *THREADS[peer.idx].lock() {
            entry.tcb.generation == peer.generation && Self::is_live_waiter(entry, false)
        } else {
            false
        };
        if !live {
            return false;
        }
        self.push_recv(peer.idx);
        true
    }

    /// L03-IPC: send-queue twin of `push_recv_if_waiter` — live send
    /// waiters are `BlockedOnSend` or the fault-report arm's parked
    /// `Faulted` sender (see `is_live_waiter`).
    pub fn push_send_if_waiter(&mut self, peer: PoppedPeer) -> bool {
        let live = if let Some(ref entry) = *THREADS[peer.idx].lock() {
            entry.tcb.generation == peer.generation && Self::is_live_waiter(entry, true)
        } else {
            false
        };
        if !live {
            return false;
        }
        self.push_send(peer.idx);
        true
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
        // C2-D7 (feature `pi-inheritance`): queue-purge donation cleanup —
        // release the removed thread's recorded donation edge, drop the
        // counterpart if it named this thread, and re-derive the send head's
        // donation (a new head donates).
        #[cfg(feature = "pi-inheritance")]
        {
            let donate_peer = THREADS[thread_idx]
                .lock()
                .as_mut()
                .and_then(|entry| entry.tcb.pi_donated_to.take());
            if let Some(peer) = donate_peer {
                crate::sched::scheduler::pi_release_at(thread_idx, peer, 0);
            }
            if self.pi_counterpart == Some(thread_idx) {
                self.pi_counterpart = None;
            }
            if removed_send {
                self.pi_reassess_send_head();
            }
        }
        removed_send || removed_recv
    }

    pub fn recv_head(&self) -> Option<usize> {
        self.recv_head
    }

    pub fn send_head(&self) -> Option<usize> {
        self.send_head
    }

    /// L07: the endpoint's recorded server — the thread that most
    /// recently expressed receive intent (`receive`/`push_recv`).
    pub fn last_receiver(&self) -> Option<usize> {
        self.last_receiver
    }

    /// L07: is a new send to this endpoint a dead letter — the serving
    /// thread died and no receiver has re-engaged since?
    pub fn server_dead(&self) -> bool {
        self.server_dead
    }

    /// L07: first LIVE waiter parked on the receive queue, or `None`.
    /// `delete_thread` uses it to decide whether a dying thread's death
    /// orphans the endpoint — a surviving parked receiver inherits the
    /// server mark instead of the queue being drained.
    fn first_live_recv_waiter(&self) -> Option<usize> {
        let mut cur = self.recv_head;
        for _ in 0..MAX_THREADS {
            let Some(idx) = cur else { break };
            match THREADS[idx].lock().as_ref() {
                Some(entry) if Self::is_live_waiter(entry, false) => return Some(idx),
                Some(entry) => cur = entry.tcb.next_blocked,
                None => break,
            }
        }
        None
    }

    /// L07 dead-endpoint drain: `dying` was this endpoint's recorded
    /// server and is gone. If a surviving live receiver is parked here
    /// the endpoint stays alive — the mark hands off to it. Otherwise
    /// latch `server_dead` (new sends fail fast) and fail every queued
    /// sender with `error`: the typed error is stamped into
    /// `pending_send_error` (the `SYS_SEND` resume slot) AND the saved
    /// frame's `rax` (the `SYS_CALL` queued-sender resume reads the
    /// frame), and `reply_server` is cleared so no dead name survives.
    /// The popped waiters are pushed into `woken` for the caller to
    /// unblock after CAP_SPACE is released (collect-then-unblock, the
    /// same discipline as the IPC-timeout purge). Returns how many
    /// senders were popped.
    ///
    /// Must be called under the CAP_SPACE hold that iterates
    /// `space.endpoints` — `THREADS[i].lock()` taken here honours the
    /// CAP_SPACE -> THREADS order.
    pub fn dead_server_drain(
        &mut self,
        dying: usize,
        error: u64,
        woken: &mut heapless::Vec<PoppedPeer, MAX_THREADS>,
    ) -> usize {
        if self.last_receiver != Some(dying) {
            return 0;
        }
        if let Some(next) = self.first_live_recv_waiter() {
            self.last_receiver = Some(next);
            return 0;
        }
        self.last_receiver = None;
        self.server_dead = true;
        let mut count = 0usize;
        // Bounded unlink loop: remove the first LIVE send waiter, stamp
        // the typed error where each resume shape reads it
        // (`pending_send_error` for the SYS_SEND resume, the saved
        // frame's `rax` for the SYS_CALL queued-sender resume), and
        // repeat until none remain. Blocking THREADS locks are used —
        // never try_lock — because under the CAP_SPACE hold the
        // CAP_SPACE -> THREADS order is honoured, and a contended node
        // must not cut the drain short and leave a waiter wedged on a
        // dead endpoint. Already-dead waiters (dying / timed-out) are
        // left linked: their own delete/timeout paths unlink them.
        loop {
            let mut cur = self.send_head;
            let mut found: Option<(usize, u64)> = None;
            for _ in 0..MAX_THREADS {
                let Some(idx) = cur else { break };
                match THREADS[idx].lock().as_ref() {
                    Some(entry) => {
                        if Self::is_live_waiter(entry, true) {
                            found = Some((idx, entry.tcb.generation));
                            break;
                        }
                        cur = entry.tcb.next_blocked;
                    }
                    None => break,
                }
            }
            let Some((idx, generation)) = found else { break };
            Self::remove_from_queue(&mut self.send_head, &mut self.send_tail, idx);
            // The slot may have turned over between the live check and
            // this lock — only a generation-matching entry gets the typed
            // error (a stale peer's wake is gen-gated by the caller too).
            if let Some(ref mut entry) = *THREADS[idx].lock() {
                if entry.tcb.generation == generation {
                    entry.tcb.pending_send_error = Some(error);
                    // Lane-07 (reply-pin split): the failed waiter's
                    // caller-side pin is wait-instance residue — drop it.
                    // Its `reply_thread` (a reply IT owes someone else)
                    // is a separate live obligation and survives.
                    entry.tcb.reply_server = None;
                    let f = entry.tcb.syscall_frame;
                    if f != 0 {
                        unsafe {
                            (*(f as *mut crate::syscall::abi::SyscallFrame)).rax = error;
                        }
                    }
                }
            }
            // LANE-09 pin (bounded-collection "alloc" honesty): `woken`
            // has capacity MAX_THREADS and this loop pops at most one
            // waiter per `0..MAX_THREADS` iteration, so the push can
            // never overflow — `let _ =` is the honest receipt, not a
            // dropped wake. If that bound equality ever breaks, the
            // failure mode is a waiter's typed error already stored
            // above but its wake silently dropped — do not widen the
            // loop bound without widening `woken`.
            let _ = woken.push(PoppedPeer { idx, generation });
            count += 1;
        }
        count
    }

    /// L07 revoke-drain: the endpoint OBJECT itself is dying — its last
    /// capability was removed (`SYS_CNODE_REVOKE`, CSpace destroy, or the
    /// orphan sweep) and `free_residual_object` clears the registry slot
    /// right after this call. Unlike `dead_server_drain` there is NO
    /// surviving receiver to inherit the mark: every waiter still parked
    /// on the object — queued sender AND parked receiver — is orphaned
    /// permanently, because a dead cap can never resolve to the object
    /// again. Each live waiter is failed with `error`
    /// (`SYS_ERR_IPC_PEER_DEAD`), the same bounded typed failure a
    /// dead-server caller gets.
    ///
    /// `server_dead` is latched as a belt-and-suspenders dead-letter
    /// marker for any code path still holding a `&mut IpcEndpoint`
    /// snapshot of the dying object. Both queues are unlinked
    /// completely — the queues die with the object, so no wait link may
    /// survive it (a stale `prev_blocked`/`next_blocked` on a recycled
    /// TCB slot would refuse its next IPC enqueue forever). Dead or
    /// timed-out entries are unlinked without a wake: their own
    /// delete/timeout paths own them.
    ///
    /// Must be called under the CAP_SPACE hold that owns
    /// `space.endpoints` — the `THREADS[i].lock()` pairs taken here
    /// honour the CAP_SPACE -> THREADS order. The collected peers ride
    /// `PENDING_IPC_WAKES` so the caller's generation-gated unblocks run
    /// only after CAP_SPACE is released (collect-then-unblock, the same
    /// discipline as `fail_dead_server_endpoints`).
    pub fn object_dead_drain(
        &mut self,
        error: u64,
        woken: &mut heapless::Vec<PoppedPeer, MAX_THREADS>,
    ) -> usize {
        self.last_receiver = None;
        self.server_dead = true;
        #[cfg(feature = "pi-inheritance")]
        {
            self.pi_counterpart = None;
        }
        let mut count =
            Self::drain_dead_queue(&mut self.send_head, &mut self.send_tail, true, error, woken);
        count +=
            Self::drain_dead_queue(&mut self.recv_head, &mut self.recv_tail, false, error, woken);
        count
    }

    /// Unlink-everything walk for `object_dead_drain`: the queue dies
    /// with the object, so EVERY entry is removed — live or not — then
    /// the live ones are stamped where their resume shape reads the
    /// result and collected into `woken`. Senders get
    /// `pending_send_error` (the SYS_SEND resume slot) AND the saved
    /// frame's `rax` (the queued SYS_CALL sender's resume reads the
    /// frame); parked receivers get the saved frame's `rax` only — the
    /// SYS_RECV/REPLY_RECV resume reads it when `take_pending_ipc`
    /// returns empty. `reply_server` is cleared either way so no dead
    /// name survives the teardown. Returns the number of waiters queued
    /// for wake.
    fn drain_dead_queue(
        head: &mut Option<usize>,
        tail: &mut Option<usize>,
        sending: bool,
        error: u64,
        woken: &mut heapless::Vec<PoppedPeer, MAX_THREADS>,
    ) -> usize {
        let mut count = 0usize;
        let mut cur = *head;
        *head = None;
        *tail = None;
        for _ in 0..MAX_THREADS {
            let Some(idx) = cur else { break };
            let next = if let Some(ref mut entry) = *THREADS[idx].lock() {
                let next = entry.tcb.next_blocked;
                entry.tcb.prev_blocked = None;
                entry.tcb.next_blocked = None;
                if Self::is_live_waiter(entry, sending) {
                    if sending {
                        entry.tcb.pending_send_error = Some(error);
                    }
                    // Lane-07 (reply-pin split): drop the caller-side
                    // reply-wait pin (wait-instance residue); the
                    // server-side `reply_thread` owed-pin is an
                    // unrelated live obligation and must survive.
                    entry.tcb.reply_server = None;
                    let f = entry.tcb.syscall_frame;
                    if f != 0 {
                        unsafe {
                            (*(f as *mut crate::syscall::abi::SyscallFrame)).rax = error;
                        }
                    }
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
        self.last_delivered = None;
        // L07: a send to a dead-latched endpoint is a dead letter — fail
        // fast instead of queueing a waiter no receiver will ever pop.
        if self.server_dead {
            return SendResult::PeerDead;
        }
        if let Some(receiver) = self.pop_recv() {
            // Receiver is waiting — deliver directly
            let mut delivered_msg = msg;
            delivered_msg.badge = badge;
            self.last_delivered = Some(receiver);
            SendResult::Delivered {
                receiver_idx: receiver.idx,
                delivered_msg,
            }
        } else {
            // No receiver — queue the sender
            if let Some(ref mut entry) = *THREADS[sender_idx].lock() {
                // L15-IPC: the sender is RUNNING — any blocked-link or
                // wait-outcome field it still carries is residue from a
                // dead wait; drain it before the state write so
                // `push_send` can never refuse this park into an
                // invisible (linkless) block.
                entry.tcb.begin_ipc_wait();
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
        self.last_received = None;
        // L07: record the engaged receiver (the endpoint's server mark)
        // and reopen a dead-latched endpoint.
        self.last_receiver = Some(receiver_idx);
        self.server_dead = false;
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
                message: msg,
            }
        } else {
            // No sender — queue the receiver. L15-IPC: `begin_ipc_wait`
            // drains wait-instance residue (dead links, an abandoned
            // `pending_ipc`, stale deadline/timeout) BEFORE the state
            // write — a parked `BlockedOnReceive` whose fields read stale
            // fails every later sender pop and wedges the endpoint.
            if let Some(ref mut entry) = *THREADS[receiver_idx].lock() {
                entry.tcb.begin_ipc_wait();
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
    /// L07 dead-endpoint delivery: the endpoint is latched server-dead —
    /// its last engaged receiver died with no other receiver parked.
    /// The send fails fast with `SYS_ERR_IPC_PEER_DEAD` instead of
    /// queueing a dead letter. The latch clears when a receiver
    /// re-engages (`receive`/`push_recv` — a respawned service reopens
    /// the endpoint).
    PeerDead,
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
