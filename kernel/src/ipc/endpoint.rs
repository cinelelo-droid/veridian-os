//! # IPC Endpoint
//!
//! Synchronous rendezvous-based IPC. A sender blocks until a receiver
//! is waiting (and vice versa). When both are present, the message
//! is transferred directly and both threads are unblocked.
//!
//! Uses zero-dynamic-allocation intrusive list queue.

use super::message::MessageRegisters;
use crate::cap::capability::ObjectHandle;
use crate::sched::scheduler::{ThreadEntry, MAX_THREADS, THREADS};
use crate::sched::tcb::{BlockedOn, ThreadState};

/// orch4-smprace: the SYS_CALL door rendezvous runs under TWO separate
/// `CAP_SPACE` holds -- `ipc_endpoint_call_pop_checked` (pop a waiting
/// receiver) and, only when that found none, `IpcEndpoint::send` (queue
/// the caller). On one CPU nothing runs between them (syscalls run at
/// IF=0). With receivers on other CPUs a receiver can enqueue itself in
/// that window; `send` then popped it and returned `Delivered`, which the
/// door's fallback treats as "send failed": the receiver stayed
/// `BlockedOnReceive`, unlinked from every queue and never woken (a server
/// stranded for good -- the console provider under `--smp 4`).
///
/// The empty pop stamps this CPU's slot with the endpoint; the `send`
/// that follows on the same CPU consumes the stamp and, when a receiver
/// is now waiting, pops nothing and requests a retry instead: the
/// dispatch wrapper re-runs the (side-effect free so far) CALL, whose
/// first hold now pops the receiver. Slots are cleared at every syscall
/// exit, so a stamp never outlives its syscall.
const CALL_FALLBACK_SLOTS: usize = 8;
static CALL_FALLBACK_EP: [core::sync::atomic::AtomicU64; CALL_FALLBACK_SLOTS] =
    [const { core::sync::atomic::AtomicU64::new(0) }; CALL_FALLBACK_SLOTS];
static CALL_RETRY: [core::sync::atomic::AtomicBool; CALL_FALLBACK_SLOTS] =
    [const { core::sync::atomic::AtomicBool::new(false) }; CALL_FALLBACK_SLOTS];

#[inline]
fn call_fallback_key(handle: ObjectHandle) -> u64 {
    (handle.id << 32) | u64::from(handle.generation)
}

/// orch4-smprace: did the last CALL fallback on this CPU ask for a retry?
/// Consumes the request.
pub fn take_call_retry() -> bool {
    let cpu = crate::mm::tlb::current_cpu_index();
    CALL_RETRY
        .get(cpu)
        .is_some_and(|slot| slot.swap(false, core::sync::atomic::Ordering::AcqRel))
}

/// orch4-smprace: syscall-exit reset of this CPU's CALL fallback stamp and
/// retry request.
pub fn clear_call_fallback() {
    let cpu = crate::mm::tlb::current_cpu_index();
    if let (Some(ep), Some(retry)) = (CALL_FALLBACK_EP.get(cpu), CALL_RETRY.get(cpu)) {
        ep.store(0, core::sync::atomic::Ordering::Release);
        retry.store(false, core::sync::atomic::Ordering::Release);
    }
}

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
    /// a-sch-corr (F-SCH-1-2): this endpoint's own registry handle,
    /// stamped by `CapabilitySpace::alloc_endpoint` after allocation. Every
    /// queued waiter's `blocked_on` names this exact (id, generation) — a
    /// stale or relocated link fails the comparison and refuses delivery.
    /// `ObjectHandle::NONE` for a not-registry-allocated endpoint (host
    /// fixtures, self-tests): pushes then record `Endpoint(NONE)` and
    /// still compare consistently.
    self_handle: ObjectHandle,
    /// fix-w25-fault-entry (F-FE-1/F-FE-2): recorded fault
    /// notification, published under `send_fault`'s single atomic
    /// stamp. A fault that arrives while no receiver is parked lands
    /// here persistently — the faulting thread is never linked into
    /// the send queue, so there is no node a remote receive can pop
    /// across a dropped hold (the F-FE-2 window is gone by
    /// construction). Consumed first by every receive leg before the
    /// sender queue is consulted.
    /// corr-w25-fix-fault-entry-rev (F-FER-6): the slot is a
    /// `PendingFault` -- the single-slot boundary is deliberate and
    /// now carries a displaced-record counter (see the type).
    pending_fault: PendingFault,
}

/// corr-w25-fix-fault-entry-rev (F-FER-6): the pinned capacity of an
/// endpoint's pending-fault record -- deliberately 1. The fault door
/// is a one-way notify, so a bounded single slot is the documented
/// design; raising this is a queue shape change, not a tuning knob
/// (the receive legs' consult-first contract and the coalescing
/// policy on `PendingFault::record` are written against the one
/// slot).
pub const PENDING_FAULT_CAPACITY: usize = 1;

/// corr-w25-fix-fault-entry-rev (F-FER-6): the endpoint's recorded
/// fault notification, a DELIBERATE single slot. A second
/// `send_fault` before any receive coalesces -- the newest record is
/// the live one (the displaced thread stays parked Faulted and its
/// snapshot stays TCB-readable), and the displaced notification is
/// counted on `overwritten` instead of silently dropped.
pub struct PendingFault {
    /// The live record -- newest wins.
    slot: Option<FaultNotification>,
    /// Records displaced before a receive consumed them -- the
    /// overwrite counter that makes the deliberate coalescing
    /// boundary observable.
    pub overwritten: u64,
}

impl PendingFault {
    /// Empty record (capacity `PENDING_FAULT_CAPACITY`).
    pub const fn new() -> Self {
        Self {
            slot: None,
            overwritten: 0,
        }
    }

    /// Stamp the newest notification. A still-pending record is
    /// displaced and counted -- the coalescing boundary is a counted
    /// overwrite, never a silent one.
    pub fn record(&mut self, fault: FaultNotification) {
        if self.slot.is_some() {
            self.overwritten += 1;
        }
        self.slot = Some(fault);
    }

