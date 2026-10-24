//! Scheduler placement invariants shared by scheduler entry points.
//!
//! This module is deliberately allocation- and hardware-free so its boundary
//! checks can be exercised by the host invariant harness.

#![allow(dead_code)] // The full state model is consumed by the isolated host harness.

/// Number of run queues supported by the current scheduler topology.
pub const CORE_QUEUE_COUNT: usize = 4;

/// First dynamically allocatable scheduler slot. Indices `0..4` are the
/// per-CPU idle thread slots: `alloc_slot` never hands them out and they must
/// never move between queues. An idle thread's `switch_ctx` is not a portable
/// frame — on the BSP it is the live continuation of the boot execution
/// context (saved on the physmap-aliased boot stack), so a remote first
/// dispatch of an idle index consumes a frame that belongs to another CPU's
/// bootstrap and can be concurrently re-consumed by the owning core's idle
/// fallback. That is the lane-10 cross-core `switch_to` fault.
pub const FIRST_DYNAMIC_THREAD_INDEX: usize = CORE_QUEUE_COUNT;

/// Whether a thread index is a per-CPU idle-reserved slot (0..4).
#[inline]
pub const fn is_idle_thread_index(thread_idx: usize) -> bool {
    thread_idx < FIRST_DYNAMIC_THREAD_INDEX
}

/// Whether a thread index may legally enter the remote-migration funnel
/// (`begin_remote_migration`): it must be a real dynamically allocated TCB.
/// Idle-reserved indices (0..3) are permanently owned by their CPU and are
/// rejected here and at every caller so no path — affinity, explicit
/// migrate, self-migration, or work stealing — can queue an idle frame on a
/// foreign core.
#[inline]
pub const fn migration_candidate_is_legal(thread_idx: usize) -> bool {
    !is_idle_thread_index(thread_idx)
}

/// Whether a CPU index identifies a scheduler run queue.
#[inline]
pub const fn valid_cpu(cpu: usize) -> bool {
    cpu < CORE_QUEUE_COUNT
}

/// Validate a thread's externally visible placement.
///
/// A thread can be queued, running, or neither, but cannot be simultaneously
/// present on a run queue and executing on a CPU. Both locations must refer to
/// configured scheduler CPUs.
#[inline]
pub const fn placement_is_valid(queued_on: Option<usize>, running_on: Option<usize>) -> bool {
    match (queued_on, running_on) {
        (Some(_), Some(_)) => false,
        (Some(cpu), None) | (None, Some(cpu)) => valid_cpu(cpu),
        (None, None) => true,
    }
}

/// Outcome required when a runnable thread is handed to a remote CPU.
///
/// The scheduler must not make a thread visible on both queues. If the bounded
/// remote mailbox refuses the handoff, the source keeps the only runnable
/// placement and the caller rolls its migration metadata back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteDispatch {
    EnqueueTarget,
    RetainSource,
}

/// Classify a remote runnable-thread handoff without touching hardware.
///
/// This policy is shared by scheduler paths that use the bounded SMP mailbox
/// and is host-testable independently of APIC/IPI delivery.
#[inline]
pub const fn remote_dispatch(
    source_cpu: usize,
    target_cpu: usize,
    mailbox_accepted: bool,
) -> Result<RemoteDispatch, PlacementError> {
    if !valid_cpu(source_cpu) || !valid_cpu(target_cpu) {
        return Err(PlacementError::InvalidCpu);
    }
    if source_cpu == target_cpu {
        return Err(PlacementError::SameCpu);
    }
    if mailbox_accepted {
        Ok(RemoteDispatch::EnqueueTarget)
    } else {
        Ok(RemoteDispatch::RetainSource)
    }
}

