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

        // L03-IPC: the wait links are intrusive and shared across every
        // endpoint/notification queue — a thread already linked anywhere
        // must never be pushed again (a second link would splice two
        // queues into one corrupted list). `prev`/`next` catch mid-list
        // membership; a singleton head leaves both `None`, so the head
        // fields are checked too. Refusal leaves the existing link
        // intact — the queue that owns it still pops (or stale-drops) it.
        {
            let guard = THREADS[thread_idx].lock();
            if let Some(ref entry) = *guard {
                if self.send_head == Some(thread_idx)
                    || self.recv_head == Some(thread_idx)
                    || entry.tcb.prev_blocked.is_some()
                    || entry.tcb.next_blocked.is_some()
                {
                    return;
                }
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
                    // L03-IPC: skip stale entries � not merely dying, but
                    // any TCB that no longer waits on this queue's side
                    // (send waiters are BlockedOnSend or the fault arm's
                    // parked Faulted; recv waiters are BlockedOnReceive).
                    Some(entry) => (
                        entry.tcb.effective_priority,
<<<<<<< HEAD
                        entry.tcb.dying
                            || if sending {
                                !matches!(
                                    entry.tcb.state,
                                    ThreadState::BlockedOnSend | ThreadState::Faulted
                                )
                            } else {
                                entry.tcb.state != ThreadState::BlockedOnReceive
                            },
=======
                        !Self::is_live_waiter(entry, sending),
>>>>>>> integration/native-alpha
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
        // L03-IPC: "dying" alone is too narrow — a queued entry whose TCB no
        // longer waits on THIS queue is equally stale: a timeout wake flipped
        // it to Ready before the C1 purge ran, a suspend/resume changed its
        // state, or the slot was freed and re-bound. Defensive unlink-on-pop:
        // verify the entry is still a live send-waiter (BlockedOnSend, or the
        // fault-report arm's parked Faulted sender) and drop it otherwise —
        // never deliver into a stale slot.
        loop {
            let idx = self.send_head?;

            let (next, is_stale, generation) = if let Some(ref entry) = *THREADS[idx].lock() {
                (
                    entry.tcb.next_blocked,
<<<<<<< HEAD
                    entry.tcb.dying
                        || !matches!(
                            entry.tcb.state,
                            ThreadState::BlockedOnSend | ThreadState::Faulted
                        ),
=======
                    !Self::is_live_waiter(entry, true),
>>>>>>> integration/native-alpha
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

        // L03-IPC: same already-linked refusal as `push_send` — the shared
        // intrusive links cannot name two queues at once.
        {
            let guard = THREADS[thread_idx].lock();
            if let Some(ref entry) = *guard {
                if self.recv_head == Some(thread_idx)
                    || self.send_head == Some(thread_idx)
                    || entry.tcb.prev_blocked.is_some()
                    || entry.tcb.next_blocked.is_some()
                {
                    return;
                }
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
        // L03-IPC: same stale-entry rule as the send queue — a recv-queue
        // entry is live only while its TCB still waits on receive
        // (BlockedOnReceive, not dying). Ready/Suspended/reused slots are
        // dropped here rather than tripping the caller's "slot reused"
        // revalidation.
        loop {
            let idx = self.recv_head?;

            let (next, is_stale, generation) = if let Some(ref entry) = *THREADS[idx].lock() {
                (
                    entry.tcb.next_blocked,
<<<<<<< HEAD
                    entry.tcb.dying || entry.tcb.state != ThreadState::BlockedOnReceive,
=======
                    !Self::is_live_waiter(entry, false),
>>>>>>> integration/native-alpha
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
<<<<<<< HEAD
            // L03-IPC: stale mid-queue entries (dying, or no longer a
            // receive waiter) unlink and refuse — never delivered.
            if entry.tcb.dying || entry.tcb.state != ThreadState::BlockedOnReceive {
=======
            if !Self::is_live_waiter(entry, false) {
>>>>>>> integration/native-alpha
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
<<<<<<< HEAD
        // L03-IPC: same staleness rule for a non-dying peer whose TCB no
        // longer waits on receive — the fastpath's state pre-check narrows
        // this to a race window, so unlink-and-refuse rather than deliver.
        if entry.tcb.dying || entry.tcb.state != ThreadState::BlockedOnReceive {
=======
        if !Self::is_live_waiter(entry, false) {
>>>>>>> integration/native-alpha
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
<<<<<<< HEAD
            // L03-IPC: stale mid-queue entries unlink and refuse — live
            // send waiters are BlockedOnSend or the fault arm's Faulted.
            if entry.tcb.dying
                || !matches!(
                    entry.tcb.state,
                    ThreadState::BlockedOnSend | ThreadState::Faulted
                )
            {
=======
            if !Self::is_live_waiter(entry, true) {
>>>>>>> integration/native-alpha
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
<<<<<<< HEAD
        // L03-IPC: same staleness rule — a non-dying entry that no longer
        // waits on send (BlockedOnSend, or the fault arm's parked Faulted)
        // is dropped, not delivered.
        if entry.tcb.dying
            || !matches!(
                entry.tcb.state,
                ThreadState::BlockedOnSend | ThreadState::Faulted
            )
        {
=======
        if !Self::is_live_waiter(entry, true) {
>>>>>>> integration/native-alpha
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

    /// L03-IPC: requeue a previously popped receiver ONLY while its slot
    /// still holds the same live waiter — exact generation, still
    /// `BlockedOnReceive`, not dying. A send/recv slowpath that cannot
    /// complete a delivery (cap deposit refused, stale peer frame) uses
    /// this instead of a bare `push_recv`: the slot can turn over between
    /// pop and requeue, and a bare push would link a dying or recycled
    /// thread — re-creating the "stale slot" class this change removes.
    /// Returns false when the slot no longer names that waiter — the
    /// caller must not treat it as queued.
    pub fn push_recv_if_waiter(&mut self, peer: PoppedPeer) -> bool {
        let live = if let Some(ref entry) = *THREADS[peer.idx].lock() {
            !entry.tcb.dying
                && entry.tcb.generation == peer.generation
                && entry.tcb.state == ThreadState::BlockedOnReceive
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
    /// `Faulted` sender.
    pub fn push_send_if_waiter(&mut self, peer: PoppedPeer) -> bool {
        let live = if let Some(ref entry) = *THREADS[peer.idx].lock() {
            !entry.tcb.dying
                && entry.tcb.generation == peer.generation
                && matches!(
                    entry.tcb.state,
                    ThreadState::BlockedOnSend | ThreadState::Faulted
                )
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
