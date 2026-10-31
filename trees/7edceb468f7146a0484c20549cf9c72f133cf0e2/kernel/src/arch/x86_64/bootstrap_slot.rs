//! R0.2B-I.2 serial AP bootstrap slot.
//!
//! The payload resides in the copied trampoline at physical 0x8000.  The BSP
//! writes every field before publishing `Published` with Release; the AP reads
//! `published_epoch` and the state with Acquire before consuming that immutable
//! payload.  The slot is overwritten only after `Online` has been observed.

use core::mem::{align_of, size_of};
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId;

pub const PAYLOAD_MAGIC: u64 = 0x5645_5249_4150_5332; // "VERIAPS2"
pub const PAYLOAD_VERSION: u32 = 1;
pub const PAYLOAD_SIZE: u32 = size_of::<ApBootstrapPayload>() as u32;
pub const X86_PHYS_ADDR_LIMIT: u64 = 1u64 << 52;

/// Stable, assembly-audited layout at the tail of the copied trampoline.
#[repr(C, align(8))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApBootstrapPayload {
    pub magic: u64,
    pub version: u32,
    pub size: u32,
    pub topology_epoch: u64,
    pub attempt_epoch: u64,
    pub logical_id: u32,
    pub expected_apic_id: u32,
    pub cr3: u64,
    pub stack_top: u64,
    pub rust_entry: u64,
    pub per_cpu_ptr: u64,
    pub payload_checksum: u64,
}

const _: () = assert!(size_of::<ApBootstrapPayload>() == 80);
const _: () = assert!(align_of::<ApBootstrapPayload>() == 8);

pub const OFFSET_MAGIC: usize = 0;
pub const OFFSET_VERSION: usize = 8;
pub const OFFSET_SIZE: usize = 12;
pub const OFFSET_TOPOLOGY_EPOCH: usize = 16;
pub const OFFSET_ATTEMPT_EPOCH: usize = 24;
pub const OFFSET_LOGICAL_ID: usize = 32;
pub const OFFSET_EXPECTED_APIC_ID: usize = 36;
pub const OFFSET_CR3: usize = 40;
pub const OFFSET_STACK_TOP: usize = 48;
pub const OFFSET_RUST_ENTRY: usize = 56;
pub const OFFSET_PER_CPU_PTR: usize = 64;
pub const OFFSET_CHECKSUM: usize = 72;

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApBootstrapState {
    Empty = 0,
    Prepared = 1,
    Published = 2,
    InitSent = 3,
    SipiSent = 4,
    TrampolineEntered = 5,
    RustEntered = 6,
    PerCpuInitialized = 7,
    SchedulerReady = 8,
    Online = 9,
    Failed = 10,
    Quarantined = 11,
}

impl ApBootstrapState {
    pub const fn from_raw(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Empty),
            1 => Some(Self::Prepared),
            2 => Some(Self::Published),
            3 => Some(Self::InitSent),
            4 => Some(Self::SipiSent),
            5 => Some(Self::TrampolineEntered),
            6 => Some(Self::RustEntered),
            7 => Some(Self::PerCpuInitialized),
            8 => Some(Self::SchedulerReady),
            9 => Some(Self::Online),
            10 => Some(Self::Failed),
            11 => Some(Self::Quarantined),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotError {
    InvalidPayload,
    InvalidCr3,
    InvalidAddress,
    EpochZero,
    EpochOverflow,
    Busy,
    WrongState,
    StaleEpoch,
    IdentityMismatch,
    ChecksumMismatch,
    Terminal,
}

pub struct ApBootstrapControl {
    published_epoch: AtomicU64,
    observed_epoch: AtomicU64,
    state: AtomicU32,
    failure_code: AtomicU32,
}

impl ApBootstrapControl {
    pub const fn new() -> Self {
        Self {
            published_epoch: AtomicU64::new(0),
            observed_epoch: AtomicU64::new(0),
            state: AtomicU32::new(ApBootstrapState::Empty as u32),
            failure_code: AtomicU32::new(0),
        }
    }

    pub fn state(&self) -> ApBootstrapState {
        ApBootstrapState::from_raw(self.state.load(Ordering::Acquire))
            .unwrap_or(ApBootstrapState::Failed)
    }

    pub fn published_epoch(&self) -> u64 {
        self.published_epoch.load(Ordering::Acquire)
    }

    pub fn observed_epoch(&self) -> u64 {
        self.observed_epoch.load(Ordering::Acquire)
    }

    pub fn next_attempt_epoch(&self) -> Result<u64, SlotError> {
        self.published_epoch
            .load(Ordering::Acquire)
            .checked_add(1)
            .filter(|epoch| *epoch != 0)
            .ok_or(SlotError::EpochOverflow)
    }

