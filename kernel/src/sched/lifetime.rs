//! Thread lifetime and context-switch handoff state machine.
//!
//! AUD-055: a thread must not become runnable (and must not be deletable)
//! until the architectural switch has saved its context. The outgoing thread
//! therefore stays in `SwitchingOut` with `active_on_cpu` still naming its
//! source CPU; only the *next* thread's context publishes completion through
//! the acknowledged switch record.
//!
//! This module is hardware-free so the host harness exercises the same policy
//! the runtime scheduler uses.

#![allow(dead_code)]

/// Thread states. `SwitchingOut` is the quiescence fence between execution and
/// any of Ready/Blocked/Suspended/Inactive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ThreadState {
    /// Thread has not been started yet.
    Inactive = 0,
    /// Thread is ready to run (in the ready queue).
    Ready = 1,
    /// Thread is currently executing on a CPU.
    Running = 2,
    /// Thread is blocked on a send.
    BlockedOnSend = 3,
    /// Thread is blocked waiting for a message.
    BlockedOnReceive = 4,
    /// Thread is blocked on a notification wait.
    BlockedOnNotification = 5,
    /// Thread has been suspended.
    Suspended = 6,
    /// Thread has faulted and is waiting for a handler to resume it.
    Faulted = 7,
    /// Thread is blocked on an exception (like page fault) waiting for user VM pager.
    BlockedOnException = 8,
    /// The context switch away from this thread has not completed yet. The
    /// slot, stack and saved context are still owned by the outgoing CPU.
    SwitchingOut = 9,
}

impl ThreadState {
    pub const fn is_blocked(self) -> bool {
        matches!(
            self,
            Self::BlockedOnSend
                | Self::BlockedOnReceive
                | Self::BlockedOnNotification
                | Self::Faulted
                | Self::BlockedOnException
        )
    }

    /// A state in which another CPU must not run, delete or migrate the TCB.
    pub const fn is_active(self) -> bool {
        matches!(self, Self::Running | Self::SwitchingOut)
    }

    /// States from which an asynchronous wake may transition to Ready.
    pub const fn accepts_wake(self) -> bool {
        self.is_blocked()
    }
}

impl core::fmt::Display for ThreadState {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Inactive => write!(f, "Inactive"),
            Self::Ready => write!(f, "Ready"),
            Self::Running => write!(f, "Running"),
            Self::BlockedOnSend => write!(f, "BlockedOnSend"),
            Self::BlockedOnReceive => write!(f, "BlockedOnReceive"),
            Self::BlockedOnNotification => write!(f, "BlockedOnNotify"),
            Self::Suspended => write!(f, "Suspended"),
            Self::Faulted => write!(f, "Faulted"),
            Self::BlockedOnException => write!(f, "BlockedOnException"),
            Self::SwitchingOut => write!(f, "SwitchingOut"),
        }
    }
}

/// Stable identity of one TCB occupant. `(index, generation)` is the ABA
/// barrier: a queued/timer/reply reference that survives slot reuse no longer
/// matches the new occupant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TcbIdentity {
    pub index: usize,
    pub generation: u64,
}

impl TcbIdentity {
    pub const fn new(index: usize, generation: u64) -> Self {
        Self { index, generation }
    }

    #[inline]
    pub const fn matches(&self, index: usize, generation: u64) -> bool {
        self.index == index && self.generation == generation
    }
}

/// Post-switch destination decided before the switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchTarget {
    /// Preemption/yield without a block.
    Ready,
    /// The caller is parking in a wait state.
    Blocked(ThreadState),
    /// Suspended by another CPU.
    Suspended,
    /// Permanent process/thread exit.
    Inactive,
}

impl SwitchTarget {
    pub const fn state(self) -> ThreadState {
        match self {
            Self::Ready => ThreadState::Ready,
            Self::Blocked(state) => state,
            Self::Suspended => ThreadState::Suspended,
            Self::Inactive => ThreadState::Inactive,
        }
    }

    pub const fn accepts_wake(self) -> bool {
        matches!(self, Self::Blocked(state) if state.accepts_wake())
    }
}