/// Authority check for an expired core-local `TimerEvent`.
///
/// `TimerEvent`s carry only `(deadline, thread_idx)` and are deliberately
/// left in the per-core heap after a normal IPC wake — `take_ipc_timeout`
/// clears the TCB's armed deadline, not the heap entry.  The TCB's armed
/// `ipc_deadline` is therefore the authority on whether a popped event
/// still represents the wait it armed: a live wake requires ALL of the
/// following, and every other expired event is a stale leftover that must
/// be dropped without touching the thread:
///
/// * the thread is still IPC-blocked (a delivered, deleted, or re-purposed
///   wait must never be timed out);
/// * the thread is not `dying` — `delete_thread` teardown kills every
///   outstanding wait, so no expired event may manufacture a wake for it;
/// * the armed deadline is nonzero and equals the event's deadline;
/// * the firing CPU is the arming CPU (`armed_cpu`): armed deadlines live
///   in the OWNING core's `local_ticks` domain.  `assigned_cpu` cannot
///   change while a thread is IPC-blocked (remote migration requires
///   `Ready`; the affinity path rejects every blocked state), so it still
///   names the domain the deadline was armed in.  A thread that was woken,
///   migrated, and re-armed a wait on another core leaves a stale event on
///   THIS core whose deadline value could coincidentally equal the new
///   wait's; without the CPU check that event would fire the new wait
///   early, in the wrong tick domain.
///
/// A coincident re-arm to the SAME deadline value on the SAME core fires
/// identically to the fresh event it shadows, so equality plus the core
/// check is a correct authority check.
#[inline]
pub const fn expired_timer_is_live_wake(
    ipc_blocked: bool,
    dying: bool,
    armed_deadline: u64,
    event_deadline: u64,
    armed_cpu: usize,
    firing_cpu: usize,
) -> bool {
    ipc_blocked
        && !dying
        && armed_cpu == firing_cpu
        && armed_deadline != 0
        && armed_deadline == event_deadline
}

/// R3 (L07 SMP flake): tick-domain accounting step for one core.
///
/// `in_flight` is the µs the armed one-shot still had to run at the last
/// accounting point (`CoreQueue::last_programmed_delay`); `remaining` is
/// the hardware read-back now (`Timer::oneshot_remaining_micros`), or
/// `None` when the timer cannot be read. Returns `(credit, new_in_flight)`:
/// the µs to add to `local_ticks` and what stays in flight.
///
/// With read-back, the credit is exactly what the count consumed since
/// the last point — a stale IRQ latched before a re-arm credits only the
/// µs that really passed, never the new full delay (the R3 forward warp
/// that expired 1 s IPC deadlines after a few ms). A read-back above
/// `in_flight` (someone re-armed the hardware without recording it)
/// credits nothing: the tick domain may lag real time, never lead it.
/// Without read-back: legacy whole-delay credit on a tick, nothing on a
/// re-arm.
#[inline]
pub const fn tick_domain_advance(in_flight: u64, remaining: Option<u64>, at_tick: bool) -> (u64, u64) {
    match remaining {
        Some(r) => {
            let r = if r < in_flight { r } else { in_flight };
            (in_flight - r, r)
        }
        None => {
            if at_tick {
                (in_flight, 0)
            } else {
                (0, in_flight)
            }
        }
    }
}

/// LANE-09 (heap-side exhaustion hardening): is a still-QUEUED
/// `TimerEvent` live enough to survive a full-queue purge?
///
/// The per-core `timer_queue` is the scheduler's bounded deadline book
/// (`heapless::BinaryHeap`, `MAX_TIMERS` = `MAX_THREADS` = 256 entries).
/// A normally-woken wait leaves its event in the heap until the expiry
/// scan pops it — `take_ipc_timeout`/wake/teardown clear the TCB's armed
/// `ipc_deadline`, never the heap entry — so under repeated arm→wake
/// cycles the queue fills with stale events while few live waits exist.
/// `arm_ipc_timeout` answers a full queue by purging every event that
/// fails this predicate and retrying the push once.
///
/// The liveness authority is the SAME field the expiry scan consults —
/// the TCB's armed `ipc_deadline` — but the question differs: expiry
/// asks "may this popped event wake the thread NOW" (requires the
/// IPC-blocked states), while purge asks "can this queued event still
/// fire a live wait LATER" — a just-armed thread has not reached
/// `block_current` yet and must keep its event, so the blocked-state
/// term is deliberately absent. Dropped events are exactly the ones the
/// expiry scan would discard untouched: cleared deadline (woken /
/// consumed / `begin_ipc_wait` reset), mismatched value (re-armed wait
/// shadows the old event), `dying`, or an `assigned_cpu` that no longer
/// names this core's tick domain (a woken-then-migrated wait re-armed
/// elsewhere; its matching-value leftover would only be refused at fire
/// time anyway).
///
/// A live event therefore requires ALL of: the armed deadline is nonzero
/// and equals the event's deadline; the thread is not `dying`; and the
/// thread's `assigned_cpu` is still the queue's own core (the event was
/// pushed into `CORE_QUEUES[assigned_cpu]` at arm time and a blocked
/// thread cannot migrate — `assigned_cpu` still names the domain the
/// deadline belongs to).
///
/// Consequence worth pinning: with `MAX_TIMERS >= MAX_THREADS` and at
/// most one armed deadline per thread, a queue of 256 events ALWAYS
/// contains at least one entry this predicate drops (the arming thread
/// itself holds no armed deadline yet), so the post-purge retry in
/// `arm_ipc_timeout` cannot fail in the current model — the residual
/// refusal is kept anyway as the honest typed-refusal path for any
/// future relaxation of that bound.
#[inline]
pub const fn timer_event_is_live_for_purge(
    armed_deadline: u64,
    event_deadline: u64,
    dying: bool,
    assigned_cpu: usize,
    queue_cpu: usize,
) -> bool {
    !dying && assigned_cpu == queue_cpu && armed_deadline != 0 && armed_deadline == event_deadline
}