    /// SAFETY: `payload` points to the payload bytes inside the copied 0x8000
    /// trampoline. The caller owns that memory until this method publishes it.
    pub unsafe fn prepare_and_publish(
        &self,
        payload: *mut ApBootstrapPayload,
        mut value: ApBootstrapPayload,
    ) -> Result<(), SlotError> {
        let state = self.state();
        if !matches!(state, ApBootstrapState::Empty | ApBootstrapState::Online) {
            return Err(
                if matches!(
                    state,
                    ApBootstrapState::Failed | ApBootstrapState::Quarantined
                ) {
                    SlotError::Terminal
                } else {
                    SlotError::Busy
                },
            );
        }
        validate_payload(&value)?;
        value.payload_checksum = payload_checksum(&value);
        // SAFETY: documented by the caller; the state remains non-Published
        // while writing, then the Release store below makes all fields visible.
        unsafe { payload.write_volatile(value) };
        self.state
            .store(ApBootstrapState::Prepared as u32, Ordering::Relaxed);
        self.failure_code.store(0, Ordering::Relaxed);
        self.observed_epoch.store(0, Ordering::Relaxed);
        self.published_epoch
            .store(value.attempt_epoch, Ordering::Release);
        self.state
            .store(ApBootstrapState::Published as u32, Ordering::Release);
        Ok(())
    }

    pub fn advance_bsp(
        &self,
        expected: ApBootstrapState,
        next: ApBootstrapState,
    ) -> Result<(), SlotError> {
        if !matches!(
            (expected, next),
            (ApBootstrapState::Published, ApBootstrapState::InitSent)
                | (ApBootstrapState::InitSent, ApBootstrapState::SipiSent)
        ) {
            return Err(SlotError::WrongState);
        }
        self.state
            .compare_exchange(
                expected as u32,
                next as u32,
                Ordering::Release,
                Ordering::Acquire,
            )
            .map(|_| ())
            .map_err(|_| SlotError::WrongState)
    }

    pub fn advance_ap(
        &self,
        expected: ApBootstrapState,
        next: ApBootstrapState,
    ) -> Result<(), SlotError> {
        if !matches!(
            (expected, next),
            (
                ApBootstrapState::SipiSent,
                ApBootstrapState::TrampolineEntered
            ) | (
                ApBootstrapState::TrampolineEntered,
                ApBootstrapState::RustEntered
            ) | (
                ApBootstrapState::RustEntered,
                ApBootstrapState::PerCpuInitialized
            ) | (
                ApBootstrapState::PerCpuInitialized,
                ApBootstrapState::SchedulerReady
            ) | (ApBootstrapState::SchedulerReady, ApBootstrapState::Online)
        ) {
            return Err(SlotError::WrongState);
        }
        self.state
            .compare_exchange(
                expected as u32,
                next as u32,
                Ordering::Release,
                Ordering::Acquire,
            )
            .map(|_| ())
            .map_err(|_| SlotError::WrongState)
    }

    pub fn observe_ap(
        &self,
        payload: &ApBootstrapPayload,
        logical: LogicalCpuId,
        observed_apic: u32,
        observed_cr3: u64,
        expected_per_cpu: u64,
    ) -> Result<(), SlotError> {
        let published = self.published_epoch.load(Ordering::Acquire);
        validate_payload(payload)?;
        if published == 0 || payload.attempt_epoch != published {
            return Err(SlotError::StaleEpoch);
        }
        if payload.logical_id != logical.index() as u32
            || payload.expected_apic_id != observed_apic
            || payload.per_cpu_ptr != expected_per_cpu
            || payload.cr3 != observed_cr3
        {
            return Err(SlotError::IdentityMismatch);
        }
        self.advance_ap(
            ApBootstrapState::SipiSent,
            ApBootstrapState::TrampolineEntered,
        )?;
        self.observed_epoch.store(published, Ordering::Release);
        self.advance_ap(
            ApBootstrapState::TrampolineEntered,
            ApBootstrapState::RustEntered,
        )
    }