/// Completion record for one outgoing context. `epoch` makes a late completion
/// from a previous switch unable to publish a newer handoff.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwitchOut {
    pub target: SwitchTarget,
    pub wake_pending: bool,
    pub epoch: u64,
    pub source_cpu: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleError {
    SlotFree,
    StaleGeneration,
    WrongCpu,
    NotRunning,
    NotReady,
    AlreadySwitching,
    InvalidTarget,
    DeleteBusy,
    UsersActive,
    DuplicateWake,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeDisposition {
    /// The thread was blocked and becomes Ready in this transition.
    Woke,
    /// The thread is still switching out; the completion hook must publish Ready.
    Deferred,
    /// The event raced with an already-committed outcome.
    Duplicate,
    /// The target cannot accept this event (wrong state/identity).
    Rejected,
}

/// Linearization: Running -> SwitchingOut. Called under the TCB lock before
/// removing the thread from any run queue; the thread is deliberately not
/// enqueued here. `active_on_cpu` remains `Some(cpu)` until completion.
pub fn begin_switch_out(
    state: ThreadState,
    active_on_cpu: Option<u8>,
    cpu: u8,
    target: SwitchTarget,
    epoch: u64,
) -> Result<SwitchOut, LifecycleError> {
    // The IPC queue primitives publish the wait state before block_current is
    // reached. That is legal only while the TCB still names this CPU as its
    // active execution context; the fence is installed before any switch.
    if state != ThreadState::Running && state != target.state() {
        return Err(LifecycleError::NotRunning);
    }
    if active_on_cpu != Some(cpu) {
        return Err(LifecycleError::WrongCpu);
    }
    if target.state().is_active() {
        return Err(LifecycleError::InvalidTarget);
    }
    Ok(SwitchOut {
        target,
        wake_pending: false,
        epoch,
        source_cpu: cpu,
    })
}

/// Linearization: a wake/timeout/cancel observed while `SwitchingOut`.
/// Returns false for targets that can never be woken (Inactive/Suspended).
pub fn note_pending_wake(switch: &mut SwitchOut) -> bool {
    if !switch.target.accepts_wake() {
        return false;
    }
    switch.wake_pending = true;
    true
}

/// Linearization: the outgoing context is saved. This runs in the *incoming*
/// context, with no scheduler lock held. The returned state is the only state
/// the outgoing TCB may publish after the switch.
pub fn complete_switch_out(switch: SwitchOut) -> ThreadState {
    if switch.wake_pending && switch.target.accepts_wake() {
        ThreadState::Ready
    } else {
        switch.target.state()
    }
}

/// Linearization: Ready -> Running on a CPU. The caller must hold the TCB lock
/// and have removed the thread from the source queue (or be the single
/// destination consumer of a mailbox message).
pub fn claim_ready(
    state: ThreadState,
    active_on_cpu: Option<u8>,
    assigned_cpu: u8,
    cpu: u8,
    is_migrating: bool,
    dying: bool,
) -> Result<(), LifecycleError> {
    if dying {
        return Err(LifecycleError::DeleteBusy);
    }
    if state != ThreadState::Ready {
        return Err(match state {
            ThreadState::SwitchingOut => LifecycleError::AlreadySwitching,
            _ => LifecycleError::NotReady,
        });
    }
    if is_migrating {
        return Err(LifecycleError::NotReady);
    }
    if active_on_cpu.is_some() || assigned_cpu != cpu {
        return Err(LifecycleError::WrongCpu);
    }
    Ok(())
}

/// Linearization: a blocked TCB is handed the CPU directly (fastpath IPC).
/// The peer was already removed from its endpoint queue under CAP_SPACE; it
/// must be quiescent (`active_on_cpu == None`) and owned by `cpu`.
pub fn claim_blocked_handoff(
    state: ThreadState,
    active_on_cpu: Option<u8>,
    assigned_cpu: u8,
    cpu: u8,
    is_migrating: bool,
    dying: bool,
) -> Result<(), LifecycleError> {
    if dying || is_migrating || !state.accepts_wake() {
        return Err(LifecycleError::NotReady);
    }
    if active_on_cpu.is_some() || assigned_cpu != cpu {
        return Err(LifecycleError::WrongCpu);
    }
    Ok(())
}

/// Whether teardown may proceed past the state check. The caller still has to
/// publish Inactive under the same TCB lock so a concurrent claim cannot win.
pub fn delete_admissible(
    state: ThreadState,
    active_on_cpu: Option<u8>,
    users: u32,
    dying: bool,
) -> Result<(), LifecycleError> {
    if state.is_active() || active_on_cpu.is_some() {
        return Err(LifecycleError::DeleteBusy);
    }
    if users != 0 {
        return Err(LifecycleError::UsersActive);
    }
    if dying {
        // A retry after a refused erase is allowed; state is already Inactive.
        return Ok(());
    }
    Ok(())
}

/// Identity barrier for queued/timer/reply references.
#[inline]
pub const fn identity_is_current(
    expected: TcbIdentity,
    present: bool,
    index: usize,
    generation: u64,
    dying: bool,
) -> bool {
    present && !dying && expected.matches(index, generation)
}

/// Deterministic host model of one TCB's lifetime. It is deliberately
/// independent of locks: every operation is a linearization point the host
/// harness can interleave explicitly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LifecycleModel {
    pub identity: TcbIdentity,
    pub state: ThreadState,
    pub active_on_cpu: Option<u8>,
    pub assigned_cpu: u8,
    pub switch_out: Option<SwitchOut>,
    pub dying: bool,
    pub users: u32,
    pub live: bool,
    pub context_saved: bool,
    pub next_epoch: u64,
    pub deletion_linearized: bool,
    pub reused_generation: u64,
    pub deferred_wake: bool,
}

