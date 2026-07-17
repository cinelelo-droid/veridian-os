//! Canonical packed authority for one AP bootstrap attempt.
//!
//! This module is deliberately free of runtime atomics.  It defines the
//! serialized value and the transition policy used by `bootstrap_slot`.

pub const EPOCH_SHIFT: u32 = 8;
pub const EPOCH_BITS: u32 = 56;
pub const MAX_ATTEMPT_EPOCH: u64 = (1u64 << EPOCH_BITS) - 1;
const STATE_SHIFT: u32 = 4;
const STATE_MASK: u64 = 0x0f;
const CAUSE_MASK: u64 = 0x0f;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AttemptEpoch(u64);

impl AttemptEpoch {
    pub const fn new(value: u64) -> Result<Self, AuthorityError> {
        if value == 0 {
            Err(AuthorityError::EpochZero)
        } else if value > MAX_ATTEMPT_EPOCH {
            Err(AuthorityError::EpochOverflow)
        } else {
            Ok(Self(value))
        }
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    pub const fn next(self) -> Result<Self, AuthorityError> {
        match self.0.checked_add(1) {
            Some(value) => Self::new(value),
            None => Err(AuthorityError::EpochOverflow),
        }
    }
}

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
}

impl ApAuthorityState {
    pub const fn from_nibble(value: u8) -> Result<Self, AuthorityError> {
        match value {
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
            _ => Err(AuthorityError::ReservedState),
        }
    }

    pub const fn nibble(self) -> u8 {
        self as u8
    }

    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Quarantined | Self::CommitPoisoned)
    }

    pub const fn is_active(self) -> bool {
        !matches!(self, Self::Empty) && !self.is_terminal()
    }

    pub const fn is_pre_authorization(self) -> bool {
        matches!(
            self,
            Self::Prepared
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
        }
    }
}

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
}

impl TerminalCause {
    pub const fn from_nibble(value: u8) -> Result<Self, AuthorityError> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::Timeout),
            2 => Ok(Self::IdentityMismatch),
            3 => Ok(Self::StaleEpoch),
            4 => Ok(Self::WrongState),
            5 => Ok(Self::InvalidPayload),
            6 => Ok(Self::CommitInvariantBroken),
            7 => Ok(Self::EpochExhausted),
            _ => Err(AuthorityError::InvalidCause),
        }
    }

    pub const fn nibble(self) -> u8 {
        self as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthorityError {
    EpochZero,
    EpochOverflow,
    EmptyHasEpoch,
    EmptyHasCause,
    ActiveHasCause,
    TerminalHasZeroEpoch,
    TerminalWithoutCause,
    ReservedState,
    InvalidCause,
    InvalidTransition,
    WrongOwner,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EpochStateWord(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodedAuthority {
    pub epoch: Option<AttemptEpoch>,
    pub state: ApAuthorityState,
    pub cause: TerminalCause,
}

impl EpochStateWord {
    pub const EMPTY: Self = Self(0);

    /// Raw construction is for pure decoding tests and atomic loads only.
    /// Callers must decode before treating the value as authority.
    pub const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }

    pub const fn encode(
        epoch: Option<AttemptEpoch>,
        state: ApAuthorityState,
        cause: TerminalCause,
    ) -> Result<Self, AuthorityError> {
        let raw_epoch = match epoch {
            Some(value) => value.get(),
            None => 0,
        };
        match state {
            ApAuthorityState::Empty => {
                if raw_epoch != 0 {
                    return Err(AuthorityError::EmptyHasEpoch);
                }
                if !matches!(cause, TerminalCause::None) {
                    return Err(AuthorityError::EmptyHasCause);
                }
            }
            state if state.is_terminal() => {
                if raw_epoch == 0 {
                    return Err(AuthorityError::TerminalHasZeroEpoch);
                }
                if matches!(cause, TerminalCause::None) {
                    return Err(AuthorityError::TerminalWithoutCause);
                }
            }
            _ => {
                if raw_epoch == 0 {
                    return Err(AuthorityError::EpochZero);
                }
                if !matches!(cause, TerminalCause::None) {
                    return Err(AuthorityError::ActiveHasCause);
                }
            }
        }
        Ok(Self(
            (raw_epoch << EPOCH_SHIFT) | ((state.nibble() as u64) << STATE_SHIFT) | cause.nibble() as u64,
        ))
    }

    pub const fn raw(self) -> u64 {
        self.0
    }

    pub fn decode(self) -> Result<DecodedAuthority, AuthorityError> {
        let raw_epoch = self.0 >> EPOCH_SHIFT;
        let state = ApAuthorityState::from_nibble(((self.0 >> STATE_SHIFT) & STATE_MASK) as u8)?;
        let cause = TerminalCause::from_nibble((self.0 & CAUSE_MASK) as u8)?;
        let epoch = if raw_epoch == 0 {
            None
        } else {
            Some(AttemptEpoch::new(raw_epoch)?)
        };
        // Round-trip through the sole encoder so decoding never accepts a
        // non-canonical representation.
        let canonical = Self::encode(epoch, state, cause)?;
        if canonical.0 != self.0 {
            return Err(AuthorityError::InvalidTransition);
        }
        Ok(DecodedAuthority { epoch, state, cause })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionOwner {
    Bsp,
    Ap,
    Helper,
}

pub const fn transition_allowed(
    owner: TransitionOwner,
    from: ApAuthorityState,
    to: ApAuthorityState,
) -> bool {
    match owner {
        TransitionOwner::Bsp => matches!(
            (from, to),
            (ApAuthorityState::Empty, ApAuthorityState::Prepared)
                | (ApAuthorityState::Published, ApAuthorityState::InitSent)
                | (ApAuthorityState::InitSent, ApAuthorityState::SipiSent)
        ),
        TransitionOwner::Ap => matches!(
            (from, to),
            (ApAuthorityState::SipiSent, ApAuthorityState::TrampolineEntered)
                | (ApAuthorityState::TrampolineEntered, ApAuthorityState::RustEntered)
                | (ApAuthorityState::RustEntered, ApAuthorityState::PerCpuInitialized)
                | (ApAuthorityState::PerCpuInitialized, ApAuthorityState::SchedulerReady)
                | (ApAuthorityState::SchedulerReady, ApAuthorityState::OnlineAuthorized)
        ),
        TransitionOwner::Helper => matches!(
            (from, to),
            (ApAuthorityState::OnlineAuthorized, ApAuthorityState::A1EffectsPublished)
                | (ApAuthorityState::A1EffectsPublished, ApAuthorityState::TlbEffectsPublished)
                | (ApAuthorityState::TlbEffectsPublished, ApAuthorityState::OnlineCommitted)
        ),
    }
}