/// L03-IPC: the dequeue→wake liveness gate — the unblock-side twin of the
/// pop/push `is_live_waiter` discipline.
///
/// A wait-queue pop proved the peer was a live waiter AT unlink time, but
/// the wake that follows runs without the queue lock held: between pop
/// and unblock the slot may have timed out, been purged, died, or been
/// recycled (freed and re-bound to a new thread that can itself be parked
/// in a fresh IPC wait).  An ungated wake then flips a NEW occupant's
/// `BlockedOn*` state to `Ready` while its intrusive links still chain a
/// wait-queue it expects to complete — the stale-wake/stale-link class
/// closed on the enqueue side.
///
/// `expected_generation` is the generation the pop receipt (`PoppedPeer`)
/// pinned.  `Some` refuses any other occupant of the slot; `None` is the
/// authority-wake form for callers holding no receipt (e.g. a supervisor
/// restart), which the gate reduces to the `dying`+state checks alone.
/// The full `Option` is taken rather than a bare `u64` so a missing
/// receipt is an explicit choice at the call site, never a silent gap.
///
/// `blocked_on_ipc` reports the state component separately so the caller
/// can reuse the production `BlockedOnSend | BlockedOnReceive |
/// BlockedOnNotification` wakeable set.  The WAIT-instance residue (a
/// same-generation thread that consumed this delivery and re-blocked) is
/// not expressible here — `unblock_thread_at` composes this predicate
/// with the caller's `confirm` pin under one TCB+queue lock hold.
#[inline]
pub const fn wake_target_is_live(
    blocked_on_ipc: bool,
    dying: bool,
    slot_generation: u64,
    expected_generation: Option<u64>,
) -> bool {
    blocked_on_ipc
        && !dying
        && match expected_generation {
            Some(g) => g == slot_generation,
            None => true,
        }
}

/// L03-IPC (stale-frame drop): the wait-identity check for an endpoint
/// receive-queue waiter.
///
/// A thread only ever enters an endpoint's recv queue inside a receive
/// syscall — `SYS_RECV` or `SYS_REPLY_RECV` — so a genuinely-queued
/// waiter's saved `SyscallFrame` decodes one of those numbers for as long
/// as the wait is live.  Any other `rax` (a `SYS_CALL` reply-wait, a fresh
/// syscall after a stale wake, arbitrary residue) or the absence of a
/// saved frame proves the wait ended on a different edge and the intrusive
/// link is leftover: the pop must DROP the entry, never re-link it.
///
/// Generation alone cannot make this distinction — the per-slot
/// generation only turns over on slot REUSE, so a same-generation thread
/// that timed out, consumed the flag, and re-blocked in a different
/// `BlockedOnReceive` wait passes every slot gate while still being the
/// wrong waiter for this queue.  The requeue sites (`requeue_ipc_receiver`)
/// that trusted the slot gate therefore re-linked residual entries; once
/// such an entry fronted the queue every later `SYS_CALL` re-popped it,
/// refused the delivery, requeued it, and failed — the head-of-line poison
/// lane-07 observed on the registry endpoint.
///
/// Dropping is safe for the popped thread: its real wait carries its own
/// completion edges (reply link, armed deadline, notification word) — the
/// endpoint queue link was never its lifeline.
///
/// `saved_rax` is `None` when the TCB holds no saved frame (only reachable
/// through residual linkage — an in-syscall block always installs one).
/// `sys_recv`/`sys_reply_recv` pass the ABI numbers in so this module
/// stays dependency-free for the host harness.
#[inline]
pub const fn recv_wait_frame_live(
    saved_rax: Option<u64>,
    sys_recv: u64,
    sys_reply_recv: u64,
) -> bool {
    match saved_rax {
        Some(rax) => rax == sys_recv || rax == sys_reply_recv,
        None => false,
    }
}