impl LifecycleModel {
    pub const fn new(index: usize, generation: u64, cpu: u8) -> Self {
        Self {
            identity: TcbIdentity::new(index, generation),
            state: ThreadState::Inactive,
            active_on_cpu: None,
            assigned_cpu: cpu,
            switch_out: None,
            dying: false,
            users: 0,
            live: true,
            context_saved: true,
            next_epoch: 1,
            deletion_linearized: false,
            reused_generation: generation,
            deferred_wake: false,
        }
    }

    pub const fn ready(index: usize, generation: u64, cpu: u8) -> Self {
        let mut model = Self::new(index, generation, cpu);
        model.state = ThreadState::Ready;
        model
    }

    pub const fn current_identity(&self) -> TcbIdentity {
        TcbIdentity::new(self.identity.index, self.reused_generation)
    }

    pub fn claim(&mut self, cpu: u8) -> Result<(), LifecycleError> {
        if !self.live {
            return Err(LifecycleError::SlotFree);
        }
        claim_ready(
            self.state,
            self.active_on_cpu,
            self.assigned_cpu,
            cpu,
            false,
            self.dying,
        )?;
        self.state = ThreadState::Running;
        self.active_on_cpu = Some(cpu);
        self.assigned_cpu = cpu;
        self.context_saved = false;
        Ok(())
    }

    fn begin(&mut self, cpu: u8, target: SwitchTarget) -> Result<u64, LifecycleError> {
        if !self.live {
            return Err(LifecycleError::SlotFree);
        }
        let epoch = self.next_epoch;
        let mut switch = begin_switch_out(self.state, self.active_on_cpu, cpu, target, epoch)?;
        if self.deferred_wake && switch.target.accepts_wake() {
            switch.wake_pending = true;
            self.deferred_wake = false;
        }
        self.next_epoch = self.next_epoch.wrapping_add(1).max(1);
        self.switch_out = Some(switch);
        self.state = ThreadState::SwitchingOut;
        Ok(epoch)
    }

    pub fn begin_preempt(&mut self, cpu: u8) -> Result<u64, LifecycleError> {
        self.begin(cpu, SwitchTarget::Ready)
    }

    pub fn begin_block(&mut self, cpu: u8, state: ThreadState) -> Result<u64, LifecycleError> {
        if !state.accepts_wake() {
            return Err(LifecycleError::InvalidTarget);
        }
        self.begin(cpu, SwitchTarget::Blocked(state))
    }

    pub fn begin_suspend(&mut self, cpu: u8) -> Result<u64, LifecycleError> {
        self.begin(cpu, SwitchTarget::Suspended)
    }

    pub fn begin_exit(&mut self, cpu: u8) -> Result<u64, LifecycleError> {
        self.begin(cpu, SwitchTarget::Inactive)
    }

    /// Publishes the saved-context completion. Must only be called once per
    /// switch; the identity and epoch checks make a completion recorded for a
    /// previous occupant (or a duplicate) a no-op.
    pub fn complete(
        &mut self,
        identity: TcbIdentity,
        epoch: u64,
    ) -> Result<ThreadState, LifecycleError> {
        if !self.live {
            return Err(LifecycleError::SlotFree);
        }
        if !identity.matches(self.identity.index, self.reused_generation) {
            return Err(LifecycleError::StaleGeneration);
        }
        let Some(switch) = self.switch_out else {
            return Err(LifecycleError::NotRunning);
        };
        if switch.epoch != epoch {
            return Err(LifecycleError::AlreadySwitching);
        }
        self.switch_out = None;
        self.context_saved = true;
        self.active_on_cpu = None;
        self.state = complete_switch_out(switch);
        Ok(self.state)
    }