    pub fn fail_terminal(&self, code: u32) {
        self.failure_code.store(code, Ordering::Release);
        self.state
            .store(ApBootstrapState::Failed as u32, Ordering::Release);
        self.state
            .store(ApBootstrapState::Quarantined as u32, Ordering::Release);
    }
}

pub static AP_BOOTSTRAP_CONTROL: ApBootstrapControl = ApBootstrapControl::new();

pub fn make_payload(
    topology_epoch: u64,
    attempt_epoch: u64,
    logical: LogicalCpuId,
    expected_apic_id: u32,
    cr3: u64,
    stack_top: u64,
    rust_entry: u64,
    per_cpu_ptr: u64,
) -> ApBootstrapPayload {
    ApBootstrapPayload {
        magic: PAYLOAD_MAGIC,
        version: PAYLOAD_VERSION,
        size: PAYLOAD_SIZE,
        topology_epoch,
        attempt_epoch,
        logical_id: logical.index() as u32,
        expected_apic_id,
        cr3,
        stack_top,
        rust_entry,
        per_cpu_ptr,
        payload_checksum: 0,
    }
}

pub fn validate_payload(value: &ApBootstrapPayload) -> Result<(), SlotError> {
    if value.magic != PAYLOAD_MAGIC
        || value.version != PAYLOAD_VERSION
        || value.size != PAYLOAD_SIZE
    {
        return Err(SlotError::InvalidPayload);
    }
    if value.topology_epoch == 0 || value.attempt_epoch == 0 {
        return Err(SlotError::EpochZero);
    }
    if LogicalCpuId::try_new(value.logical_id as u8).is_err()
        || value.expected_apic_id > u8::MAX as u32
    {
        return Err(SlotError::InvalidPayload);
    }
    if value.cr3 == 0 || value.cr3 & 0xfff != 0 || value.cr3 >= X86_PHYS_ADDR_LIMIT {
        return Err(SlotError::InvalidCr3);
    }
    if value.stack_top == 0
        || value.stack_top & 0xf != 0
        || !is_canonical(value.stack_top)
        || !is_canonical(value.rust_entry)
        || value.per_cpu_ptr == 0
        || value.per_cpu_ptr & 0x7 != 0
    {
        return Err(SlotError::InvalidAddress);
    }
    if value.payload_checksum != 0 && value.payload_checksum != payload_checksum(value) {
        return Err(SlotError::ChecksumMismatch);
    }
    Ok(())
}

pub fn payload_checksum(value: &ApBootstrapPayload) -> u64 {
    let words = [
        value.magic,
        ((value.version as u64) << 32) | value.size as u64,
        value.topology_epoch,
        value.attempt_epoch,
        ((value.logical_id as u64) << 32) | value.expected_apic_id as u64,
        value.cr3,
        value.stack_top,
        value.rust_entry,
        value.per_cpu_ptr,
    ];
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for word in words {
        hash ^= word;
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    hash
}

const fn is_canonical(value: u64) -> bool {
    let sign = (value >> 47) & 1;
    let high = value >> 48;
    (sign == 0 && high == 0) || (sign == 1 && high == 0xffff)
}

// ===========================================================================
// R0.2B-I.3A-R2: linearizable post-INIT admission.
//
// ADDITIVE ONLY. Nothing above is modified. `Failed` does not exist as a
// transient state; a terminal cause is a typed field inside the same packed
// epoch-state-cause word. The packed word is the SOLE attempt authority.
// ===========================================================================

/// Monotonic attempt epoch. Non-zero u64, 56-bit capacity, never wraps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AttemptEpoch(pub u64);

pub const ATTEMPT_EPOCH_MAX: u64 = (1u64 << 56) - 1;

impl AttemptEpoch {
    pub const fn new(value: u64) -> Option<Self> {
        if value >= 1 && value <= ATTEMPT_EPOCH_MAX {
            Some(Self(value))
        } else {
            None
        }
    }
    pub const fn get(self) -> u64 {
        self.0
    }
    /// Strictly monotonic successor; exhaustion is terminal (fail-closed).
    pub const fn checked_next(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(v) if v <= ATTEMPT_EPOCH_MAX => Some(Self(v)),
            _ => None,
        }
    }
}

/// R2 AP bootstrap states. `Failed` intentionally does not exist.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ApBootState {
    Empty = 0,
    Prepared = 1,
    Published = 2,
    InitSent = 3,
    SipiSent = 4,
    TrampolineEntered = 5,
    RustEntered = 6,
    PerCpuInitialized = 7,
    SchedulerReady = 8,
    OnlineAuthorized = 9,
    A1EffectsPublished = 10,
    TlbEffectsPublished = 11,
    OnlineCommitted = 12,
    Quarantined = 13,    // terminal
    CommitPoisoned = 14, // terminal; reserved; unreachable in a valid build
}

