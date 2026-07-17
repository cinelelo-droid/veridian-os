//! R0.2B-I.3A-R2 packed epoch-state-cause authority (pure model).
//!
//! One `u64` word is the sole CAS-comparable attempt authority:
//! - bits [63:8] AttemptEpoch (56 bits, non-zero when active)
//! - bits [7:4]  ApAuthorityState (4 bits)
//! - bits [3:0]  TerminalCause (4 bits; zero unless terminal)
//!
//! No heap. No I/O. Host tests and freestanding kernel share this module.

/// Bit layout of the packed authority word.
pub const EPOCH_SHIFT: u32 = 8;
pub const EPOCH_BITS: u32 = 56;
pub const EPOCH_MASK: u64 = (1u64 << EPOCH_BITS) - 1;
pub const STATE_SHIFT: u32 = 4;
pub const STATE_BITS: u32 = 4;
pub const STATE_MASK: u64 = (1u64 << STATE_BITS) - 1;
pub const CAUSE_SHIFT: u32 = 0;
pub const CAUSE_BITS: u32 = 4;
pub const CAUSE_MASK: u64 = (1u64 << CAUSE_BITS) - 1;

/// Maximum representable attempt epoch (56-bit).
pub const MAX_ATTEMPT_EPOCH: u64 = EPOCH_MASK;

/// Non-zero attempt epoch (zero is invalid for active states).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AttemptEpoch(u64);

impl AttemptEpoch {
    pub const fn try_new(raw: u64) -> Result<Self, AuthorityError> {
        if raw == 0 {
            return Err(AuthorityError::EpochZero);
        }
        if raw > MAX_ATTEMPT_EPOCH {
            return Err(AuthorityError::EpochOverflow);
        }
        Ok(Self(raw))
    }

    pub const fn raw(self) -> u64 {
        self.0
    }

    pub const fn checked_next(self) -> Result<Self, AuthorityError> {
        match self.0.checked_add(1) {
            Some(n) if n <= MAX_ATTEMPT_EPOCH && n != 0 => Ok(Self(n)),
            _ => Err(AuthorityError::EpochExhausted),
        }
    }
}

/// Authority state codes (4 bits). Values must match the handoff table.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApAuthorityState {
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
    Quarantined = 13,
    CommitPoisoned = 14,
    /// Reserved / invalid bit pattern (never a legal state).
    Reserved = 15,
}

impl ApAuthorityState {
    pub const fn from_bits(bits: u8) -> Result<Self, AuthorityError> {
        match bits {
            0 => Ok(Self::Empty),
            1 => Ok(Self::Prepared),
            2 => Ok(Self::Published),
            3 => Ok(Self::InitSent),
            4 => Ok(Self::SipiSent),
            5 => Ok(Self::TrampolineEntered),
            6 => Ok(Self::RustEntered),
            7 => Ok(Self::PerCpuInitialized),
            8 => Ok(Self::SchedulerReady),
            9 => Ok(Self::OnlineAuthorized),
            10 => Ok(Self::A1EffectsPublished),
            11 => Ok(Self::TlbEffectsPublished),
            12 => Ok(Self::OnlineCommitted),
            13 => Ok(Self::Quarantined),
            14 => Ok(Self::CommitPoisoned),
            15 => Err(AuthorityError::ReservedState),
            _ => Err(AuthorityError::InvalidStateBits),
        }
    }