    /// Consume the pending record -- the receive legs' consult-first
    /// order is unchanged.
    pub fn take(&mut self) -> Option<FaultNotification> {
        self.slot.take()
    }
}

/// fix-w25-fault-entry (F-FE-1): a recorded out-of-window fault
/// notification. The producer is a Faulted thread — it never joined
/// the send queue and will never be unblocked, so the record carries
/// the delivery payload verbatim (message + the fault door's badge
/// semantics: `sender_tid` provenance) plus the incarnation stamp for
/// diagnostics.
#[derive(Debug, Clone)]
pub struct FaultNotification {
    pub sender_idx: usize,
    pub generation: u64,
    pub sender_tid: u64,
    pub message: MessageRegisters,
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
            self_handle: ObjectHandle::NONE,
            pending_fault: PendingFault::new(),
        }
    }

    /// a-sch-corr (F-SCH-1-2): stamp the registry handle this endpoint was
    /// allocated under — called once by `alloc_endpoint`.
    pub fn set_self_handle(&mut self, handle: ObjectHandle) {
        self.self_handle = handle;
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

    /// a-sch-corr (F-SCH-1-2): shared push prologue — a dying thread is
    /// never re-enqueued (T2, callers tolerate refusal), and an accepted
    /// thread's blocked links are bound to THIS endpoint's identity before
    /// they are written. `blocked_on` is what lets a purge match the link
    /// and a pop refuse a stale/relocated one. The stale cancel marker
    /// from an earlier suspended wait is cleared so the new wait cannot
    /// inherit it.
    fn prepare_waiter(&mut self, thread_idx: usize) -> bool {
        let mut guard = THREADS[thread_idx].lock();
        let Some(ref mut entry) = *guard else {
            return false;
        };
        if entry.tcb.dying {
            entry.tcb.prev_blocked = None;
            entry.tcb.next_blocked = None;
            entry.tcb.blocked_on = None;
            return false;
        }
        // a-ipc-corr (F-IPC-1-1): a Suspended mark names a wait that is
        // already cancelled or never committed — this push must not
        // bind it (the flag clear below is only for residue from a wait
        // that already consumed, never a live arm). An armed cancel flag
        // at bind is likewise instance-true, not stale: leave it
        // standing so the consume reports SYS_ERR_IPC_CANCELLED.
        if entry.tcb.state == ThreadState::Suspended || entry.tcb.ipc_wait_cancelled {
            return false;
        }
        entry.tcb.blocked_on = Some(BlockedOn::Endpoint(self.self_handle));
        // sch-r1-corr (F-SCH-REV-1-6): stamp the fresh wait instance —
        // a deferred purge keyed on an earlier instance of this same
        // object must not cut this wait.
        entry.tcb.ipc_block_seq = entry.tcb.ipc_block_seq.wrapping_add(1);
        entry.tcb.ipc_wait_cancelled = false;
        true
    }

    /// a-sch-corr (F-SCH-1-2b): true iff the candidate's blocked links are
    /// bound to THIS endpoint — the delivery-refusal gate. A node linked
    /// here without a matching `blocked_on` (never produced post-fix;
    /// reachable only through a torn legacy state) is unlinked like a
    /// dying peer and never carries a delivery.
    fn is_bound_here(&self, bound: Option<BlockedOn>) -> bool {
        bound == Some(BlockedOn::Endpoint(self.self_handle))
    }

    /// sch-r1-corr (F-SCH-REV-1-1): the append direction of the identity
    /// discipline — a head/tail cursor is a write-through capability
    /// only while the node it names is still bound to THIS endpoint. A
    /// stale cursor names a node whose `prev_blocked`/`next_blocked`
    /// are its LIVE links in a foreign queue: writing through it grafts
    /// the new waiter onto that queue — the truncation/orphan class via
    /// append.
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

    /// sch-r1-corr (F-SCH-REV-1-1): refuse-and-scan — when an append
    /// cursor fails `cursor_bound_here`, re-derive the anchor by walking
    /// `next_blocked` forward from the head cursor (bounded, read-only —
    /// the same reachability a pop sees) collecting bound-here nodes.
    /// `last` returns the tail anchor; `first` returns the head anchor.
    /// Foreign nodes are only traversed, never written.
    fn last_bound_from_head(&self, head: Option<usize>) -> Option<usize> {
        let mut anchor = None;
        let mut cur = head;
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

    /// sch-r1-corr (F-SCH-REV-1-1): the head-prepend anchor — the FIRST
    /// bound-here node walking forward from the head cursor (the
    /// head-most reachable member the prepended node precedes).
    fn first_bound_from_head(&self, head: Option<usize>) -> Option<usize> {
        let mut cur = head;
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
                return Some(idx);
            }
            cur = next;
        }
        None
    }

    pub fn push_send(&mut self, thread_idx: usize) {
        // T2: a dying thread must never be re-enqueued. Clear its intrusive
        // links and return, treating it as absent. Callers tolerate refusal.
        if !self.prepare_waiter(thread_idx) {
            return;
        }

        // sch-r1-corr (F-SCH-REV-1-1): validate the tail cursor's
        // binding BEFORE writing through it — a stale tail names a node
        // whose next_blocked is its LIVE link in a foreign queue. On
        // mismatch refuse the cursor and scan for the last bound-here
        // node; none found means the queue holds no bound member.
        let anchor = if self.cursor_bound_here(self.send_tail) {
            self.send_tail
        } else {
            self.last_bound_from_head(self.send_head)
        };
        if let Some(tail_idx) = anchor {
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

    /// a-sch-corr (A-SCH-1-3): re-queue a JUST-POPPED peer at the head of
    /// the send queue — the position a FIFO pop removed it from. A
    /// delivery failure re-queues the waiter where it was, not behind
    /// every later waiter at the tail.
    pub fn push_send_front(&mut self, thread_idx: usize) {
        if !self.prepare_waiter(thread_idx) {
            return;
        }

        // sch-r1-corr (F-SCH-REV-1-1): same gate on the head cursor — a
        // stale head names a node whose prev_blocked is a LIVE foreign
        // link; the scan finds the first bound-here node to precede.
        let anchor = if self.cursor_bound_here(self.send_head) {
            self.send_head
        } else {
            self.first_bound_from_head(self.send_head)
        };
        if let Some(head_idx) = anchor {
            if let Some(ref mut entry) = *THREADS[head_idx].lock() {
                entry.tcb.prev_blocked = Some(thread_idx);
            }
            if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
                entry.tcb.prev_blocked = None;
                entry.tcb.next_blocked = Some(head_idx);
            }
            self.send_head = Some(thread_idx);
        } else {
            if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
                entry.tcb.prev_blocked = None;
                entry.tcb.next_blocked = None;
            }
            self.send_head = Some(thread_idx);
            self.send_tail = Some(thread_idx);
        }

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
    /// sch-r1-corr (F-SCH-REV-1-2): foreign-bound entries are skipped
    /// too — selection only ever names a node this queue may deliver.
    /// The post-lock refuse arm below stays, but only as the TOCTOU
    /// revalidation: with the skip here it can no longer re-pick the
    /// same foreign max node forever (the wedge this finding closed).
    ///
    /// Lock order (F-14): the walk order is QUEUE order, an arbitrary index
    /// order, while `do_switch_inner` takes `THREADS` pairs strictly
    /// index-ordered. Callers reach this walk holding `THREADS[current]`
    /// (and often `CAP_SPACE`), so a blocking lock here would close a
    /// `THREADS[a] ⇄ THREADS[b]` cycle. Every read below is `try_lock` —
    /// contention fails the selection (`None`) and the caller falls back
    /// to the slowpath, matching the six neighbouring fastpath sites.
    ///
    /// Best-effort (IPC Fase 6): the walk is O(queue length) — one
    /// `try_lock` per node — and a single contended node aborts the
    /// whole selection, even a node it would itself skip. The
    /// `effective_priority` values compared are read per-node at
    /// different instants and recompute only on the closed D4 event
    /// set, so a successful pick orders over observed, possibly
    /// bounded-stale values — a scheduling hint, never a real-time
    /// guarantee.
    #[cfg(feature = "pi-inheritance-order")]
    fn select_max_effective(head: Option<usize>, self_handle: ObjectHandle) -> Option<usize> {
        let mut best: Option<(usize, u8)> = None;
        let mut cur = head;
        for _ in 0..MAX_THREADS {
            let Some(idx) = cur else { break };
            let (eff, dying, bound, next) = {
                let g = THREADS[idx].try_lock()?;
                match g.as_ref() {
                    Some(entry) => (
                        entry.tcb.effective_priority,
                        entry.tcb.dying,
                        entry.tcb.blocked_on == Some(BlockedOn::Endpoint(self_handle)),
                        entry.tcb.next_blocked,
                    ),
                    None => (0, true, false, None),
                }
            };
            cur = next;
            if dying || !bound {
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
        Self::select_max_effective(self.recv_head, self.self_handle)
    }

    /// C2-D5: ordered selection over the send queue — the chained-
    /// delivery fastpath picks the next client through this instead of
    /// `send_head()`.
    #[cfg(feature = "pi-inheritance-order")]
    pub fn select_send_ordered(&self) -> Option<usize> {
        Self::select_max_effective(self.send_head, self.self_handle)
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
        self_handle: ObjectHandle,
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
        // sch-r1-corr (F-SCH-REV-1-1): the second-order neighbour splice
        // consults identity — a neighbour bound to a different object
        // is never written: its links are its LIVE links elsewhere.
        if let Some(e) = prev_guard.as_mut().and_then(|g| g.as_mut()) {
            if e.tcb.blocked_on == Some(BlockedOn::Endpoint(self_handle)) {
                e.tcb.next_blocked = next;
            }
        }
        if let Some(e) = next_guard.as_mut().and_then(|g| g.as_mut()) {
            if e.tcb.blocked_on == Some(BlockedOn::Endpoint(self_handle)) {
                e.tcb.prev_blocked = prev;
            }
        }
        if *head == Some(idx) {
            *head = next;
        }
        if *tail == Some(idx) {
            *tail = prev;
        }
        entry.tcb.prev_blocked = None;
        entry.tcb.next_blocked = None;
        entry.tcb.blocked_on = None;
        Some(())
    }

    pub fn pop_send(&mut self) -> Option<PoppedPeer> {
        // C2-D5 (feature `pi-inheritance-order`): delivery selection picks
        // the highest-effective live waiter (FIFO tie-break); the queue
        // stays FIFO-linked and removal reuses remove_from_queue.
        // Best-effort (IPC Fase 6): a contended node anywhere in the O(n)
        // scan fails this pop outright — never a silent FIFO degrade.
        #[cfg(feature = "pi-inheritance-order")]
        {
            let idx = Self::select_max_effective(self.send_head, self.self_handle)?;
            let (generation, bound_here) = THREADS[idx]
                .lock()
                .as_ref()
                .map(|entry| (entry.tcb.generation, self.is_bound_here(entry.tcb.blocked_on)))
                .unwrap_or((0, false));
            // a-sch-corr (F-SCH-1-2b): a link not bound to this endpoint
            // refuses delivery — its links are its LIVE links in the
            // foreign queue and are left untouched (any unlink here would
            // truncate that queue). The stale head cursor is not rewound
            // by this selection path; the next selection re-derives it.
            if !bound_here {
                return None;
            }
            // The wait ends at delivery: take the donor edge for release
            // after unlink (same contract as the FIFO pop).
            let donate_peer = THREADS[idx]
                .lock()
                .as_mut()
                .and_then(|entry| entry.tcb.pi_donated_to.take());
            Self::remove_from_queue(self.self_handle, &mut self.send_head, &mut self.send_tail, idx);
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

            let (next, is_dying, generation, bound_here) = if let Some(ref entry) = *THREADS[idx].lock() {
                (
                    entry.tcb.next_blocked,
                    entry.tcb.dying,
                    entry.tcb.generation,
                    self.is_bound_here(entry.tcb.blocked_on),
                )
            } else {
                // fix-w25-ipc-threads (F-IT-4): the head's ThreadEntry
                // is erased -- its `next_blocked` is unreadable, so the
                // old arm guessed the queue empty and orphaned every
                // live node behind it. Reclaim instead: bound-walk
                // `prev_blocked` backward from the tail cursor; the
                // deepest live bound node becomes the new head and the
                // tail cursor keeps naming the live tail. Only when
                // nothing bound is reachable do both cursors die --
                // honest truncation, no orphaning.
                // corr-w25-ipc-doors (F-IT-REV-5): a dead or foreign
                // link no longer stops the walk -- an erased entry's
                // `prev_blocked` is unreadable and a foreign node's is
                // its LIVE link elsewhere (never followed), so the
                // predecessor is re-derived by inversion from the bound
                // members' `next_blocked`. The walk skips every dead
                // link until it reaches the deepest live bound node.
                let mut new_head = None;
                let mut cur = self.send_tail;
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
                self.send_head = new_head;
                if new_head.is_none() {
                    self.send_tail = None;
                }
                continue;
            };

            // C2-D3/D7 (feature `pi-inheritance`): the wait ends at delivery
            // pop — take the donor's recorded edge; the peer-side record is
            // released below, once no THREADS guard is held for `idx`.
            #[cfg(feature = "pi-inheritance")]
            let donate_peer = THREADS[idx]
                .lock()
                .as_mut()
                .and_then(|entry| entry.tcb.pi_donated_to.take());

            // a-sch-corr (F-SCH-1-2b): a stale/relocated link (bound to
            // another object) is refused at delivery — this queue's head
            // cursor is shed past it, but the node's own links are left
            // untouched: they are its LIVE links in the foreign queue,
            // and clearing or splicing them would truncate that queue.
            // The next candidate is foreign-bound as well (a stale node's
            // live links point only into its live list), so the walk
            // runs out of stale fragments in bounded iterations.
            if !bound_here {
                if let Some(next_idx) = next {
                    self.send_head = Some(next_idx);
                } else {
                    self.send_head = None;
                    self.send_tail = None;
                }
                continue;
            }
            if is_dying {
                if let Some(next_idx) = next {
                    if let Some(ref mut entry) = *THREADS[next_idx].lock() {
                        // a-ipc-corr (F-IPC-1-9): same bound gate every
                        // neighbor write carries — a foreign-bound next's
                        // prev_blocked is its LIVE link elsewhere.
                        if self.is_bound_here(entry.tcb.blocked_on) {
                            entry.tcb.prev_blocked = None;
                        }
                    }
                    self.send_head = Some(next_idx);
                } else {
                    self.send_head = None;
                    self.send_tail = None;
                }
                if let Some(ref mut entry) = *THREADS[idx].lock() {
                    entry.tcb.prev_blocked = None;
                    entry.tcb.next_blocked = None;
                    entry.tcb.blocked_on = None;
                }
                #[cfg(feature = "pi-inheritance")]
                if let Some(peer) = donate_peer {
                    crate::sched::scheduler::pi_release_at(idx, peer, 0);
                }
                continue;
            }

            if let Some(next_idx) = next {
                if let Some(ref mut entry) = *THREADS[next_idx].lock() {
                    // a-ipc-corr (F-IPC-1-9): gate the head-advance write
                    // on the neighbor's binding, like the splice sites.
                    if self.is_bound_here(entry.tcb.blocked_on) {
                        entry.tcb.prev_blocked = None;
                    }
                }
                self.send_head = Some(next_idx);
            } else {
                self.send_head = None;
                self.send_tail = None;
            }

            if let Some(ref mut entry) = *THREADS[idx].lock() {
                entry.tcb.prev_blocked = None;
                entry.tcb.next_blocked = None;
                entry.tcb.blocked_on = None;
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
        // T2: a dying thread must never be re-enqueued. Clear its intrusive
        // links and return, treating it as absent. Callers tolerate refusal.
        if !self.prepare_waiter(thread_idx) {
            return;
        }

        // sch-r1-corr (F-SCH-REV-1-1): tail-cursor identity gate — see
        // push_send. Refuse the foreign cursor, scan for the last bound
        // node, never splice a foreign neighbour.
        let anchor = if self.cursor_bound_here(self.recv_tail) {
            self.recv_tail
        } else {
            self.last_bound_from_head(self.recv_head)
        };
        if let Some(tail_idx) = anchor {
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

    /// a-sch-corr (A-SCH-1-3): re-queue a JUST-POPPED peer at the head of
    /// the receive queue — the position a FIFO pop removed it from. A
    /// migrating or failed-delivery receiver keeps its FIFO place instead
    /// of falling behind every later waiter at the tail.
    pub fn push_recv_front(&mut self, thread_idx: usize) {
        if !self.prepare_waiter(thread_idx) {
            return;
        }

        // sch-r1-corr (F-SCH-REV-1-1): head-cursor identity gate — see
        // push_send_front.
        let anchor = if self.cursor_bound_here(self.recv_head) {
            self.recv_head
        } else {
            self.first_bound_from_head(self.recv_head)
        };
        if let Some(head_idx) = anchor {
            if let Some(ref mut entry) = *THREADS[head_idx].lock() {
                entry.tcb.prev_blocked = Some(thread_idx);
            }
            if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
                entry.tcb.prev_blocked = None;
                entry.tcb.next_blocked = Some(head_idx);
            }
            self.recv_head = Some(thread_idx);
        } else {
            if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
                entry.tcb.prev_blocked = None;
                entry.tcb.next_blocked = None;
            }
            self.recv_head = Some(thread_idx);
            self.recv_tail = Some(thread_idx);
        }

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
        // Best-effort (IPC Fase 6): a contended node anywhere in the O(n)
        // scan fails this pop outright — never a silent FIFO degrade.
        #[cfg(feature = "pi-inheritance-order")]
        {
            let idx = Self::select_max_effective(self.recv_head, self.self_handle)?;
            let (generation, bound_here) = THREADS[idx]
                .lock()
                .as_ref()
                .map(|entry| (entry.tcb.generation, self.is_bound_here(entry.tcb.blocked_on)))
                .unwrap_or((0, false));
            // a-sch-corr (F-SCH-1-2b): a link not bound to this endpoint
            // refuses delivery — its links are its LIVE links in the
            // foreign queue and are left untouched (any unlink here would
            // truncate that queue). The stale head cursor is not rewound
            // by this selection path; the next selection re-derives it.
            if !bound_here {
                return None;
            }
            // Defensive: a recv waiter never donates, but a stale edge is
            // released rather than left behind (same as the FIFO pop).
            let donate_peer = THREADS[idx]
                .lock()
                .as_mut()
                .and_then(|entry| entry.tcb.pi_donated_to.take());
            Self::remove_from_queue(self.self_handle, &mut self.recv_head, &mut self.recv_tail, idx);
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

            let (next, is_dying, generation, bound_here) = if let Some(ref entry) = *THREADS[idx].lock() {
                (
                    entry.tcb.next_blocked,
                    entry.tcb.dying,
                    entry.tcb.generation,
                    self.is_bound_here(entry.tcb.blocked_on),
                )
            } else {
                // fix-w25-ipc-threads (F-IT-4): the head's ThreadEntry
                // is erased -- its `next_blocked` is unreadable, so the
                // old arm guessed the queue empty and orphaned every
                // live node behind it. Reclaim instead: bound-walk
                // `prev_blocked` backward from the tail cursor; the
                // deepest live bound node becomes the new head and the
                // tail cursor keeps naming the live tail. Only when
                // nothing bound is reachable do both cursors die --
                // honest truncation, no orphaning.
                // corr-w25-ipc-doors (F-IT-REV-5): a dead or foreign
                // link no longer stops the walk -- an erased entry's
                // `prev_blocked` is unreadable and a foreign node's is
                // its LIVE link elsewhere (never followed), so the
                // predecessor is re-derived by inversion from the bound
                // members' `next_blocked`. The walk skips every dead
                // link until it reaches the deepest live bound node.
                let mut new_head = None;
                let mut cur = self.recv_tail;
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
                self.recv_head = new_head;
                if new_head.is_none() {
                    self.recv_tail = None;
                }
                continue;
            };

            // C2-D7 (feature `pi-inheritance`): defensive take of the popped
            // receiver's recorded donation edge — a recv waiter never
            // donates, but a stale edge is released rather than left behind.
            #[cfg(feature = "pi-inheritance")]
            let donate_peer = THREADS[idx]
                .lock()
                .as_mut()
                .and_then(|entry| entry.tcb.pi_donated_to.take());

            // a-sch-corr (F-SCH-1-2b): stale/relocated link — refused at
            // delivery; shed this queue's head cursor past it but leave
            // the node's own links untouched (they are its LIVE links in
            // the foreign queue; splicing them would truncate that queue).
            if !bound_here {
                if let Some(next_idx) = next {
                    self.recv_head = Some(next_idx);
                } else {
                    self.recv_head = None;
                    self.recv_tail = None;
                }
                continue;
            }
            if is_dying {
                if let Some(next_idx) = next {
                    if let Some(ref mut entry) = *THREADS[next_idx].lock() {
                        // a-ipc-corr (F-IPC-1-9): same bound gate every
                        // neighbor write carries — a foreign-bound next's
                        // prev_blocked is its LIVE link elsewhere.
                        if self.is_bound_here(entry.tcb.blocked_on) {
                            entry.tcb.prev_blocked = None;
                        }
                    }
                    self.recv_head = Some(next_idx);
                } else {
                    self.recv_head = None;
                    self.recv_tail = None;
                }
                if let Some(ref mut entry) = *THREADS[idx].lock() {
                    entry.tcb.prev_blocked = None;
                    entry.tcb.next_blocked = None;
                    entry.tcb.blocked_on = None;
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
                    // a-ipc-corr (F-IPC-1-9): gate the head-advance write
                    // on the neighbor's binding, like the splice sites.
                    if self.is_bound_here(entry.tcb.blocked_on) {
                        entry.tcb.prev_blocked = None;
                    }
                }
                self.recv_head = Some(next_idx);
            } else {
                self.recv_head = None;
                self.recv_tail = None;
            }

            if let Some(ref mut entry) = *THREADS[idx].lock() {
                entry.tcb.prev_blocked = None;
                entry.tcb.next_blocked = None;
                entry.tcb.blocked_on = None;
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

    /// IPC-FASE1 (decision-A rules 1–3): READ-ONLY mirror of the
    /// candidate `pop_recv` would choose next — the first deliverable
    /// receiver — without unlinking, shedding cursors, or touching any
    /// TCB field. A space-level checked op consults the candidate's
    /// declared receive window BEFORE the real pop, inside the same
    /// `CAP_SPACE` hold, so a refused window never moves the receiver.
    /// Under `pi-inheritance-order` the candidate is the ordered pick
    /// via the same abortable `select_recv_ordered` scan -- a contended
    /// node anywhere aborts the consult to `None` even with live
    /// receivers queued, so the window veto silently skips that
    /// attempt (the commit-leg `WindowRefused` recheck backstops the
    /// window rule).
    pub(crate) fn peek_recv_candidate(&self) -> Option<usize> {
        #[cfg(feature = "pi-inheritance-order")]
        {
            let idx = self.select_recv_ordered()?;
            let bound = THREADS[idx]
                .lock()
                .as_ref()
                .map(|entry| self.is_bound_here(entry.tcb.blocked_on))
                .unwrap_or(false);
            return bound.then_some(idx);
        }
        #[cfg(not(feature = "pi-inheritance-order"))]
        {
            let mut cur = self.recv_head;
            for _ in 0..MAX_THREADS {
                let Some(idx) = cur else { break };
                let guard = THREADS[idx].lock();
                match guard.as_ref() {
                    // pop_recv treats a cleared slot as end-of-queue —
                    // the peek reports the same absence.
                    None => return None,
                    Some(entry) => {
                        let next = entry.tcb.next_blocked;
                        if self.is_bound_here(entry.tcb.blocked_on) && !entry.tcb.dying {
                            return Some(idx);
                        }
                        cur = next;
                    }
                }
            }
            None
        }
    }

    /// IPC-FASE1 (decision-A rule 3): READ-ONLY mirror of the candidate
    /// `pop_send` would choose next — the first deliverable sender —
    /// used by a receiver's window-fit loop to skip (and wake with
    /// `SYS_ERR_IPC_NO_RECV_SLOTS`) the senders its declared window
    /// cannot hold before the real receive pops one. Under
    /// `pi-inheritance-order` the candidate is the ordered pick via
    /// the same abortable `select_send_ordered` scan -- a contended
    /// node anywhere aborts the consult to `None` even with live
    /// senders queued.
    pub(crate) fn peek_send_candidate(&self) -> Option<usize> {
        #[cfg(feature = "pi-inheritance-order")]
        {
            let idx = self.select_send_ordered()?;
            let bound = THREADS[idx]
                .lock()
                .as_ref()
                .map(|entry| self.is_bound_here(entry.tcb.blocked_on))
                .unwrap_or(false);
            return bound.then_some(idx);
        }
        #[cfg(not(feature = "pi-inheritance-order"))]
        {
            let mut cur = self.send_head;
            for _ in 0..MAX_THREADS {
                let Some(idx) = cur else { break };
                let guard = THREADS[idx].lock();
                match guard.as_ref() {
                    None => return None,
                    Some(entry) => {
                        let next = entry.tcb.next_blocked;
                        if self.is_bound_here(entry.tcb.blocked_on) && !entry.tcb.dying {
                            return Some(idx);
                        }
                        cur = next;
                    }
                }
            }
            None
        }
    }

    pub fn pop_recv_already_locked(
        &mut self,
        idx: usize,
        entry: &mut ThreadEntry,
    ) -> Option<PoppedPeer> {
        // a-sch-corr (F-SCH-1-2b): the caller-selected candidate must be
        // bound to THIS endpoint — a stale/relocated link refuses
        // delivery, and its links are left untouched (they are its LIVE
        // links in the foreign queue; any unlink would truncate it).
        let bound_here = self.is_bound_here(entry.tcb.blocked_on);
        if !bound_here {
            return None;
        }
        // C2-D5 (feature `pi-inheritance-order`): the caller's ordered
        // selection may be a mid-queue waiter — unlink it from its
        // recorded position instead of assuming it is the head.
        #[cfg(feature = "pi-inheritance-order")]
        if self.recv_head != Some(idx) {
            if entry.tcb.dying {
                Self::unlink_ordered_already_locked(
                    self.self_handle,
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
                self.self_handle,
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
        if entry.tcb.dying {
            if let Some(next_idx) = next {
                let mut next_guard = THREADS[next_idx].try_lock()?;
                if let Some(ref mut next_entry) = *next_guard {
                    // a-ipc-corr (F-IPC-1-9): same bound gate — a
                    // foreign-bound next's prev_blocked is its LIVE
                    // link elsewhere.
                    if self.is_bound_here(next_entry.tcb.blocked_on) {
                        next_entry.tcb.prev_blocked = None;
                    }
                }
                self.recv_head = Some(next_idx);
            } else {
                self.recv_head = None;
                self.recv_tail = None;
            }
            entry.tcb.prev_blocked = None;
            entry.tcb.next_blocked = None;
            entry.tcb.blocked_on = None;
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
                // a-ipc-corr (F-IPC-1-9): gate the head-advance write on
                // the neighbor's binding, like the splice sites.
                if self.is_bound_here(next_entry.tcb.blocked_on) {
                    next_entry.tcb.prev_blocked = None;
                }
            }
            self.recv_head = Some(next_idx);
        } else {
            self.recv_head = None;
            self.recv_tail = None;
        }

        entry.tcb.prev_blocked = None;
        entry.tcb.next_blocked = None;
        entry.tcb.blocked_on = None;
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
        // a-sch-corr (F-SCH-1-2b): the caller-selected candidate must be
        // bound to THIS endpoint — a stale/relocated link refuses
        // delivery, and its links are left untouched (they are its LIVE
        // links in the foreign queue; any unlink would truncate it).
        let bound_here = self.is_bound_here(entry.tcb.blocked_on);
        if !bound_here {
            return None;
        }
        // C2-D5 (feature `pi-inheritance-order`): the caller's ordered
        // selection may be a mid-queue waiter — unlink it from its
        // recorded position instead of assuming it is the head.
        #[cfg(feature = "pi-inheritance-order")]
        if self.send_head != Some(idx) {
            if entry.tcb.dying {
                Self::unlink_ordered_already_locked(
                    self.self_handle,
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
                self.self_handle,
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
        if entry.tcb.dying {
            if let Some(next_idx) = next {
                let mut next_guard = THREADS[next_idx].try_lock()?;
                if let Some(ref mut next_entry) = *next_guard {
                    // a-ipc-corr (F-IPC-1-9): same bound gate — a
                    // foreign-bound next's prev_blocked is its LIVE
                    // link elsewhere.
                    if self.is_bound_here(next_entry.tcb.blocked_on) {
                        next_entry.tcb.prev_blocked = None;
                    }
                }
                self.send_head = Some(next_idx);
            } else {
                self.send_head = None;
                self.send_tail = None;
            }
            entry.tcb.prev_blocked = None;
            entry.tcb.next_blocked = None;
            entry.tcb.blocked_on = None;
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
                // a-ipc-corr (F-IPC-1-9): gate the head-advance write on
                // the neighbor's binding, like the splice sites.
                if self.is_bound_here(next_entry.tcb.blocked_on) {
                    next_entry.tcb.prev_blocked = None;
                }
            }
            self.send_head = Some(next_idx);
        } else {
            self.send_head = None;
            self.send_tail = None;
        }

        entry.tcb.prev_blocked = None;
        entry.tcb.next_blocked = None;
        entry.tcb.blocked_on = None;
        // C2-D3 (feature `pi-inheritance`): the queue edge ends at delivery
        // pop; the caller either re-establishes it as a reply edge (refresh
        // of the same record) or releases it on the recorded peer.
        #[cfg(feature = "pi-inheritance")]
        {
            entry.tcb.pi_donated_to = None;
        }

        Some(PoppedPeer { idx, generation })
    }

    fn remove_from_queue(
        self_handle: ObjectHandle,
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

        // sch-r1-corr (F-SCH-REV-1-1): the second-order neighbour splice
        // consults identity — a neighbour bound to a different object is
        // never written: its `prev`/`next` are its LIVE links in that
        // foreign queue and splicing them would truncate it. The
        // surviving stale `prev`/`next` residue is inert (pops follow
        // `next` from the head only, revalidating binding at each step).
        if let Some(prev_idx) = prev {
            if let Some(ref mut entry) = *THREADS[prev_idx].lock() {
                if entry.tcb.blocked_on == Some(BlockedOn::Endpoint(self_handle)) {
                    entry.tcb.next_blocked = next;
                }
            }
        }
        if let Some(next_idx) = next {
            if let Some(ref mut entry) = *THREADS[next_idx].lock() {
                if entry.tcb.blocked_on == Some(BlockedOn::Endpoint(self_handle)) {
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

    pub fn remove_thread(&mut self, thread_idx: usize) -> bool {
        // a-sch-corr (F-SCH-1-2a): identity match before removal — a purge
        // may only unlink a node whose `blocked_on` names THIS endpoint
        // (same id AND generation). A node bound to a different object is
        // never touched here: splicing a foreign link would truncate the
        // queue's siblings. A node with no recorded binding (never
        // produced post-fix) falls back to the membership walk so a torn
        // legacy state can still be collected.
        {
            let thread = THREADS[thread_idx].lock();
            match thread.as_ref().map(|entry| entry.tcb.blocked_on) {
                // No TCB entry: nothing to unlink.
                None => return false,
                // Bound to a different object (id or generation moved):
                // refuse — never splice a foreign link.
                Some(Some(bound)) if !self.is_bound_here(Some(bound)) => return false,
                // Bound here, or unbound (torn legacy state): the
                // membership walk below decides.
                _ => {}
            }
        }
        let removed_send = Self::remove_from_queue(
            self.self_handle,
            &mut self.send_head,
            &mut self.send_tail,
            thread_idx,
        );
        let removed_recv = Self::remove_from_queue(
            self.self_handle,
            &mut self.recv_head,
            &mut self.recv_tail,
            thread_idx,
        );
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

    /// orch4-smprace: stamp this CPU's CALL fallback slot -- the CALL
    /// door's receiver pop found this endpoint empty (see
    /// `CALL_FALLBACK_EP`).
    pub(crate) fn arm_call_fallback(&self) {
        let cpu = crate::mm::tlb::current_cpu_index();
        if let Some(slot) = CALL_FALLBACK_EP.get(cpu) {
            slot.store(
                call_fallback_key(self.self_handle),
                core::sync::atomic::Ordering::Release,
            );
        }
    }

    /// orch4-smprace: consume this CPU's stamp; true when it names this
    /// endpoint (a NONE-handle endpoint never matches).
    fn take_call_fallback(&self) -> bool {
        let cpu = crate::mm::tlb::current_cpu_index();
        let key = call_fallback_key(self.self_handle);
        key != 0
            && CALL_FALLBACK_EP
                .get(cpu)
                .is_some_and(|slot| slot.swap(0, core::sync::atomic::Ordering::AcqRel) == key)
    }

    pub fn send(&mut self, sender_idx: usize, msg: MessageRegisters, badge: u64) -> SendResult {
        self.last_delivered = None;
        // orch4-smprace: the CALL door's second hold. A receiver that
        // queued since the empty pop is never popped here (the door's
        // fallback cannot deliver to it); nothing is mutated and the
        // dispatch wrapper re-runs the CALL.
        if self.take_call_fallback() && self.peek_recv_candidate().is_some() {
            let cpu = crate::mm::tlb::current_cpu_index();
            if let Some(slot) = CALL_RETRY.get(cpu) {
                slot.store(true, core::sync::atomic::Ordering::Release);
            }
            return SendResult::WouldBlock;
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
                entry.tcb.ipc_message = msg;
                entry.tcb.ipc_badge = badge;
                entry.tcb.state = ThreadState::BlockedOnSend;
            }
            self.push_send(sender_idx);
            SendResult::Blocked
        }
    }

    /// fix-w25-fault-entry (F-FE-1/F-FE-2): the fault-forward door.
    /// Like `send`, but when no receiver is parked the notification
    /// is recorded on `pending_fault` atomically under this same
    /// CAP_SPACE hold instead of queueing the faulting thread as a
    /// sender — no send node is ever created for a fault forward, so
    /// no remote receive can steal one across a dropped hold.
    ///
    /// `sender_idx` is the faulting thread (parked Faulted by the
    /// caller, never unblocked); `badge` carries the fault door's
    /// provenance semantics (0 — `sender_tid` rides the record for
    /// the receiver's log instead).
    pub fn send_fault(
        &mut self,
        sender_idx: usize,
        msg: MessageRegisters,
        badge: u64,
    ) -> SendResult {
        self.last_delivered = None;
        if let Some(receiver) = self.pop_recv() {
            // Receiver is waiting — deliver directly (identical to `send`).
            let mut delivered_msg = msg;
            delivered_msg.badge = badge;
            self.last_delivered = Some(receiver);
            SendResult::Delivered {
                receiver_idx: receiver.idx,
                delivered_msg,
            }
        } else {
            // No receiver — record the notification persistently.
            // One record survives: the fault door is a one-way notify,
            // and a second fault forward for the same endpoint simply
            // refreshes the record (the thread it names is already
            // parked Faulted — the newest notification is the live one).
            // corr-w25-fix-fault-entry-rev (F-FER-6): the overwrite is
            // deliberate and COUNTED -- `PendingFault::record` bumps
            // `overwritten` when a still-unconsumed record is
            // displaced, so a shared handler endpoint's coalescing is
            // observable rather than silent.
            let (generation, sender_tid) = match *THREADS[sender_idx].lock() {
                Some(ref entry) => (entry.tcb.generation, entry.tcb.tid),
                None => (0, 0),
            };
            self.pending_fault.record(FaultNotification {
                sender_idx,
                generation,
                sender_tid,
                message: msg,
            });
            SendResult::FaultRecorded
        }
    }

    /// Receive a message from this endpoint.
    ///
    /// If a sender is already waiting, receive immediately and unblock it.
    /// Otherwise, queue the receiver and block it.
    pub fn receive(&mut self, receiver_idx: usize) -> ReceiveResult {
        self.last_received = None;
        // fix-w25-fault-entry (F-FE-1): a recorded fault notification
        // is consumed before the sender queue — the record is the
        // delivery, the producer is a parked-Faulted thread that is
        // never unblocked or reply-linked.
        if let Some(fault) = self.pending_fault.take() {
            let mut msg = fault.message.clone();
            msg.badge = fault.sender_tid;
            self.last_received = Some(PoppedPeer {
                idx: fault.sender_idx,
                generation: fault.generation,
            });
            return ReceiveResult::FaultNotification {
                sender_idx: fault.sender_idx,
                generation: fault.generation,
                sender_tid: fault.sender_tid,
                message: msg,
            };
        }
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

    /// IPC-FASE2 — `SYS_NBSEND`: deliver-or-refuse send. Identical
    /// consult as `send` (same dead-link splice + peer capture), but
    /// on an empty receive side it writes NOTHING — no TCB state, no
    /// `ipc_message`/`ipc_badge` stamp, no queue node: the caller's
    /// frame alone carries `WouldBlock`.
    pub fn send_nb(
        &mut self,
        _sender_idx: usize,
        msg: MessageRegisters,
        badge: u64,
    ) -> SendResult {
        self.last_delivered = None;
        if let Some(receiver) = self.pop_recv() {
            let mut delivered_msg = msg;
            delivered_msg.badge = badge;
            self.last_delivered = Some(receiver);
            SendResult::Delivered {
                receiver_idx: receiver.idx,
                delivered_msg,
            }
        } else {
            SendResult::WouldBlock
        }
    }

    /// IPC-FASE2 — `SYS_NBRECV`: deliver-or-refuse receive. Identical
    /// consult as `receive` (reads the popped sender's TCB verbatim),
    /// but on an empty send side it writes NOTHING — no
    /// `BlockedOnReceive` mark, no queue node.
    pub fn receive_nb(&mut self, _receiver_idx: usize) -> ReceiveResult {
        self.last_received = None;
        // fix-w25-fault-entry (F-FE-1): the recorded fault
        // notification is consumed before the sender queue — same
        // non-blocking consult as a queued sender.
        if let Some(fault) = self.pending_fault.take() {
            let mut msg = fault.message.clone();
            msg.badge = fault.sender_tid;
            self.last_received = Some(PoppedPeer {
                idx: fault.sender_idx,
                generation: fault.generation,
            });
            return ReceiveResult::FaultNotification {
                sender_idx: fault.sender_idx,
                generation: fault.generation,
                sender_tid: fault.sender_tid,
                message: msg,
            };
        }
        if let Some(sender) = self.pop_send() {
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
            ReceiveResult::WouldBlock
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
    /// IPC-FASE2 — no receiver ready and the caller is a `SYS_NBSEND`
    /// poll: nothing was queued, nothing was written to the caller's
    /// TCB. The dispatch maps this to `SYS_ERR_IPC_WOULD_BLOCK`.
    WouldBlock,
    /// fix-w25-fault-entry (F-FE-1/F-FE-2): the fault-forward door —
    /// no receiver was parked, so the notification was recorded on the
    /// endpoint's `pending_fault` slot instead of queueing a send node.
    /// The faulting thread never enters the queue at all: no insert,
    /// no withdraw, no node a remote receive could pop mid-flight.
    FaultRecorded,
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
    /// IPC-FASE2 — no sender ready and the caller is a `SYS_NBRECV`
    /// poll: nothing was queued, nothing was written to the caller's
    /// TCB. The dispatch maps this to `SYS_ERR_IPC_WOULD_BLOCK`.
    WouldBlock,
    /// fix-w25-fault-entry (F-FE-1): a recorded fault notification was
    /// consumed from `pending_fault`. The producer is a Faulted
    /// thread — never queued, never unblocked, never reply-linked;
    /// the receive leg delivers the message and nothing else.
    FaultNotification {
        sender_idx: usize,
        /// incarnation the record was stamped under — consumers
        /// re-verify before trusting `sender_idx` for anything
        /// beyond diagnostics.
        generation: u64,
        /// the faulting thread's tid (the "badge" the fault door
        /// delivered — provenance for the receiver's log).
        sender_tid: u64,
        message: MessageRegisters,
    },
}