impl ApBootState {
    pub const fn from_raw(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Empty),
            1 => Some(Self::Prepared),
            2 => Some(Self::Published),
            3 => Some(Self::InitSent),
            4 => Some(Self::SipiSent),
            5 => Some(Self::TrampolineEntered),
            6 => Some(Self::RustEntered),
            7 => Some(Self::PerCpuInitialized),
            8 => Some(Self::SchedulerReady),
            9 => Some(Self::OnlineAuthorized),
            10 => Some(Self::A1EffectsPublished),
            11 => Some(Self::TlbEffectsPublished),
            12 => Some(Self::OnlineCommitted),
            13 => Some(Self::Quarantined),
            14 => Some(Self::CommitPoisoned),
            _ => None,
        }
    }
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Quarantined | Self::CommitPoisoned)
    }
    /// True when `self` is at or past `target` in the linear progress order.
    /// Terminal states are never a target; they are handled before this.
    pub const fn is_at_or_past(self, target: Self) -> bool {
        (self as u32) >= (target as u32)
    }
}

/// Typed terminal cause, meaningful only when the state is terminal.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalCause {
    None = 0,
    Timeout = 1,
    PayloadRejected = 2,
    InvariantPoison = 3,
}

impl TerminalCause {
    pub const fn from_raw(value: u64) -> Option<Self> {
        match value {
            0 => Some(Self::None),
            1 => Some(Self::Timeout),
            2 => Some(Self::PayloadRejected),
            3 => Some(Self::InvariantPoison),
            _ => None,
        }
    }
}

/// The packed epoch-state-cause word. `word == 0` is exactly
/// `(epoch 0, Empty, cause None)`.
///
/// Layout:
///   bits  0..56  AttemptEpoch (56-bit, non-zero, monotonic)
///   bits 56..60  ApBootState  (4 bits)
///   bits 60..64  TerminalCause (4 bits)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EpochStateWord(pub u64);

impl EpochStateWord {
    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn pack(epoch: AttemptEpoch, state: ApBootState, cause: TerminalCause) -> Self {
        Self(
            (epoch.get() & 0x00ff_ffff_ffff_ffff)
                | (((state as u64) & 0xf) << 56)
                | (((cause as u64) & 0xf) << 60),
        )
    }

    pub const fn epoch(self) -> AttemptEpoch {
        // Decoding a zero epoch is a caller obligation (fail-closed); the
        // pure layer returns the raw low bits and lets callers classify.
        match AttemptEpoch::new(self.0 & 0x00ff_ffff_ffff_ffff) {
            Some(e) => e,
            None => AttemptEpoch(0),
        }
    }

    pub const fn state(self) -> ApBootState {
        match ApBootState::from_raw(((self.0 >> 56) & 0xf) as u32) {
            Some(s) => s,
            None => ApBootState::CommitPoisoned,
        }
    }

    pub const fn cause(self) -> TerminalCause {
        match TerminalCause::from_raw((self.0 >> 60) & 0xf) {
            Some(c) => c,
            None => TerminalCause::InvariantPoison,
        }
    }

    pub const fn is_terminal(self) -> bool {
        self.state().is_terminal()
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Who may perform a transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerRole {
    Bsp,
    Ap,
    Helper, // authorized by AP or BSP (commit chain)
}

/// Why an advance was rejected. Typed, returned before any side effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdvanceRejected {
    InvalidTransition,
    StaleEpoch {
        observed_epoch: u64,
    },
    TerminalState {
        state: ApBootState,
        cause: TerminalCause,
    },
    WrongState {
        observed: ApBootState,
    },
}

/// Bounded result of deadline expiry arbitration (the CAS is the decision).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeadlineArbitration {
    TargetWon { observed: ApBootState },
    TimeoutWon { previous: ApBootState },
    AlreadyTerminal { state: ApBootState },
    StaleEpoch,
    WrongState { observed: ApBootState },
}

/// Accepted advance result (currently unit; future-proof typed extension).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdvanceAccepted;

/// Is `(predecessor, successor)` a legal transition for `role`?
pub const fn transition_legal(
    predecessor: ApBootState,
    successor: ApBootState,
    role: OwnerRole,
) -> bool {
    match (predecessor, successor) {
        // BSP-owned INIT phase.
        (ApBootState::Published, ApBootState::InitSent) => matches!(role, OwnerRole::Bsp),
        (ApBootState::InitSent, ApBootState::SipiSent) => matches!(role, OwnerRole::Bsp),
        // AP-owned post-INIT progress.
        (ApBootState::SipiSent, ApBootState::TrampolineEntered) => matches!(role, OwnerRole::Ap),
        (ApBootState::TrampolineEntered, ApBootState::RustEntered) => matches!(role, OwnerRole::Ap),
        (ApBootState::RustEntered, ApBootState::PerCpuInitialized) => matches!(role, OwnerRole::Ap),
        (ApBootState::PerCpuInitialized, ApBootState::SchedulerReady) => {
            matches!(role, OwnerRole::Ap)
        }
        (ApBootState::SchedulerReady, ApBootState::OnlineAuthorized) => {
            matches!(role, OwnerRole::Ap)
        }
        // Helpable commit chain (AP or BSP).
        (ApBootState::OnlineAuthorized, ApBootState::A1EffectsPublished) => {
            matches!(role, OwnerRole::Helper)
        }
        (ApBootState::A1EffectsPublished, ApBootState::TlbEffectsPublished) => {
            matches!(role, OwnerRole::Helper)
        }
        (ApBootState::TlbEffectsPublished, ApBootState::OnlineCommitted) => {
            matches!(role, OwnerRole::Helper)
        }
        _ => false,
    }
}