/// L03-IPC (send-side stale-frame drop): the wait-identity check for an
/// endpoint send-queue waiter — the symmetric twin of
/// `recv_wait_frame_live`.
///
/// A thread only ever enters an endpoint's send queue inside a
/// send-family syscall — `SYS_SEND` or `SYS_CALL` — so a genuinely
/// queued `BlockedOnSend` waiter holds a saved `SyscallFrame` decoding
/// one of those numbers for as long as the wait is live, with ONE ABI
/// exception: the `SYS_SEND` blocked arm pre-writes the default wake
/// result (`rax = 0`, "delivered") over the queued waiter's saved frame
/// before it parks (PLAN-PHASE10 10.2 — a later reply delivery or wake
/// reads what the frame carries).  A queued `SYS_SEND` waiter's `rax`
/// therefore reads `0` in steady state, not `SYS_SEND` — the window
/// where it still reads `SYS_SEND` is the sub-microsecond between the
/// `ep.send` link install and the volatile pre-write.  `SYS_CALL`
/// waiters are unaffected: the call path never pre-writes `rax`, so a
/// queued CALL client keeps `33`.  Live `rax` values are thus
/// `{0, SYS_SEND, SYS_CALL}`.
///
/// Any other `rax` (a receive frame from a re-block on another edge, a
/// stale reply-wait frame, arbitrary residue) or the absence of a saved
/// frame proves the wait ended elsewhere and the intrusive link is
/// leftover: the pop must DROP the entry, never re-link it, never
/// deliver it, and never pair it into a reply wait — the reply-pairing
/// consumers (`is_syscall` → `reply_wait::begin`) must only ever see a
/// live send-family frame.  Accepting `0` weakens the gate only for
/// residue that happens to read exactly `0`; every frame that moved on
/// to a different syscall still fails closed.
///
/// Two waiter classes exist on the send queue and this predicate covers
/// only the `BlockedOnSend` one.  The fault arm's parked `Faulted`
/// sender (handle_user_fault's queued arm) is NOT a syscall wait — its
/// saved frame is pre-fault residue and not authoritative — so callers
/// exempt `Faulted` from this gate while still refusing to reply-pair
/// it (a parked Faulted thread cannot be a CALL client, and a stale
/// `SYS_CALL` frame on one must never re-pair it to a server it never
/// called).  Generation/state cannot make these distinctions — the slot
/// generation only turns over on reuse, and `BlockedOnSend` +
/// `SYS_CALL` is also the exact shape of a queued CALL client — so the
/// frame is the only wait-identity evidence available, the same
/// limitation documented on `recv_wait_frame_live`.
///
/// `saved_rax` is `None` when the TCB holds no saved frame (only
/// reachable through residual linkage — an in-syscall block always
/// installs one).  `sys_send`/`sys_call` pass the ABI numbers in so
/// this module stays dependency-free for the host harness.
#[inline]
pub const fn send_wait_frame_live(
    saved_rax: Option<u64>,
    sys_send: u64,
    sys_call: u64,
) -> bool {
    match saved_rax {
        Some(rax) => rax == sys_send || rax == sys_call || rax == 0,
        None => false,
    }
}

/// Errors returned by the hardware-independent run-queue placement model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementError {
    InvalidCpu,
    SameCpu,
    AlreadyQueued,
    AlreadyRunning,
    NotQueued,
    NotRunning,
    Blocked,
    NotBlocked,
    Destroyed,
}

/// Minimal state machine for one thread's scheduler placement.
///
/// This is intentionally independent of locks and CPU registers. Scheduler
/// entry points use the same CPU-boundary policy, while this state machine is
/// host-tested for forbidden queue/running/block/destroy transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThreadPlacement {
    queued_on: Option<usize>,
    running_on: Option<usize>,
    blocked: bool,
    destroyed: bool,
}

