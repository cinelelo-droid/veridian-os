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