/// Pure advance classifier shared by the atomic control and host models.
/// Returns `Ok(())` only if epoch matches, the predecessor matches the word's
/// current state, the transition is legal for `role`, and the attempt is
/// active (non-terminal). NO side effect is authorized by this function.
pub fn classify_advance(
    word: EpochStateWord,
    expected_epoch: AttemptEpoch,
    predecessor: ApBootState,
    successor: ApBootState,
    role: OwnerRole,
) -> Result<(), AdvanceRejected> {
    if word.epoch() != expected_epoch {
        return Err(AdvanceRejected::StaleEpoch {
            observed_epoch: word.epoch().get(),
        });
    }
    if word.is_terminal() {
        return Err(AdvanceRejected::TerminalState {
            state: word.state(),
            cause: word.cause(),
        });
    }
    if word.state() != predecessor {
        return Err(AdvanceRejected::WrongState {
            observed: word.state(),
        });
    }
    if !transition_legal(predecessor, successor, role) {
        return Err(AdvanceRejected::InvalidTransition);
    }
    Ok(())
}

/// Finite transition bound for reclassification in deadline arbitration.
/// Differs only by the number of linear states strictly below `target`.
pub const fn arbitration_reclassification_bound(from: ApBootState, target: ApBootState) -> usize {
    let low = from as u32;
    let high = target as u32;
    if high > low { (high - low) as usize } else { 0 }
}

/// Pure one-step deadline arbitration classification. The caller issues the
/// CAS only when the decision is `IssuedCas`; this function never creates a
/// deadline, restarts it, sends INIT/SIPI, or prepares a new attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeadlineStep {
    IssueCas,
    TargetWon { observed: ApBootState },
    AlreadyTerminal { state: ApBootState },
    StaleEpoch,
    WrongState { observed: ApBootState },
}

pub fn classify_deadline_step(
    word: EpochStateWord,
    expected_epoch: AttemptEpoch,
    target: ApBootState,
) -> DeadlineStep {
    if word.epoch() != expected_epoch {
        return DeadlineStep::StaleEpoch;
    }
    if word.is_terminal() {
        return DeadlineStep::AlreadyTerminal {
            state: word.state(),
        };
    }
    if word.state() >= target {
        return DeadlineStep::TargetWon {
            observed: word.state(),
        };
    }
    DeadlineStep::IssueCas
}

/// The terminal CAS is a single exact CAS from an active pre-authorization
/// state to `Quarantined` with the given cause. Returns the typed result.
pub fn classify_quarantine(
    word: EpochStateWord,
    expected_epoch: AttemptEpoch,
    observed_active: ApBootState,
    cause: TerminalCause,
) -> Result<(ApBootState, TerminalCause), AdvanceRejected> {
    if word.epoch() != expected_epoch {
        return Err(AdvanceRejected::StaleEpoch {
            observed_epoch: word.epoch().get(),
        });
    }
    if word.is_terminal() {
        return Err(AdvanceRejected::TerminalState {
            state: word.state(),
            cause: word.cause(),
        });
    }
    if word.state() != observed_active {
        return Err(AdvanceRejected::WrongState {
            observed: word.state(),
        });
    }
    if observed_active.is_terminal()
        || observed_active >= ApBootState::OnlineAuthorized
        || cause == TerminalCause::None
    {
        return Err(AdvanceRejected::InvalidTransition);
    }
    Ok((observed_active, cause))
}

// ===========================================================================
// R0.2B-I.3A-R2: single epoch-state CAS authority.
//
// ADDITIVE ONLY. `ApBootstrapControlR2` is the sole attempt authority for the
// R2 profile. It replaces the four separate atomics with one `AtomicU64`
// packed word. There is NO `fail_terminal` on this type and no unconditional
// terminal store anywhere in R2.
// ===========================================================================

/// The R2 attempt authority: one atomic packed epoch-state-cause word plus a
/// diagnostic-only observed epoch (never a progression permission).
pub struct ApBootstrapControlR2 {
    word: AtomicU64,
    observed_epoch: AtomicU64,
}