impl ThreadPlacement {
    pub const fn new() -> Self {
        Self {
            queued_on: None,
            running_on: None,
            blocked: false,
            destroyed: false,
        }
    }

    pub const fn queued_on(&self) -> Option<usize> {
        self.queued_on
    }

    pub const fn running_on(&self) -> Option<usize> {
        self.running_on
    }

    pub const fn is_valid(&self) -> bool {
        placement_is_valid(self.queued_on, self.running_on)
            && (!self.blocked || (self.queued_on.is_none() && self.running_on.is_none()))
            && (!self.destroyed
                || (self.queued_on.is_none() && self.running_on.is_none() && !self.blocked))
    }

    pub fn enqueue(&mut self, cpu: usize) -> Result<(), PlacementError> {
        if !valid_cpu(cpu) {
            return Err(PlacementError::InvalidCpu);
        }
        if self.destroyed {
            return Err(PlacementError::Destroyed);
        }
        if self.blocked {
            return Err(PlacementError::Blocked);
        }
        if self.running_on.is_some() {
            return Err(PlacementError::AlreadyRunning);
        }
        if self.queued_on.is_some() {
            return Err(PlacementError::AlreadyQueued);
        }
        self.queued_on = Some(cpu);
        Ok(())
    }

    pub fn begin_running(&mut self, cpu: usize) -> Result<(), PlacementError> {
        if !valid_cpu(cpu) {
            return Err(PlacementError::InvalidCpu);
        }
        if self.destroyed {
            return Err(PlacementError::Destroyed);
        }
        if self.queued_on != Some(cpu) {
            return Err(PlacementError::NotQueued);
        }
        self.queued_on = None;
        self.running_on = Some(cpu);
        Ok(())
    }

    pub fn stop_running(&mut self) -> Result<(), PlacementError> {
        if self.running_on.is_none() {
            return Err(PlacementError::NotRunning);
        }
        self.running_on = None;
        Ok(())
    }

    pub fn block(&mut self) -> Result<(), PlacementError> {
        if self.destroyed {
            return Err(PlacementError::Destroyed);
        }
        if self.queued_on.is_some() || self.running_on.is_some() {
            return Err(PlacementError::AlreadyQueued);
        }
        self.blocked = true;
        Ok(())
    }

    pub fn wake(&mut self) -> Result<(), PlacementError> {
        if self.destroyed {
            return Err(PlacementError::Destroyed);
        }
        if !self.blocked {
            return Err(PlacementError::NotBlocked);
        }
        self.blocked = false;
        Ok(())
    }

    pub fn migrate_queued(&mut self, target_cpu: usize) -> Result<(), PlacementError> {
        if !valid_cpu(target_cpu) {
            return Err(PlacementError::InvalidCpu);
        }
        if self.queued_on.is_none() {
            return Err(PlacementError::NotQueued);
        }
        self.queued_on = Some(target_cpu);
        Ok(())
    }

    pub fn destroy(&mut self) {
        self.queued_on = None;
        self.running_on = None;
        self.blocked = false;
        self.destroyed = true;
    }
}

/// Ownership states used to reason about a single legitimate TCB while it is
/// woken or handed between scheduler CPUs. This model is intentionally
/// allocation- and hardware-free; the runtime scheduler remains the authority
/// for actual TCB and run-queue mutation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmpOwnershipState {
    Created,
    Runnable(usize),
    Running(usize),
    Blocked,
    MigrationRequested { source: usize, destination: usize },
    InTransit { source: usize, destination: usize },
    QueuedAtDestination(usize),
    Destroyed,
}

/// Identifies one delivery attempt without exposing mailbox internals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MigrationMessage {
    pub message_id: u64,
    pub tcb_id: usize,
    pub source_cpu: usize,
    pub destination_cpu: usize,
    pub sequence: u64,
    pub checksum: u64,
}

impl MigrationMessage {
    pub const fn new(
        message_id: u64,
        tcb_id: usize,
        source_cpu: usize,
        destination_cpu: usize,
    ) -> Self {
        let sequence = message_id;
        let checksum = message_id
            ^ (tcb_id as u64).wrapping_mul(0x9e37_79b9)
            ^ ((source_cpu as u64) << 16)
            ^ ((destination_cpu as u64) << 32)
            ^ sequence.rotate_left(17);
        Self {
            message_id,
            tcb_id,
            source_cpu,
            destination_cpu,
            sequence,
            checksum,
        }
    }