    /// A wake/timeout delivered under the TCB lock.
    pub fn wake(&mut self) -> WakeDisposition {
        if !self.live || self.dying {
            return WakeDisposition::Rejected;
        }
        if self.state.accepts_wake() {
            if self.active_on_cpu.is_some() {
                // Early blocked publication before the switch fence.
                if self.deferred_wake {
                    return WakeDisposition::Duplicate;
                }
                self.deferred_wake = true;
                return WakeDisposition::Deferred;
            }
            self.state = ThreadState::Ready;
            WakeDisposition::Woke
        } else if self.state == ThreadState::SwitchingOut {
            match self.switch_out.as_mut() {
                Some(switch) => {
                    if switch.wake_pending {
                        WakeDisposition::Duplicate
                    } else if note_pending_wake(switch) {
                        WakeDisposition::Deferred
                    } else {
                        WakeDisposition::Rejected
                    }
                }
                None => WakeDisposition::Rejected,
            }
        } else if self.state == ThreadState::Ready || self.state == ThreadState::Running {
            WakeDisposition::Duplicate
        } else {
            WakeDisposition::Rejected
        }
    }

    /// Model deletion admission and the Inactive publication under one step.
    pub fn begin_delete(&mut self) -> Result<(), LifecycleError> {
        if !self.live {
            return Err(LifecycleError::SlotFree);
        }
        delete_admissible(self.state, self.active_on_cpu, self.users, self.dying)?;
        self.dying = true;
        self.deletion_linearized = true;
        // A Ready/Blocked thread is made non-claimable before queue removal.
        if !self.state.is_active() {
            self.state = ThreadState::Inactive;
        }
        Ok(())
    }

    pub fn erase(&mut self) -> Result<TcbIdentity, LifecycleError> {
        if !self.live {
            return Err(LifecycleError::SlotFree);
        }
        if !self.dying || self.state.is_active() || self.active_on_cpu.is_some() {
            return Err(LifecycleError::DeleteBusy);
        }
        if self.users != 0 {
            return Err(LifecycleError::UsersActive);
        }
        let identity = TcbIdentity::new(self.identity.index, self.reused_generation);
        self.live = false;
        Ok(identity)
    }

    pub fn reuse(&mut self, generation: u64) -> TcbIdentity {
        self.reused_generation = generation;
        self.identity.generation = generation;
        self.state = ThreadState::Inactive;
        self.active_on_cpu = None;
        self.switch_out = None;
        self.dying = false;
        self.users = 0;
        self.live = true;
        self.context_saved = true;
        self.deletion_linearized = false;
        self.deferred_wake = false;
        self.current_identity()
    }

    pub fn acquire_user(&mut self) -> Result<(), LifecycleError> {
        if !self.live || self.dying || self.state.is_active() {
            return Err(LifecycleError::DeleteBusy);
        }
        self.users = self.users.saturating_add(1);
        Ok(())
    }

    pub fn release_user(&mut self) {
        self.users = self.users.saturating_sub(1);
    }

    /// A late context write is legal only while the same occupant is still
    /// SwitchingOut or was completed. This is the exact AUD-055 assertion.
    pub fn late_context_write_is_contained(&self) -> bool {
        self.live && (self.state == ThreadState::SwitchingOut || self.context_saved)
    }
}