impl ApBootstrapControlR2 {
    pub const fn new() -> Self {
        Self {
            word: AtomicU64::new(0),
            observed_epoch: AtomicU64::new(0),
        }
    }

    pub fn state_word(&self) -> EpochStateWord {
        EpochStateWord(self.word.load(Ordering::Acquire))
    }

    pub fn state(&self) -> ApBootState {
        self.state_word().state()
    }

    pub fn published_epoch(&self) -> AttemptEpoch {
        self.state_word().epoch()
    }

    pub fn terminal_cause(&self) -> TerminalCause {
        self.state_word().cause()
    }

    pub fn observed_epoch(&self) -> u64 {
        self.observed_epoch.load(Ordering::Acquire)
    }

    /// Prepare and publish an attempt. Slot reuse is a single exact CAS:
    /// `(0, Empty, 0)|(e, OnlineCommitted, 0) -> (e+1, Prepared, 0)`.
    ///
    /// SAFETY: `payload` points to the payload bytes inside the copied 0x8000
    /// trampoline. The caller owns that memory until this method publishes it.
    pub unsafe fn prepare_and_publish(
        &self,
        payload: *mut ApBootstrapPayload,
        mut value: ApBootstrapPayload,
    ) -> Result<(), SlotError> {
        let current = self.state_word();
        // Determine the successor epoch and the exact predecessor word.
        let (expected_word, new_epoch) = if current.epoch().get() == 0 {
            // First attempt: epoch 1.
            if !matches!(current.state(), ApBootState::Empty) {
                return Err(SlotError::Busy);
            }
            (current, AttemptEpoch::new(1).unwrap())
        } else {
            // Reuse only from a committed attempt.
            if !matches!(
                (current.state(), current.cause()),
                (ApBootState::OnlineCommitted, TerminalCause::None)
            ) {
                return Err(if current.is_terminal() {
                    SlotError::Terminal
                } else {
                    SlotError::Busy
                });
            }
            let next = current
                .epoch()
                .checked_next()
                .ok_or(SlotError::EpochOverflow)?;
            (current, next)
        };

        validate_payload(&value)?;
        value.attempt_epoch = new_epoch.get();
        value.payload_checksum = payload_checksum(&value);

        let prepared = EpochStateWord::pack(new_epoch, ApBootState::Prepared, TerminalCause::None);
        // CAS (old_epoch_word or committed_word) -> (new_epoch, Prepared, 0).
        self.word
            .compare_exchange(
                expected_word.get(),
                prepared.get(),
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .map_err(|_| SlotError::Busy)?;

        // SAFETY: the CAS won; the slot is now Prepared for this epoch and the
        // caller owns the payload memory until it is published.
        unsafe { payload.write_volatile(value) };
        self.observed_epoch
            .store(new_epoch.get(), Ordering::Relaxed);

        let published =
            EpochStateWord::pack(new_epoch, ApBootState::Published, TerminalCause::None);
        self.word
            .compare_exchange(
                prepared.get(),
                published.get(),
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .map(|_| ())
            .map_err(|_| SlotError::WrongState)
    }

    /// BSP-owned INIT-phase advance. Owner-table validated before the CAS.
    pub fn advance_bsp(
        &self,
        expected_epoch: AttemptEpoch,
        predecessor: ApBootState,
        successor: ApBootState,
    ) -> Result<AdvanceAccepted, AdvanceRejected> {
        self.advance(expected_epoch, predecessor, successor, OwnerRole::Bsp)
    }

    /// AP-owned post-INIT advance.
    pub fn advance_ap(
        &self,
        expected_epoch: AttemptEpoch,
        predecessor: ApBootState,
        successor: ApBootState,
    ) -> Result<AdvanceAccepted, AdvanceRejected> {
        self.advance(expected_epoch, predecessor, successor, OwnerRole::Ap)
    }

    /// Helper (AP or BSP) commit-chain advance.
    pub fn advance_helper(
        &self,
        expected_epoch: AttemptEpoch,
        predecessor: ApBootState,
        successor: ApBootState,
    ) -> Result<AdvanceAccepted, AdvanceRejected> {
        self.advance(expected_epoch, predecessor, successor, OwnerRole::Helper)
    }

    fn advance(
        &self,
        expected_epoch: AttemptEpoch,
        predecessor: ApBootState,
        successor: ApBootState,
        role: OwnerRole,
    ) -> Result<AdvanceAccepted, AdvanceRejected> {
        let current = self.state_word();
        classify_advance(current, expected_epoch, predecessor, successor, role)?;
        let next_word = EpochStateWord::pack(expected_epoch, successor, TerminalCause::None);
        self.word
            .compare_exchange(
                current.get(),
                next_word.get(),
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .map(|_| AdvanceAccepted)
            .map_err(|observed| {
                classify_advance(
                    EpochStateWord(observed),
                    expected_epoch,
                    predecessor,
                    successor,
                    role,
                )
                .unwrap_err()
            })
    }

    /// AP payload + identity prevalidation, then the two AP-owned CASes
    /// (`SipiSent -> TrampolineEntered`, `TrampolineEntered -> RustEntered`).
    pub fn observe_ap(
        &self,
        payload: &ApBootstrapPayload,
        logical: LogicalCpuId,
        observed_apic: u32,
        observed_cr3: u64,
        expected_per_cpu: u64,
    ) -> Result<AttemptEpoch, AdvanceRejected> {
        let published = self.published_epoch();
        validate_payload(payload).map_err(|_| AdvanceRejected::InvalidTransition)?;
        if published.get() == 0 || payload.attempt_epoch != published.get() {
            return Err(AdvanceRejected::StaleEpoch {
                observed_epoch: published.get(),
            });
        }
        if payload.logical_id != logical.index() as u32
            || payload.expected_apic_id != observed_apic
            || payload.per_cpu_ptr != expected_per_cpu
            || payload.cr3 != observed_cr3
        {
            return Err(AdvanceRejected::InvalidTransition);
        }
        let epoch = AttemptEpoch::new(payload.attempt_epoch)
            .ok_or(AdvanceRejected::StaleEpoch { observed_epoch: 0 })?;
        self.advance_ap(epoch, ApBootState::SipiSent, ApBootState::TrampolineEntered)?;
        self.observed_epoch
            .store(payload.attempt_epoch, Ordering::Release);
        self.advance_ap(
            epoch,
            ApBootState::TrampolineEntered,
            ApBootState::RustEntered,
        )?;
        Ok(epoch)
    }

    /// Terminal policy A: single exact CAS from an active pre-authorization
    /// state to `Quarantined` with the given cause. Never overwrites
    /// authorization/commit/another epoch/an existing terminal.
    pub fn quarantine_active(
        &self,
        expected_epoch: AttemptEpoch,
        observed_active: ApBootState,
        cause: TerminalCause,
    ) -> Result<ApBootState, AdvanceRejected> {
        let current = self.state_word();
        classify_quarantine(current, expected_epoch, observed_active, cause)?;
        let terminal = EpochStateWord::pack(expected_epoch, ApBootState::Quarantined, cause);
        self.word
            .compare_exchange(
                current.get(),
                terminal.get(),
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .map(|_| ApBootState::Quarantined)
            .map_err(|observed| {
                classify_quarantine(
                    EpochStateWord(observed),
                    expected_epoch,
                    observed_active,
                    cause,
                )
                .unwrap_err()
            })
    }

    /// Linearizable deadline expiry arbitration. The initial load is only a
    /// classifier; the exact terminal CAS is the decision. Reclassification is
    /// bounded by the finite monotonic transitions below `target`.
    pub fn arbitrate_deadline_expiry(
        &self,
        expected_epoch: AttemptEpoch,
        target: ApBootState,
    ) -> DeadlineArbitration {
        let mut word = self.state_word();
        let bound = arbitration_reclassification_bound(ApBootState::SipiSent, target);
        for _ in 0..=bound {
            match classify_deadline_step(word, expected_epoch, target) {
                DeadlineStep::IssueCas => {
                    let previous = word.state();
                    let terminal = EpochStateWord::pack(
                        expected_epoch,
                        ApBootState::Quarantined,
                        TerminalCause::Timeout,
                    );
                    match self.word.compare_exchange(
                        word.get(),
                        terminal.get(),
                        Ordering::AcqRel,
                        Ordering::Acquire,
                    ) {
                        Ok(_) => return DeadlineArbitration::TimeoutWon { previous },
                        Err(observed) => word = EpochStateWord(observed),
                    }
                }
                DeadlineStep::TargetWon { observed } => {
                    return DeadlineArbitration::TargetWon { observed };
                }
                DeadlineStep::AlreadyTerminal { state } => {
                    return DeadlineArbitration::AlreadyTerminal { state };
                }
                DeadlineStep::StaleEpoch => return DeadlineArbitration::StaleEpoch,
                DeadlineStep::WrongState { observed } => {
                    return DeadlineArbitration::WrongState { observed };
                }
            }
        }
        // Bounded: the loop must have terminated above. End in a terminal
        // classification to keep the return type total.
        DeadlineArbitration::AlreadyTerminal {
            state: self.state_word().state(),
        }
    }

    /// Bounded, wait-free, idempotent commit-helping. Completes the A.1 + TLB
    /// effect chain from the current word up to `OnlineCommitted`. Each effect
    /// closure runs before its effect-state CAS; duplicate concurrent execution
    /// is safe. At most 6 iterations; exceeding it panics (proving
    /// `CommitPoisoned` unreachable in a valid build).
    ///
    /// SAFETY/REQUIRES: `publish_a1` and `publish_tlb` are idempotent, no-I/O,
    /// no-allocation effect publishers with fully pre-validated inputs (the
    /// caller validated logical ID and PML4 before authorization).
    pub fn help_commit_chain(
        &self,
        expected_epoch: AttemptEpoch,
        publish_a1: impl Fn(),
        publish_tlb: impl Fn(),
    ) -> Result<OnlineCommitOutcome, AdvanceRejected> {
        let mut word = self.state_word();
        for _ in 0..6 {
            match word.state() {
                ApBootState::OnlineAuthorized => {
                    publish_a1();
                    word = self.cas_or_classify_progress(
                        expected_epoch,
                        ApBootState::OnlineAuthorized,
                        ApBootState::A1EffectsPublished,
                    )?;
                }
                ApBootState::A1EffectsPublished => {
                    publish_tlb();
                    word = self.cas_or_classify_progress(
                        expected_epoch,
                        ApBootState::A1EffectsPublished,
                        ApBootState::TlbEffectsPublished,
                    )?;
                }
                ApBootState::TlbEffectsPublished => {
                    word = self.cas_or_classify_progress(
                        expected_epoch,
                        ApBootState::TlbEffectsPublished,
                        ApBootState::OnlineCommitted,
                    )?;
                }
                ApBootState::OnlineCommitted => {
                    return Ok(OnlineCommitOutcome::Committed {
                        epoch: expected_epoch,
                    });
                }
                ApBootState::Quarantined => {
                    return Err(AdvanceRejected::TerminalState {
                        state: ApBootState::Quarantined,
                        cause: word.cause(),
                    });
                }
                _ => {
                    return Err(AdvanceRejected::WrongState {
                        observed: word.state(),
                    });
                }
            }
        }
        // Exhausted the bounded helping budget while still not committed.
        // This proves CommitPoisoned is unreachable in a valid build: reaching
        // it here is a fatal invariant break.
        panic!("R2 commit helping exceeded bounded budget; CommitPoisoned must be unreachable");
    }
}

/// Outcome of commit helping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnlineCommitOutcome {
    Committed { epoch: AttemptEpoch },
}

/// Public static R2 authority.
pub static AP_BOOTSTRAP_CONTROL_R2: ApBootstrapControlR2 = ApBootstrapControlR2::new();

impl ApBootstrapControlR2 {
    /// Internal helper: classify, then attempt the exact CAS; on failure
    /// reclassify the exact word returned by the CAS.
    ///
    /// Commit helping is wait-free: a peer helper's forward progress is not a
    /// rejection. When the live word has already moved off `predecessor`
    /// (pre-CAS load) or the CAS reports a different word, return that observed
    /// word so the bounded helping loop re-matches on the new state and keeps
    /// helping. Same-epoch words only move forward through the chain, so a
    /// `WrongState` classification here always means peer progress; the loop's
    /// own match reports genuine wrong states. Stale epoch, terminal words,
    /// and illegal transitions remain hard rejections.
    fn cas_or_classify_progress(
        &self,
        expected_epoch: AttemptEpoch,
        predecessor: ApBootState,
        successor: ApBootState,
    ) -> Result<EpochStateWord, AdvanceRejected> {
        let current = self.state_word();
        match classify_advance(
            current,
            expected_epoch,
            predecessor,
            successor,
            OwnerRole::Helper,
        ) {
            Ok(()) => {}
            Err(AdvanceRejected::WrongState { .. }) => return Ok(current),
            Err(rejected) => return Err(rejected),
        }
        let next_word = EpochStateWord::pack(expected_epoch, successor, TerminalCause::None);
        match self.word.compare_exchange(
            current.get(),
            next_word.get(),
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => Ok(next_word),
            Err(observed) => {
                let observed_word = EpochStateWord(observed);
                match classify_advance(
                    observed_word,
                    expected_epoch,
                    predecessor,
                    successor,
                    OwnerRole::Helper,
                ) {
                    Ok(()) | Err(AdvanceRejected::WrongState { .. }) => Ok(observed_word),
                    Err(rejected) => Err(rejected),
                }
            }
        }
    }
}