    pub const fn for_tcb(
        tcb_id: usize,
        source_cpu: usize,
        destination_cpu: usize,
        local_sequence: u64,
    ) -> Self {
        Self::new(
            ((tcb_id as u64) << 32) | local_sequence,
            tcb_id,
            source_cpu,
            destination_cpu,
        )
    }

    pub const fn checksum_is_valid(self) -> bool {
        self.checksum
            == self.message_id
                ^ (self.tcb_id as u64).wrapping_mul(0x9e37_79b9)
                ^ ((self.source_cpu as u64) << 16)
                ^ ((self.destination_cpu as u64) << 32)
                ^ self.sequence.rotate_left(17)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmpOwnershipError {
    InvalidCpu,
    SameCpu,
    InvalidState,
    DuplicateWake,
    AlreadyMigrating,
    StaleMessage,
    DuplicateMessage,
    Destroyed,
}

/// Deterministic ownership and delivery model for R0.1C.2 regressions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpOwnershipModel {
    tcb_id: usize,
    state: SmpOwnershipState,
    next_message_id: u64,
    pending_message: Option<MigrationMessage>,
    last_wake_event: Option<u64>,
    accepted_wakeups: u64,
    rejected_wakeups: u64,
}

impl SmpOwnershipModel {
    pub const fn new(tcb_id: usize) -> Self {
        Self {
            tcb_id,
            state: SmpOwnershipState::Created,
            next_message_id: 1,
            pending_message: None,
            last_wake_event: None,
            accepted_wakeups: 0,
            rejected_wakeups: 0,
        }
    }

    pub const fn state(&self) -> SmpOwnershipState {
        self.state
    }

    pub const fn accepted_wakeups(&self) -> u64 {
        self.accepted_wakeups
    }

    pub const fn rejected_wakeups(&self) -> u64 {
        self.rejected_wakeups
    }

    pub const fn is_valid(&self) -> bool {
        match self.state {
            SmpOwnershipState::Created
            | SmpOwnershipState::Blocked
            | SmpOwnershipState::Destroyed => self.pending_message.is_none(),
            SmpOwnershipState::Runnable(cpu)
            | SmpOwnershipState::Running(cpu)
            | SmpOwnershipState::QueuedAtDestination(cpu) => {
                valid_cpu(cpu) && self.pending_message.is_none()
            }
            SmpOwnershipState::MigrationRequested {
                source,
                destination,
            }
            | SmpOwnershipState::InTransit {
                source,
                destination,
            } => {
                valid_cpu(source)
                    && valid_cpu(destination)
                    && source != destination
                    && self.pending_message.is_some()
            }
        }
    }

    pub fn make_runnable(&mut self, cpu: usize) -> Result<(), SmpOwnershipError> {
        if !valid_cpu(cpu) {
            return Err(SmpOwnershipError::InvalidCpu);
        }
        match self.state {
            SmpOwnershipState::Created | SmpOwnershipState::QueuedAtDestination(_) => {
                self.state = SmpOwnershipState::Runnable(cpu);
                Ok(())
            }
            SmpOwnershipState::Destroyed => Err(SmpOwnershipError::Destroyed),
            _ => Err(SmpOwnershipError::InvalidState),
        }
    }

    pub fn begin_running(&mut self, cpu: usize) -> Result<(), SmpOwnershipError> {
        if self.state != SmpOwnershipState::Runnable(cpu) {
            return Err(if self.state == SmpOwnershipState::Destroyed {
                SmpOwnershipError::Destroyed
            } else {
                SmpOwnershipError::InvalidState
            });
        }
        self.state = SmpOwnershipState::Running(cpu);
        Ok(())
    }

    /// Model the scheduler handoff used by a self-requested migration.  The
    /// TCB becomes runnable on its source before any remote message exists.
    pub fn yield_running(&mut self) -> Result<(), SmpOwnershipError> {
        let SmpOwnershipState::Running(cpu) = self.state else {
            return Err(if self.state == SmpOwnershipState::Destroyed {
                SmpOwnershipError::Destroyed
            } else {
                SmpOwnershipError::InvalidState
            });
        };
        self.state = SmpOwnershipState::Runnable(cpu);
        Ok(())
    }