    pub const fn bits(self) -> u8 {
        self as u8
    }

    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Quarantined | Self::CommitPoisoned)
    }

    pub const fn is_pre_authorization(self) -> bool {
        matches!(
            self,
            Self::Empty
                | Self::Prepared
                | Self::Published
                | Self::InitSent
                | Self::SipiSent
                | Self::TrampolineEntered
                | Self::RustEntered
                | Self::PerCpuInitialized
                | Self::SchedulerReady
        )
    }

    pub const fn is_post_authorization(self) -> bool {
        matches!(
            self,
            Self::OnlineAuthorized
                | Self::A1EffectsPublished
                | Self::TlbEffectsPublished
                | Self::OnlineCommitted
        )
    }

    /// Numeric rank for monotonic progress comparisons (pre-authorization only).
    pub const fn progress_rank(self) -> Option<u8> {
        match self {
            Self::Empty => Some(0),
            Self::Prepared => Some(1),
            Self::Published => Some(2),
            Self::InitSent => Some(3),
            Self::SipiSent => Some(4),
            Self::TrampolineEntered => Some(5),
            Self::RustEntered => Some(6),
            Self::PerCpuInitialized => Some(7),
            Self::SchedulerReady => Some(8),
            Self::OnlineAuthorized => Some(9),
            Self::A1EffectsPublished => Some(10),
            Self::TlbEffectsPublished => Some(11),
            Self::OnlineCommitted => Some(12),
            Self::Quarantined | Self::CommitPoisoned | Self::Reserved => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Empty => "Empty",
            Self::Prepared => "Prepared",
            Self::Published => "Published",
            Self::InitSent => "InitSent",
            Self::SipiSent => "SipiSent",
            Self::TrampolineEntered => "TrampolineEntered",
            Self::RustEntered => "RustEntered",
            Self::PerCpuInitialized => "PerCpuInitialized",
            Self::SchedulerReady => "SchedulerReady",
            Self::OnlineAuthorized => "OnlineAuthorized",
            Self::A1EffectsPublished => "A1EffectsPublished",
            Self::TlbEffectsPublished => "TlbEffectsPublished",
            Self::OnlineCommitted => "OnlineCommitted",
            Self::Quarantined => "Quarantined",
            Self::CommitPoisoned => "CommitPoisoned",
            Self::Reserved => "Reserved",
        }
    }
}

/// Terminal cause (4 bits). Zero only when state is non-terminal.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalCause {
    None = 0,
    Timeout = 1,
    IdentityMismatch = 2,
    StaleEpoch = 3,
    WrongState = 4,
    InvalidPayload = 5,
    CommitInvariantBroken = 6,
    EpochExhausted = 7,
    // 8..=15 reserved invalid for now
}

impl TerminalCause {
    pub const fn from_bits(bits: u8) -> Result<Self, AuthorityError> {
        match bits {
            0 => Ok(Self::None),
            1 => Ok(Self::Timeout),
            2 => Ok(Self::IdentityMismatch),
            3 => Ok(Self::StaleEpoch),
            4 => Ok(Self::WrongState),
            5 => Ok(Self::InvalidPayload),
            6 => Ok(Self::CommitInvariantBroken),
            7 => Ok(Self::EpochExhausted),
            _ => Err(AuthorityError::InvalidCauseBits),
        }
    }

    pub const fn bits(self) -> u8 {
        self as u8
    }

    pub const fn is_none(self) -> bool {
        matches!(self, Self::None)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthorityError {
    EpochZero,
    EpochOverflow,
    EpochExhausted,
    ReservedState,
    InvalidStateBits,
    InvalidCauseBits,
    NonCanonical,
    TerminalWithoutCause,
    CauseOnActiveState,
    InvalidTransition,
    WrongOwner,
}

/// Decoded packed authority word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EpochState {
    pub epoch: u64,
    pub state: ApAuthorityState,
    pub cause: TerminalCause,
}

impl EpochState {
    pub const EMPTY: Self = Self {
        epoch: 0,
        state: ApAuthorityState::Empty,
        cause: TerminalCause::None,
    };