// ── Exit-notification channel: death notice + status word (Lane 3, Wave 2) ──
//
// Minimal host-testable transition model for the missing half of process
// exit: today `SYS_PROCESS_EXIT` plus the pending-exit claim flow tear the
// process down, but no waiter can learn of the death or read a status word.
// This model is the transition contract the future kernel wiring follows:
//
// * `record_exit` — the terminal transition publishes `(deceased, status)`.
//   First-terminal-wins: a second record for the same incarnation is
//   refused, never overwritten (ADR-0013 ordering on `origin/alpha/l3-proc`).
// * `register_waiter` — a waiter parks on the deceased through the existing
//   TCB-cap/reply-target machinery: the waiter is named by `TcbIdentity`
//   (index + generation, the same ABA barrier `take_reply_target` enforces),
//   so a recycled slot can never steal another incarnation's death notice.
// * `Delivered(waiter)` — the death-notice handoff: the kernel wakes exactly
//   this waiter (the reply-target wake) and the record becomes `Notified`.
// * `claim_status` — reap-once status read (ADR-0013 take semantics): the
//   matching waiter consumes the word exactly once; every later claim is
//   refused (`AlreadyClaimed`).
//
// Both arrival orders linearize to `Notified`: register-before-exit parks
// (`AwaitingExit`) and the exit delivers; exit-before-register stages the
// death (`Unclaimed`) and the late registration delivers immediately. A full
// table refuses fail-closed (`TableFull`, mirroring `record_pending_exit`);
// the waiter retries, exactly like the reaper's claim retry.
//
// Re-wait (Lane 3, Wave 6): a waiter stolen away by a racing IPC wake
// (parked, woken by a message, claim refused) re-registers on the SAME
// deceased — idempotent re-park while `AwaitingExit`, idempotent
// re-delivery while `Notified`. A different waiter is still refused, so the
// rendezvous keeps exactly one waiter; first-terminal-wins, reap-once and
// the generation barrier are untouched (see `register_waiter`).
//
// Hardware-free on purpose: the host harness (`r01a-host`) exercises these
// transitions directly. NO ABI change here: the kernel door that would drive
// this model is architect-gated (see the Wave-2 report for the exact delta).

/// Bound discipline shared with the pending-exit claim flow
/// (`PENDING_EXIT_VSPACES`): a rendezvous table, not a census.
pub const EXIT_NOTICE_SLOTS: usize = 8;

/// Status-word classes, reused from the ADR-0013 encoding
/// (`class << 32 | code`): 1 = orderly exit, 2 = killed, 3 = faulted.
pub const EXIT_CLASS_EXITED: u64 = 1;
pub const EXIT_CLASS_KILLED: u64 = 2;
pub const EXIT_CLASS_FAULTED: u64 = 3;

/// Build a status word. The class field is kernel-assigned at each terminal
/// transition; the code keeps the caller's low 32 bits verbatim.
#[inline]
pub const fn exit_status_word(class: u64, code: u64) -> u64 {
    (class << 32) | (code & 0xFFFF_FFFF)
}

/// Class field of a status word.
#[inline]
pub const fn exit_status_class(word: u64) -> u64 {
    word >> 32
}

/// Code field of a status word.
#[inline]
pub const fn exit_status_code(word: u64) -> u64 {
    word & 0xFFFF_FFFF
}

/// Per-record stage of the exit-notification rendezvous.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitNoticeState {
    /// Waiter parked, death not yet recorded (register-before-exit).
    AwaitingExit,
    /// Death recorded, no waiter yet (exit-before-register).
    Unclaimed,
    /// Death + waiter met; the death notice is owed to the waiter.
    Notified,
    /// Status word consumed; tombstone until `release` recycles the slot.
    Claimed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitNoticeError {
    /// No record for this deceased identity (never existed or recycled).
    NoRecord,
    /// A terminal record already exists for this incarnation
    /// (first-terminal-wins: never overwritten).
    AlreadyRecorded,
    /// A different waiter is already parked on (or met by) this record.
    /// The same waiter re-parks/re-delivers idempotently (see
    /// `register_waiter`); only strangers are refused here.
    AlreadyRegistered,
    /// The death has not happened yet, or no waiter has met it.
    NotNotified,
    /// The status word was already consumed exactly once.
    AlreadyClaimed,
    /// The claimant is not the waiter the death was notified to
    /// (includes stale-generation waiters after slot recycle).
    WrongWaiter,
    /// All rendezvous slots are occupied; waiter/reaper retries.
    TableFull,
}

/// Outcome of the transition that completes the rendezvous half.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitDelivery {
    /// Exit staged; no waiter yet (exit-before-register).
    Pending,
    /// Waiter parked; death not yet recorded (register-before-exit).
    Parked,
    /// Death notice owed to this waiter: the kernel performs the
    /// reply-target wake for exactly this identity.
    Delivered(TcbIdentity),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitNoticeRecord {
    pub deceased: TcbIdentity,
    pub status: u64,
    pub waiter: Option<TcbIdentity>,
    pub state: ExitNoticeState,
}