    pub fn block_running(&mut self) -> Result<(), SmpOwnershipError> {
        if !matches!(self.state, SmpOwnershipState::Running(_)) {
            return Err(SmpOwnershipError::InvalidState);
        }
        self.state = SmpOwnershipState::Blocked;
        Ok(())
    }

    pub fn wake(&mut self, event_id: u64, cpu: usize) -> Result<(), SmpOwnershipError> {
        if !valid_cpu(cpu) {
            return Err(SmpOwnershipError::InvalidCpu);
        }
        if self.state == SmpOwnershipState::Destroyed {
            return Err(SmpOwnershipError::Destroyed);
        }
        if self.last_wake_event == Some(event_id) {
            self.rejected_wakeups += 1;
            return Err(SmpOwnershipError::DuplicateWake);
        }
        if self.state != SmpOwnershipState::Blocked {
            self.rejected_wakeups += 1;
            return Err(SmpOwnershipError::InvalidState);
        }
        self.last_wake_event = Some(event_id);
        self.accepted_wakeups += 1;
        self.state = SmpOwnershipState::Runnable(cpu);
        Ok(())
    }

    pub fn request_migration(&mut self, destination: usize) -> Result<(), SmpOwnershipError> {
        if !valid_cpu(destination) {
            return Err(SmpOwnershipError::InvalidCpu);
        }
        // Idle-reserved TCB indices can never be migration candidates; the
        // production `begin_remote_migration` enforces the same check.
        if !migration_candidate_is_legal(self.tcb_id) {
            return Err(SmpOwnershipError::InvalidState);
        }
        let SmpOwnershipState::Runnable(source) = self.state else {
            return Err(match self.state {
                SmpOwnershipState::Destroyed => SmpOwnershipError::Destroyed,
                SmpOwnershipState::MigrationRequested { .. }
                | SmpOwnershipState::InTransit { .. } => SmpOwnershipError::AlreadyMigrating,
                _ => SmpOwnershipError::InvalidState,
            });
        };
        if source == destination {
            return Err(SmpOwnershipError::SameCpu);
        }
        let message_id = ((self.tcb_id as u64) << 32) | self.next_message_id;
        let message = MigrationMessage::new(message_id, self.tcb_id, source, destination);
        self.next_message_id += 1;
        self.pending_message = Some(message);
        self.state = SmpOwnershipState::MigrationRequested {
            source,
            destination,
        };
        Ok(())
    }

    pub fn begin_transit(&mut self) -> Result<MigrationMessage, SmpOwnershipError> {
        let SmpOwnershipState::MigrationRequested {
            source,
            destination,
        } = self.state
        else {
            return Err(SmpOwnershipError::InvalidState);
        };
        self.state = SmpOwnershipState::InTransit {
            source,
            destination,
        };
        self.pending_message.ok_or(SmpOwnershipError::InvalidState)
    }

    pub fn receive_message(&mut self, message: MigrationMessage) -> Result<(), SmpOwnershipError> {
        let SmpOwnershipState::InTransit {
            source,
            destination,
        } = self.state
        else {
            return Err(if self.state == SmpOwnershipState::Destroyed {
                SmpOwnershipError::StaleMessage
            } else {
                SmpOwnershipError::DuplicateMessage
            });
        };
        if self.pending_message != Some(message)
            || !message.checksum_is_valid()
            || message.tcb_id != self.tcb_id
            || message.source_cpu != source
            || message.destination_cpu != destination
        {
            return Err(SmpOwnershipError::StaleMessage);
        }
        self.pending_message = None;
        self.state = SmpOwnershipState::QueuedAtDestination(destination);
        Ok(())
    }

    pub fn rollback_to_source(&mut self) -> Result<(), SmpOwnershipError> {
        let (source, _) = match self.state {
            SmpOwnershipState::MigrationRequested {
                source,
                destination,
            }
            | SmpOwnershipState::InTransit {
                source,
                destination,
            } => (source, destination),
            _ => return Err(SmpOwnershipError::InvalidState),
        };
        self.pending_message = None;
        self.state = SmpOwnershipState::Runnable(source);
        Ok(())
    }

    pub fn destroy(&mut self) {
        self.pending_message = None;
        self.state = SmpOwnershipState::Destroyed;
    }
}