    pub const fn pack(self) -> Result<u64, AuthorityError> {
        encode_epoch_state(self.epoch, self.state, self.cause)
    }
}

/// Encode canonical epoch/state/cause into a single u64 word.
pub const fn encode_epoch_state(
    epoch: u64,
    state: ApAuthorityState,
    cause: TerminalCause,
) -> Result<u64, AuthorityError> {
    if epoch > MAX_ATTEMPT_EPOCH {
        return Err(AuthorityError::EpochOverflow);
    }
    // Empty may have epoch 0; all other non-terminal states require non-zero epoch.
    if !matches!(state, ApAuthorityState::Empty) && !state.is_terminal() && epoch == 0 {
        return Err(AuthorityError::EpochZero);
    }
    if state.is_terminal() {
        if cause.is_none() {
            return Err(AuthorityError::TerminalWithoutCause);
        }
    } else if !cause.is_none() {
        return Err(AuthorityError::CauseOnActiveState);
    }
    if matches!(state, ApAuthorityState::Reserved) {
        return Err(AuthorityError::ReservedState);
    }
    let word = (epoch << EPOCH_SHIFT)
        | ((state.bits() as u64) << STATE_SHIFT)
        | (cause.bits() as u64);
    Ok(word)
}

/// Decode a packed word; reject all non-canonical combinations.
pub const fn decode_epoch_state(word: u64) -> Result<EpochState, AuthorityError> {
    let epoch = (word >> EPOCH_SHIFT) & EPOCH_MASK;
    let state_bits = ((word >> STATE_SHIFT) & STATE_MASK) as u8;
    let cause_bits = ((word >> CAUSE_SHIFT) & CAUSE_MASK) as u8;
    let state = match ApAuthorityState::from_bits(state_bits) {
        Ok(s) => s,
        Err(e) => return Err(e),
    };
    let cause = match TerminalCause::from_bits(cause_bits) {
        Ok(c) => c,
        Err(e) => return Err(e),
    };
    // Re-validate canonicity via encode (epoch zero rules, cause rules).
    match encode_epoch_state(epoch, state, cause) {
        Ok(re) if re == word => Ok(EpochState {
            epoch,
            state,
            cause,
        }),
        Ok(_) => Err(AuthorityError::NonCanonical),
        Err(e) => Err(e),
    }
}

/// Transition owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionOwner {
    Bsp,
    Ap,
    Helper,
}

/// Whether `pred -> succ` is a legal exact transition for `owner`.
pub const fn is_legal_transition(
    owner: TransitionOwner,
    pred: ApAuthorityState,
    succ: ApAuthorityState,
) -> bool {
    use ApAuthorityState::*;
    match owner {
        TransitionOwner::Bsp => matches!(
            (pred, succ),
            (Empty, Prepared)
                | (OnlineCommitted, Prepared)
                | (Prepared, Published)
                | (Published, InitSent)
                | (InitSent, SipiSent)
        ),
        TransitionOwner::Ap => matches!(
            (pred, succ),
            (SipiSent, TrampolineEntered)
                | (TrampolineEntered, RustEntered)
                | (RustEntered, PerCpuInitialized)
                | (PerCpuInitialized, SchedulerReady)
                | (SchedulerReady, OnlineAuthorized)
        ),
        TransitionOwner::Helper => matches!(
            (pred, succ),
            (OnlineAuthorized, A1EffectsPublished)
                | (A1EffectsPublished, TlbEffectsPublished)
                | (TlbEffectsPublished, OnlineCommitted)
        ),
    }
}

/// Max remaining helper steps from a post-authorization state (0..=3).
pub const fn helper_steps_remaining(state: ApAuthorityState) -> u8 {
    match state {
        ApAuthorityState::OnlineAuthorized => 3,
        ApAuthorityState::A1EffectsPublished => 2,
        ApAuthorityState::TlbEffectsPublished => 1,
        ApAuthorityState::OnlineCommitted => 0,
        _ => 0,
    }
}

/// Max reclassification steps while arbitrating timeout for `target`.
pub const fn max_arbitration_steps(target: ApAuthorityState) -> u8 {
    match target.progress_rank() {
        Some(r) => r.saturating_add(1),
        None => 1,
    }
}

/// Whether `observed` satisfies wait target `target` (target or legal successor).
pub const fn state_satisfies_target(
    target: ApAuthorityState,
    observed: ApAuthorityState,
) -> bool {
    if observed.is_terminal() {
        return false;
    }
    match (target.progress_rank(), observed.progress_rank()) {
        (Some(t), Some(o)) => o >= t,
        _ => false,
    }
}

/// Deadline arbitration classification (pure).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeadlineArbitration {
    TargetWon { observed: ApAuthorityState },
    TimeoutWon { previous: ApAuthorityState },
    AlreadyTerminal { state: ApAuthorityState, cause: TerminalCause },
    StaleEpoch,
    WrongState { observed: ApAuthorityState },
    NonCanonical,
}