/// Whether evidence captured under the TCB lock proves the named waiter
/// is a deleted thread (Lane 3, Wave 9): the slot is still present, still
/// holds the waiter's generation, and the phase-1 publication has set
/// `dying`. The shape is intentionally narrow and fail-closed — it
/// certifies exactly the evidence the thread-delete path holds at its
/// linearization point and refuses every other shape (live waiter,
/// recycled slot, absent slot), where the guarded sweep leaks the slot
/// rather than risking a live waiter's met death. Absence or mismatch
/// cannot strand garbage on the production path: the only erase site
/// runs inside the delete path after its own sweep, so a capture that
/// observes the slot gone or recycled implies a concurrent deleter
/// already swept this identity in its phase-1 window.
pub const fn deleted_waiter_sweep_admissible(
    slot_present: bool,
    generation_matches: bool,
    dying: bool,
) -> bool {
    slot_present && generation_matches && dying
}

/// Fixed-size rendezvous table keyed by deceased `TcbIdentity`.
/// Index reuse is safe: identity equality includes the generation, and a
/// consumed record stays a `Claimed` tombstone until `release`.
#[derive(Debug, Clone, Copy)]
pub struct ExitNoticeTable {
    slots: [Option<ExitNoticeRecord>; EXIT_NOTICE_SLOTS],
}

impl ExitNoticeTable {
    pub const fn new() -> Self {
        Self {
            slots: [None; EXIT_NOTICE_SLOTS],
        }
    }

    fn find(&self, deceased: TcbIdentity) -> Option<usize> {
        self.slots.iter().position(|slot| {
            slot.map(|record| record.deceased == deceased)
                .unwrap_or(false)
        })
    }

    fn free_slot(&mut self) -> Option<usize> {
        self.slots.iter().position(|slot| slot.is_none())
    }

    /// Publish the terminal `(deceased, status)` transition.
    pub fn record_exit(
        &mut self,
        deceased: TcbIdentity,
        status: u64,
    ) -> Result<ExitDelivery, ExitNoticeError> {
        if let Some(pos) = self.find(deceased) {
            let record = self.slots[pos].as_mut().expect("found slot is occupied");
            match record.state {
                ExitNoticeState::AwaitingExit => {
                    record.status = status;
                    record.state = ExitNoticeState::Notified;
                    Ok(ExitDelivery::Delivered(
                        record.waiter.expect("parked waiter is present"),
                    ))
                }
                // First-terminal-wins: a second death record for the same
                // incarnation — including after the claim — is refused.
                ExitNoticeState::Unclaimed
                | ExitNoticeState::Notified
                | ExitNoticeState::Claimed => Err(ExitNoticeError::AlreadyRecorded),
            }
        } else {
            let pos = self.free_slot().ok_or(ExitNoticeError::TableFull)?;
            self.slots[pos] = Some(ExitNoticeRecord {
                deceased,
                status,
                waiter: None,
                state: ExitNoticeState::Unclaimed,
            });
            Ok(ExitDelivery::Pending)
        }
    }

    /// Park a waiter on the deceased. A staged death delivers immediately
    /// (exit-before-register); otherwise the waiter parks (register-before-exit).
    ///
    /// Re-wait (Lane 3, Wave 6): a waiter abandoned via a racing IPC wake —
    /// parked, woken by a message, claim refused — may re-register on the
    /// SAME deceased. On a still-live park (`AwaitingExit`) that is an
    /// idempotent re-park (`Parked`, no state change, no new slot); on a met
    /// rendezvous (`Notified`) it re-owes the notice (`Delivered`, so the
    /// kernel re-issues the reply-target wake the waiter missed). A DIFFERENT
    /// waiter is still refused (`AlreadyRegistered`), so the single-waiter
    /// rendezvous and the generation barrier are unchanged.
    pub fn register_waiter(
        &mut self,
        deceased: TcbIdentity,
        waiter: TcbIdentity,
    ) -> Result<ExitDelivery, ExitNoticeError> {
        if let Some(pos) = self.find(deceased) {
            let record = self.slots[pos].as_mut().expect("found slot is occupied");
            match record.state {
                ExitNoticeState::Unclaimed => {
                    record.waiter = Some(waiter);
                    record.state = ExitNoticeState::Notified;
                    Ok(ExitDelivery::Delivered(waiter))
                }
                ExitNoticeState::AwaitingExit => {
                    if record.waiter == Some(waiter) {
                        Ok(ExitDelivery::Parked)
                    } else {
                        Err(ExitNoticeError::AlreadyRegistered)
                    }
                }
                ExitNoticeState::Notified => {
                    if record.waiter == Some(waiter) {
                        Ok(ExitDelivery::Delivered(waiter))
                    } else {
                        Err(ExitNoticeError::AlreadyRegistered)
                    }
                }
                // The status is gone; a late waiter must observe the
                // recycled incarnation, never this death.
                ExitNoticeState::Claimed => Err(ExitNoticeError::AlreadyClaimed),
            }
        } else {
            let pos = self.free_slot().ok_or(ExitNoticeError::TableFull)?;
            self.slots[pos] = Some(ExitNoticeRecord {
                deceased,
                status: 0,
                waiter: Some(waiter),
                state: ExitNoticeState::AwaitingExit,
            });
            Ok(ExitDelivery::Parked)
        }
    }

    /// Reap-once status read. Only the notified waiter, once.
    pub fn claim_status(
        &mut self,
        deceased: TcbIdentity,
        waiter: TcbIdentity,
    ) -> Result<u64, ExitNoticeError> {
        let pos = self.find(deceased).ok_or(ExitNoticeError::NoRecord)?;
        let record = self.slots[pos].as_mut().expect("found slot is occupied");
        match record.state {
            ExitNoticeState::AwaitingExit | ExitNoticeState::Unclaimed => {
                Err(ExitNoticeError::NotNotified)
            }
            ExitNoticeState::Notified => {
                if record.waiter != Some(waiter) {
                    // Covers stale-generation claimants: identity equality
                    // includes the generation, so a recycled slot's waiter
                    // can never consume this death.
                    return Err(ExitNoticeError::WrongWaiter);
                }
                record.state = ExitNoticeState::Claimed;
                Ok(record.status)
            }
            ExitNoticeState::Claimed => Err(ExitNoticeError::AlreadyClaimed),
        }
    }

    /// Recycle a record's slot (post-claim teardown / slot reuse).
    /// Returns true when a record was present.
    pub fn release(&mut self, deceased: TcbIdentity) -> bool {
        match self.find(deceased) {
            Some(pos) => {
                self.slots[pos] = None;
                true
            }
            None => false,
        }
    }

    /// Recycle a consumed record's slot (post-claim teardown by the
    /// pending-exit reaper sweep). Only a `Claimed` tombstone is recycled:
    /// a staged (`Unclaimed`), parked (`AwaitingExit`) or undelivered
    /// (`Notified`) rendezvous survives the sweep so a late waiter can
    /// still meet its death notice.
    pub fn release_if_claimed(&mut self, deceased: TcbIdentity) -> bool {
        match self.find(deceased) {
            Some(pos)
                if self.slots[pos].map(|record| record.state == ExitNoticeState::Claimed).unwrap_or(false) =>
            {
                self.slots[pos] = None;
                true
            }
            _ => false,
        }
    }

    /// Recycle rendezvous slots abandoned by a deleted waiter (Lane 3,
    /// Wave 4; extended to met deaths in Wave 8): when a thread named as a
    /// waiter is deleted, every record naming it that can never be claimed
    /// again is freed for reuse. That covers both abandoned parks
    /// (`AwaitingExit`, which can never meet their death) and abandoned
    /// met deaths (`Notified`, whose death notice was owed to exactly the
    /// deleted waiter).
    ///
    /// A met death naming a deleted waiter is unreachable garbage:
    /// `claim_status` demands full-identity waiter equality including the
    /// generation, so no live thread can ever claim it — not even a thread
    /// recycled into the same slot, whose generation differs. The
    /// pending-exit reaper only recycles `Claimed` tombstones (see
    /// `release_if_claimed`), so without this sweep each kill-after-notify
    /// would leak one slot until the table refuses fail-closed (`TableFull`).
    ///
    /// Only abandoned waiter records are swept: a staged (`Unclaimed`)
    /// death has no waiter yet and stays claimable by a future waiter, and
    /// a consumed (`Claimed`) tombstone stays for the reaper sweep.
    ///
    /// CALLER CONTRACT — the caller MUST guarantee `waiter` names a
    /// deleted thread. Never call this with a live waiter: freeing a live
    /// waiter's `Notified` record LOSES its consumed death unrecoverably.
    /// Unlike a freed park (which recovers: the waiter's re-wait stages a
    /// fresh `AwaitingExit` park, and a death recorded in the meantime is
    /// still staged `Unclaimed` and delivers on re-registration), a freed
    /// met death cannot be reconstructed — the status word is gone with the
    /// record, and re-waiting only parks on (or stages) the *next* death,
    /// never the lost one.
    /// Returns the number of slots freed (a waiter may be named by several
    /// records at once).
    pub fn sweep_abandoned_waiter(&mut self, waiter: TcbIdentity) -> usize {
        let mut freed = 0;
        for slot in self.slots.iter_mut() {
            let abandoned = matches!(
                slot,
                Some(record)
                    if (record.state == ExitNoticeState::AwaitingExit
                        || record.state == ExitNoticeState::Notified)
                        && record.waiter == Some(waiter)
            );
            if abandoned {
                *slot = None;
                freed += 1;
            }
        }
        freed
    }