/// Classify one observed packed word during timeout arbitration (no CAS).
pub fn classify_for_timeout(
    word: u64,
    expected_epoch: u64,
    target: ApAuthorityState,
) -> DeadlineArbitration {
    let Ok(obs) = decode_epoch_state(word) else {
        return DeadlineArbitration::NonCanonical;
    };
    if obs.epoch != expected_epoch && !matches!(obs.state, ApAuthorityState::Empty) {
        // Empty has epoch 0; treat other epoch mismatch as stale when active.
        if obs.epoch != expected_epoch {
            return DeadlineArbitration::StaleEpoch;
        }
    }
    if obs.epoch != expected_epoch {
        return DeadlineArbitration::StaleEpoch;
    }
    if obs.state.is_terminal() {
        return DeadlineArbitration::AlreadyTerminal {
            state: obs.state,
            cause: obs.cause,
        };
    }
    if state_satisfies_target(target, obs.state) {
        return DeadlineArbitration::TargetWon {
            observed: obs.state,
        };
    }
    if obs.state.is_pre_authorization() {
        // Eligible for TimeoutWon via CAS (caller performs CAS).
        return DeadlineArbitration::WrongState {
            observed: obs.state,
        };
    }
    // Post-authorization: ordinary timeout must not win.
    DeadlineArbitration::WrongState {
        observed: obs.state,
    }
}

/// Expected packed word for a timeout CAS from a pre-authorization predecessor.
pub fn timeout_cas_words(
    epoch: u64,
    previous: ApAuthorityState,
) -> Result<(u64, u64), AuthorityError> {
    if !previous.is_pre_authorization() || matches!(previous, ApAuthorityState::Empty) {
        return Err(AuthorityError::InvalidTransition);
    }
    let expected = encode_epoch_state(epoch, previous, TerminalCause::None)?;
    let desired = encode_epoch_state(epoch, ApAuthorityState::Quarantined, TerminalCause::Timeout)?;
    Ok((expected, desired))
}

/// Pure model of a single CAS authority cell for host tests.
#[derive(Clone, Debug)]
pub struct AuthorityModel {
    word: u64,
}

impl AuthorityModel {
    pub const fn new() -> Self {
        Self {
            word: match encode_epoch_state(0, ApAuthorityState::Empty, TerminalCause::None) {
                Ok(w) => w,
                Err(_) => 0,
            },
        }
    }

    pub fn word(&self) -> u64 {
        self.word
    }

    pub fn observe(&self) -> Result<EpochState, AuthorityError> {
        decode_epoch_state(self.word)
    }

    /// Exact CAS: if current == expected, store desired; return Ok(true) on success.
    pub fn cas(&mut self, expected: u64, desired: u64) -> Result<bool, AuthorityError> {
        // Both words must be canonical.
        let _ = decode_epoch_state(expected)?;
        let _ = decode_epoch_state(desired)?;
        if self.word == expected {
            self.word = desired;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn advance(
        &mut self,
        owner: TransitionOwner,
        epoch: u64,
        pred: ApAuthorityState,
        succ: ApAuthorityState,
    ) -> Result<(), AuthorityError> {
        if !is_legal_transition(owner, pred, succ) {
            return Err(AuthorityError::InvalidTransition);
        }
        let expected = encode_epoch_state(epoch, pred, TerminalCause::None)?;
        let desired = encode_epoch_state(epoch, succ, TerminalCause::None)?;
        if self.cas(expected, desired)? {
            Ok(())
        } else {
            Err(AuthorityError::InvalidTransition)
        }
    }

    pub fn terminalize_timeout(
        &mut self,
        epoch: u64,
        previous: ApAuthorityState,
    ) -> Result<DeadlineArbitration, AuthorityError> {
        let (expected, desired) = timeout_cas_words(epoch, previous)?;
        if self.cas(expected, desired)? {
            Ok(DeadlineArbitration::TimeoutWon { previous })
        } else {
            Ok(classify_for_timeout(self.word, epoch, previous))
        }
    }
}

impl Default for AuthorityModel {
    fn default() -> Self {
        Self::new()
    }
}