    /// Guarded form of [`Self::sweep_abandoned_waiter`]: the raw sweep's
    /// caller contract (the waiter MUST be deleted) is checked against
    /// evidence captured under the TCB lock at the deletion
    /// linearization point. A live waiter, a recycled slot or an absent
    /// slot refuses fail-closed (`0` freed, table untouched), so a
    /// mistaken caller can never lose a live waiter's met death through
    /// this entry point. Returns the number of slots freed.
    pub fn sweep_abandoned_waiter_guarded(
        &mut self,
        waiter: TcbIdentity,
        slot_present: bool,
        generation_matches: bool,
        dying: bool,
    ) -> usize {
        if !deleted_waiter_sweep_admissible(slot_present, generation_matches, dying) {
            return 0;
        }
        self.sweep_abandoned_waiter(waiter)
    }
}

// ── SYS_EXIT_WAIT door policy (Lane 3, Wave 3) ────────────────────────────
// Pure decision core for syscall 50. The kernel arm feeds these with the
// live cap-space/scheduler state; the host harness pins the same decisions
// directly. Everything here is hardware-free.

/// Why the exit-wait door refused before touching the rendezvous table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitWaitDeny {
    /// The CPtr does not name a TCB object.
    NotTcb,
    /// The TCB cap lacks READ.
    NoReadRight,
}

/// Capability gate for the SYS_EXIT_WAIT door: RDI must name a TCB object
/// and carry READ. Any refusal surfaces as `u64::MAX` without touching the
/// rendezvous table.
#[inline]
pub const fn admit_exit_wait_cap(is_tcb: bool, has_read: bool) -> Result<(), ExitWaitDeny> {
    if !is_tcb {
        return Err(ExitWaitDeny::NotTcb);
    }
    if !has_read {
        return Err(ExitWaitDeny::NoReadRight);
    }
    Ok(())
}

/// Resolve the wait target from the TCB object's bound thread. Liveness is
/// deliberately NOT required: a reaped incarnation's staged death stays
/// claimable through its bound identity, and the generation barrier in
/// `register_waiter`/`claim_status` rules out ABA confusion with a recycled
/// slot. `None` (unbound or invalid object) is unresolvable.
#[inline]
pub const fn resolve_exit_wait_target(
    bound: Option<TcbIdentity>,
) -> Result<TcbIdentity, ExitNoticeError> {
    match bound {
        Some(identity) => Ok(identity),
        None => Err(ExitNoticeError::NoRecord),
    }
}

/// Door outcome for SYS_EXIT_WAIT: the exact value the arm returns in RAX.
/// A status word always carries a nonzero class above the code, so it can
/// never collide with the `u64::MAX` error sentinel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitWaitResult {
    /// The waiter's rendezvous completed: return this status word.
    Word(u64),
    /// Unresolvable (bad cap, unknown target, no rendezvous, already
    /// claimed): return `u64::MAX`.
    Unresolvable,
}

impl ExitWaitResult {
    /// The RAX value for this outcome.
    #[inline]
    pub const fn rax(self) -> u64 {
        match self {
            Self::Word(word) => word,
            Self::Unresolvable => u64::MAX,
        }
    }
}

impl From<Result<u64, ExitNoticeError>> for ExitWaitResult {
    #[inline]
    fn from(result: Result<u64, ExitNoticeError>) -> Self {
        match result {
            Ok(word) => Self::Word(word),
            Err(_) => Self::Unresolvable,
        }
    }
}
