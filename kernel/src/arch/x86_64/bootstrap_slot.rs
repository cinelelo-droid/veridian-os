//! R0.2B-I.2 / I.3A-R2 serial AP bootstrap slot.
//!
//! Payload lives in the trampoline at physical 0x8000. The BSP writes every
//! field before CAS-publishing `Published` with AcqRel; the AP Acquire-loads
//! the packed authority before consuming the immutable payload.
//!
//! Sole progression authority is one packed `AtomicU64` epoch|state|cause word.
//! Independent epoch/state stores are not used for permission.

use core::mem::{align_of, size_of};
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use crate::arch::x86_64::bootstrap_authority::{
    self, ApAuthorityState, AuthorityError, DeadlineArbitration, EpochState, TerminalCause,
    TransitionOwner, decode_epoch_state, encode_epoch_state, is_legal_transition,
    max_arbitration_steps, state_satisfies_target, timeout_cas_words,
};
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

/// Compatibility view of the packed authority state for existing smp call sites.
///
/// `Online` means any post-authorization authority state (including
/// `OnlineAuthorized` through `OnlineCommitted`). There is no intermediate
/// concurrent `Failed` state; terminal failures surface as `Quarantined`.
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
    /// Historical diagnostic label only; never written to the packed authority.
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

    /// Map a wait/advance target onto the packed authority state.
    ///
    /// The Online-stage deadline arbitrates `OnlineAuthorized`.
    pub const fn to_authority_target(self) -> Option<ApAuthorityState> {
        match self {
            Self::Empty => Some(ApAuthorityState::Empty),
            Self::Prepared => Some(ApAuthorityState::Prepared),
            Self::Published => Some(ApAuthorityState::Published),
            Self::InitSent => Some(ApAuthorityState::InitSent),
            Self::SipiSent => Some(ApAuthorityState::SipiSent),
            Self::TrampolineEntered => Some(ApAuthorityState::TrampolineEntered),
            Self::RustEntered => Some(ApAuthorityState::RustEntered),
            Self::PerCpuInitialized => Some(ApAuthorityState::PerCpuInitialized),
            Self::SchedulerReady => Some(ApAuthorityState::SchedulerReady),
            Self::Online => Some(ApAuthorityState::OnlineAuthorized),
            Self::Failed | Self::Quarantined => Some(ApAuthorityState::Quarantined),
        }
    }

    pub const fn from_authority(state: ApAuthorityState) -> Self {
        match state {
            ApAuthorityState::Empty => Self::Empty,
            ApAuthorityState::Prepared => Self::Prepared,
            ApAuthorityState::Published => Self::Published,
            ApAuthorityState::InitSent => Self::InitSent,
            ApAuthorityState::SipiSent => Self::SipiSent,
            ApAuthorityState::TrampolineEntered => Self::TrampolineEntered,
            ApAuthorityState::RustEntered => Self::RustEntered,
            ApAuthorityState::PerCpuInitialized => Self::PerCpuInitialized,
            ApAuthorityState::SchedulerReady => Self::SchedulerReady,
            ApAuthorityState::OnlineAuthorized
            | ApAuthorityState::A1EffectsPublished
            | ApAuthorityState::TlbEffectsPublished
            | ApAuthorityState::OnlineCommitted => Self::Online,
            ApAuthorityState::Quarantined | ApAuthorityState::CommitPoisoned => Self::Quarantined,
            ApAuthorityState::Reserved => Self::Failed,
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
    EpochExhausted,
    Busy,
    WrongState,
    StaleEpoch,
    IdentityMismatch,
    ChecksumMismatch,
    Terminal,
    NonCanonical,
    InvalidTransition,
}

impl From<AuthorityError> for SlotError {
    fn from(value: AuthorityError) -> Self {
        match value {
            AuthorityError::EpochZero => Self::EpochZero,
            AuthorityError::EpochOverflow | AuthorityError::EpochExhausted => Self::EpochExhausted,
            AuthorityError::InvalidTransition | AuthorityError::WrongOwner => {
                Self::InvalidTransition
            }
            AuthorityError::NonCanonical
            | AuthorityError::ReservedState
            | AuthorityError::InvalidStateBits
            | AuthorityError::InvalidCauseBits
            | AuthorityError::TerminalWithoutCause
            | AuthorityError::CauseOnActiveState => Self::NonCanonical,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdvanceAccepted {
    Advanced { epoch: u64, state: ApAuthorityState },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdvanceRejected {
    StaleEpoch { observed: EpochState },
    WrongState { observed: EpochState },
    Terminal { observed: EpochState },
    InvalidTransition,
    NonCanonical,
    EpochMismatch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalizeResult {
    Accepted {
        previous: ApAuthorityState,
        cause: TerminalCause,
    },
    AlreadyTerminal {
        state: ApAuthorityState,
        cause: TerminalCause,
    },
    TargetOrPostAuth {
        observed: ApAuthorityState,
    },
    StaleEpoch,
    NonCanonical,
    Invalid,
}

/// Packed epoch|state|cause authority plus diagnostic-only fields.
pub struct ApBootstrapControl {
    /// Sole attempt authority (AcqRel CAS). Static init is the only non-CAS write.
    authority: AtomicU64,
    /// Diagnostic only — never authorizes progression.
    observed_epoch: AtomicU64,
    /// Diagnostic failure code from the last terminalization attempt.
    failure_code: AtomicU32,
}

impl ApBootstrapControl {
    pub const fn new() -> Self {
        // Empty (epoch 0, state Empty, cause None) packs to 0.
        Self {
            authority: AtomicU64::new(0),
            observed_epoch: AtomicU64::new(0),
            failure_code: AtomicU32::new(0),
        }
    }

    /// Acquire-load and decode the packed authority.
    pub fn observe(&self) -> Result<EpochState, SlotError> {
        decode_epoch_state(self.authority.load(Ordering::Acquire)).map_err(SlotError::from)
    }

    pub fn authority_word(&self) -> u64 {
        self.authority.load(Ordering::Acquire)
    }

    pub fn state(&self) -> ApBootstrapState {
        match self.observe() {
            Ok(obs) => ApBootstrapState::from_authority(obs.state),
            Err(_) => ApBootstrapState::Failed,
        }
    }

    /// Decoded authority epoch (0 when Empty). Not an independent permission bit.
    pub fn published_epoch(&self) -> u64 {
        self.observe().map(|o| o.epoch).unwrap_or(0)
    }

    pub fn observed_epoch(&self) -> u64 {
        self.observed_epoch.load(Ordering::Acquire)
    }

    pub fn failure_code(&self) -> u32 {
        self.failure_code.load(Ordering::Acquire)
    }

    pub fn next_attempt_epoch(&self) -> Result<u64, SlotError> {
        let obs = self.observe()?;
        match obs.state {
            ApAuthorityState::Empty => Ok(1),
            ApAuthorityState::OnlineCommitted => obs
                .epoch
                .checked_add(1)
                .filter(|e| *e != 0 && *e <= bootstrap_authority::MAX_ATTEMPT_EPOCH)
                .ok_or(SlotError::EpochExhausted),
            ApAuthorityState::Quarantined | ApAuthorityState::CommitPoisoned => {
                Err(SlotError::Terminal)
            }
            // Mid-attempt or authorized-but-uncommitted: no reuse.
            _ => Err(SlotError::Busy),
        }
    }

    /// True when the attempt is fully Online (`OnlineCommitted`).
    pub fn is_online_committed(&self) -> bool {
        matches!(
            self.observe().map(|o| o.state),
            Ok(ApAuthorityState::OnlineCommitted)
        )
    }

    /// True when Online authorization has linearized (effects may still be pending).
    pub fn is_online_authorized_or_later(&self) -> bool {
        matches!(
            self.observe().map(|o| o.state),
            Ok(s) if s.is_post_authorization()
        )
    }

    /// SAFETY: `payload` points to the payload bytes inside the copied 0x8000
    /// trampoline. The caller owns that memory until this method publishes it.
    ///
    /// Order:
    /// 1. CAS Empty|OnlineCommitted(old) -> Prepared(new) (AcqRel)
    /// 2. write payload fields
    /// 3. CAS Prepared(new) -> Published(new) (AcqRel) — Release makes payload visible
    pub unsafe fn prepare_and_publish(
        &self,
        payload: *mut ApBootstrapPayload,
        mut value: ApBootstrapPayload,
    ) -> Result<(), SlotError> {
        validate_payload(&value)?;
        value.payload_checksum = payload_checksum(&value);
        let new_epoch = value.attempt_epoch;
        if new_epoch == 0 {
            return Err(SlotError::EpochZero);
        }
        if new_epoch > bootstrap_authority::MAX_ATTEMPT_EPOCH {
            return Err(SlotError::EpochExhausted);
        }

        let word = self.authority.load(Ordering::Acquire);
        let obs = decode_epoch_state(word).map_err(SlotError::from)?;
        let expected = match obs.state {
            ApAuthorityState::Empty => {
                encode_epoch_state(0, ApAuthorityState::Empty, TerminalCause::None)
                    .map_err(SlotError::from)?
            }
            ApAuthorityState::OnlineCommitted => {
                if new_epoch <= obs.epoch {
                    return Err(SlotError::StaleEpoch);
                }
                encode_epoch_state(
                    obs.epoch,
                    ApAuthorityState::OnlineCommitted,
                    TerminalCause::None,
                )
                .map_err(SlotError::from)?
            }
            ApAuthorityState::Quarantined | ApAuthorityState::CommitPoisoned => {
                return Err(SlotError::Terminal);
            }
            _ => return Err(SlotError::Busy),
        };
        let prepared =
            encode_epoch_state(new_epoch, ApAuthorityState::Prepared, TerminalCause::None)
                .map_err(SlotError::from)?;

        match self.authority.compare_exchange(
            expected,
            prepared,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => {}
            Err(actual) => {
                return Err(classify_cas_failure(actual, new_epoch));
            }
        }

        // Diagnostics only — not authority.
        self.failure_code.store(0, Ordering::Relaxed);
        self.observed_epoch.store(0, Ordering::Relaxed);

        // SAFETY: documented by the caller; authority remains Prepared (AP must
        // not consume until Published).
        unsafe { payload.write_volatile(value) };

        let published =
            encode_epoch_state(new_epoch, ApAuthorityState::Published, TerminalCause::None)
                .map_err(SlotError::from)?;
        match self.authority.compare_exchange(
            prepared,
            published,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => Ok(()),
            Err(_actual) => {
                // Serial BSP owns prepare; concurrent mutation is a fatal invariant break.
                let _ = self.poison_commit(new_epoch);
                Err(SlotError::WrongState)
            }
        }
    }

    pub fn advance_bsp(
        &self,
        expected: ApBootstrapState,
        next: ApBootstrapState,
    ) -> Result<(), SlotError> {
        let epoch = self.published_epoch();
        self.advance_bsp_epoch(epoch, expected, next)
            .map(|_| ())
            .map_err(advance_rejected_to_slot_error)
    }

    pub fn advance_bsp_epoch(
        &self,
        expected_epoch: u64,
        expected: ApBootstrapState,
        next: ApBootstrapState,
    ) -> Result<AdvanceAccepted, AdvanceRejected> {
        let pred = expected
            .to_authority_target()
            .ok_or(AdvanceRejected::InvalidTransition)?;
        let succ = next
            .to_authority_target()
            .ok_or(AdvanceRejected::InvalidTransition)?;
        // BSP Online mapping uses OnlineAuthorized; BSP never advances that edge.
        self.cas_advance(TransitionOwner::Bsp, expected_epoch, pred, succ)
    }

    pub fn advance_ap(
        &self,
        expected: ApBootstrapState,
        next: ApBootstrapState,
    ) -> Result<(), SlotError> {
        let epoch = self.published_epoch();
        self.advance_ap_epoch(epoch, expected, next)
            .map(|_| ())
            .map_err(advance_rejected_to_slot_error)
    }

    pub fn advance_ap_epoch(
        &self,
        expected_epoch: u64,
        expected: ApBootstrapState,
        next: ApBootstrapState,
    ) -> Result<AdvanceAccepted, AdvanceRejected> {
        let pred = expected
            .to_authority_target()
            .ok_or(AdvanceRejected::InvalidTransition)?;
        let mut succ = next
            .to_authority_target()
            .ok_or(AdvanceRejected::InvalidTransition)?;
        // Compatibility: historical Online advance is OnlineAuthorized.
        if matches!(next, ApBootstrapState::Online) {
            succ = ApAuthorityState::OnlineAuthorized;
        }
        self.cas_advance(TransitionOwner::Ap, expected_epoch, pred, succ)
    }

    /// Helper-owned effect/commit progressions (no smp side effects here).
    pub fn advance_helper(
        &self,
        expected_epoch: u64,
        pred: ApAuthorityState,
        succ: ApAuthorityState,
    ) -> Result<AdvanceAccepted, AdvanceRejected> {
        self.cas_advance(TransitionOwner::Helper, expected_epoch, pred, succ)
    }

    /// Bounded authority-only helping through the three post-authorization
    /// effect states. Does **not** publish A.1/TLB effects — call sites in
    /// `smp.rs` must execute idempotent effects before each corresponding CAS
    /// (wired in I.3A-R2 commit C). Until then, this completes the packed
    /// word so `OnlineCommitted` is observable for reuse/ack.
    pub fn help_authority_commit(
        &self,
        expected_epoch: u64,
    ) -> Result<ApAuthorityState, AdvanceRejected> {
        // At most three effect transitions.
        for _ in 0u8..3 {
            let obs = decode_epoch_state(self.authority.load(Ordering::Acquire))
                .map_err(|_| AdvanceRejected::NonCanonical)?;
            if obs.epoch != expected_epoch {
                return Err(AdvanceRejected::StaleEpoch { observed: obs });
            }
            if obs.state.is_terminal() {
                return Err(AdvanceRejected::Terminal { observed: obs });
            }
            let (pred, succ) = match obs.state {
                ApAuthorityState::OnlineAuthorized => (
                    ApAuthorityState::OnlineAuthorized,
                    ApAuthorityState::A1EffectsPublished,
                ),
                ApAuthorityState::A1EffectsPublished => (
                    ApAuthorityState::A1EffectsPublished,
                    ApAuthorityState::TlbEffectsPublished,
                ),
                ApAuthorityState::TlbEffectsPublished => (
                    ApAuthorityState::TlbEffectsPublished,
                    ApAuthorityState::OnlineCommitted,
                ),
                ApAuthorityState::OnlineCommitted => return Ok(ApAuthorityState::OnlineCommitted),
                other => {
                    return Err(AdvanceRejected::WrongState {
                        observed: EpochState {
                            epoch: obs.epoch,
                            state: other,
                            cause: obs.cause,
                        },
                    });
                }
            };
            match self.advance_helper(expected_epoch, pred, succ) {
                Ok(AdvanceAccepted::Advanced { state, .. }) => {
                    if matches!(state, ApAuthorityState::OnlineCommitted) {
                        return Ok(state);
                    }
                }
                Err(AdvanceRejected::WrongState { observed })
                    if observed.epoch == expected_epoch
                        && observed.state.is_post_authorization() =>
                {
                    // Concurrent helper advanced; reclassify on next iteration.
                    if matches!(observed.state, ApAuthorityState::OnlineCommitted) {
                        return Ok(ApAuthorityState::OnlineCommitted);
                    }
                }
                Err(e) => return Err(e),
            }
        }
        let obs = decode_epoch_state(self.authority.load(Ordering::Acquire))
            .map_err(|_| AdvanceRejected::NonCanonical)?;
        if matches!(obs.state, ApAuthorityState::OnlineCommitted) {
            Ok(ApAuthorityState::OnlineCommitted)
        } else {
            Err(AdvanceRejected::WrongState { observed: obs })
        }
    }

    fn cas_advance(
        &self,
        owner: TransitionOwner,
        expected_epoch: u64,
        pred: ApAuthorityState,
        succ: ApAuthorityState,
    ) -> Result<AdvanceAccepted, AdvanceRejected> {
        if expected_epoch == 0 {
            return Err(AdvanceRejected::EpochMismatch);
        }
        if !is_legal_transition(owner, pred, succ) {
            return Err(AdvanceRejected::InvalidTransition);
        }
        let expected = encode_epoch_state(expected_epoch, pred, TerminalCause::None)
            .map_err(|_| AdvanceRejected::NonCanonical)?;
        let desired = encode_epoch_state(expected_epoch, succ, TerminalCause::None)
            .map_err(|_| AdvanceRejected::NonCanonical)?;
        // success AcqRel: Release publishes successor init; Acquire on failure
        // observes the concurrent writer's publication.
        match self.authority.compare_exchange(
            expected,
            desired,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => Ok(AdvanceAccepted::Advanced {
                epoch: expected_epoch,
                state: succ,
            }),
            Err(actual) => Err(classify_advance_failure(actual, expected_epoch)),
        }
    }

    pub fn observe_ap(
        &self,
        payload: &ApBootstrapPayload,
        logical: LogicalCpuId,
        observed_apic: u32,
        observed_cr3: u64,
        expected_per_cpu: u64,
    ) -> Result<(), SlotError> {
        let obs = self.observe()?;
        let published = obs.epoch;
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
        self.advance_ap_epoch(
            published,
            ApBootstrapState::SipiSent,
            ApBootstrapState::TrampolineEntered,
        )
        .map_err(advance_rejected_to_slot_error)?;
        // Diagnostic only.
        self.observed_epoch.store(published, Ordering::Release);
        self.advance_ap_epoch(
            published,
            ApBootstrapState::TrampolineEntered,
            ApBootstrapState::RustEntered,
        )
        .map(|_| ())
        .map_err(advance_rejected_to_slot_error)
    }

    /// Linearizable deadline arbitration. Expiry authorizes a CAS race to
    /// `Quarantined(Timeout)`; it does not reconstruct historic store times.
    pub fn arbitrate_deadline_expiry(
        &self,
        expected_epoch: u64,
        target: ApBootstrapState,
    ) -> DeadlineArbitration {
        let Some(target_auth) = target.to_authority_target() else {
            return DeadlineArbitration::NonCanonical;
        };
        self.arbitrate_deadline_expiry_auth(expected_epoch, target_auth)
    }

    pub fn arbitrate_deadline_expiry_auth(
        &self,
        expected_epoch: u64,
        target: ApAuthorityState,
    ) -> DeadlineArbitration {
        let max_steps = max_arbitration_steps(target);
        let mut word = self.authority.load(Ordering::Acquire);
        // Bound = finite distance to target (+1). Never open-loop retry.
        let mut step = 0u8;
        while step < max_steps {
            match bootstrap_authority::classify_for_timeout(word, expected_epoch, target) {
                DeadlineArbitration::TargetWon { observed } => {
                    return DeadlineArbitration::TargetWon { observed };
                }
                DeadlineArbitration::AlreadyTerminal { state, cause } => {
                    return DeadlineArbitration::AlreadyTerminal { state, cause };
                }
                DeadlineArbitration::StaleEpoch => return DeadlineArbitration::StaleEpoch,
                DeadlineArbitration::NonCanonical => return DeadlineArbitration::NonCanonical,
                DeadlineArbitration::TimeoutWon { previous } => {
                    // classify never emits TimeoutWon without CAS; treat as wrong.
                    return DeadlineArbitration::WrongState { observed: previous };
                }
                DeadlineArbitration::WrongState { observed } => {
                    if observed.is_post_authorization() {
                        return DeadlineArbitration::WrongState { observed };
                    }
                    if !observed.is_pre_authorization()
                        || matches!(observed, ApAuthorityState::Empty)
                    {
                        return DeadlineArbitration::WrongState { observed };
                    }
                    let Ok((expected, desired)) = timeout_cas_words(expected_epoch, observed)
                    else {
                        return DeadlineArbitration::WrongState { observed };
                    };
                    match self.authority.compare_exchange(
                        expected,
                        desired,
                        Ordering::AcqRel,
                        Ordering::Acquire,
                    ) {
                        Ok(_) => {
                            return DeadlineArbitration::TimeoutWon { previous: observed };
                        }
                        Err(actual) => {
                            word = actual;
                            step = step.saturating_add(1);
                            // Continue only when the returned word is still a
                            // legal pre-target progression of the same epoch.
                            if let Ok(obs) = decode_epoch_state(actual) {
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
                                if obs.state.is_pre_authorization()
                                    && !matches!(obs.state, ApAuthorityState::Empty)
                                {
                                    continue;
                                }
                                return DeadlineArbitration::WrongState {
                                    observed: obs.state,
                                };
                            }
                            return DeadlineArbitration::NonCanonical;
                        }
                    }
                }
            }
        }
        bootstrap_authority::classify_for_timeout(word, expected_epoch, target)
    }

    /// Direct CAS terminalization: active pre-authorization -> Quarantined(cause).
    pub fn terminalize(&self, expected_epoch: u64, cause: TerminalCause) -> TerminalizeResult {
        if matches!(cause, TerminalCause::None) {
            return TerminalizeResult::Invalid;
        }
        let word = self.authority.load(Ordering::Acquire);
        let Ok(obs) = decode_epoch_state(word) else {
            return TerminalizeResult::NonCanonical;
        };
        if obs.epoch != expected_epoch {
            return TerminalizeResult::StaleEpoch;
        }
        if obs.state.is_terminal() {
            return TerminalizeResult::AlreadyTerminal {
                state: obs.state,
                cause: obs.cause,
            };
        }
        if obs.state.is_post_authorization()
            || matches!(
                obs.state,
                ApAuthorityState::Empty | ApAuthorityState::OnlineCommitted
            )
        {
            // OnlineCommitted is reusable, not ordinarily terminalizable.
            return TerminalizeResult::TargetOrPostAuth {
                observed: obs.state,
            };
        }
        if !obs.state.is_pre_authorization() {
            return TerminalizeResult::TargetOrPostAuth {
                observed: obs.state,
            };
        }
        let Ok(expected) = encode_epoch_state(expected_epoch, obs.state, TerminalCause::None)
        else {
            return TerminalizeResult::NonCanonical;
        };
        let Ok(desired) = encode_epoch_state(expected_epoch, ApAuthorityState::Quarantined, cause)
        else {
            return TerminalizeResult::NonCanonical;
        };
        match self.authority.compare_exchange(
            expected,
            desired,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => TerminalizeResult::Accepted {
                previous: obs.state,
                cause,
            },
            Err(actual) => match decode_epoch_state(actual) {
                Ok(now) if now.state.is_terminal() => TerminalizeResult::AlreadyTerminal {
                    state: now.state,
                    cause: now.cause,
                },
                Ok(now) if now.epoch != expected_epoch => TerminalizeResult::StaleEpoch,
                Ok(now)
                    if now.state.is_post_authorization()
                        || state_satisfies_target(
                            ApAuthorityState::OnlineAuthorized,
                            now.state,
                        ) =>
                {
                    TerminalizeResult::TargetOrPostAuth {
                        observed: now.state,
                    }
                }
                Ok(now) => TerminalizeResult::TargetOrPostAuth {
                    observed: now.state,
                },
                Err(_) => TerminalizeResult::NonCanonical,
            },
        }
    }

    /// Compatibility wrapper: map legacy failure codes onto typed causes and CAS.
    pub fn fail_terminal(&self, code: u32) {
        self.failure_code.store(code, Ordering::Release);
        let cause = match code {
            1 => TerminalCause::Timeout,
            2 => TerminalCause::StaleEpoch,
            3 => TerminalCause::IdentityMismatch,
            _ => TerminalCause::WrongState,
        };
        let epoch = match self.observe() {
            Ok(obs) => obs.epoch,
            Err(_) => return,
        };
        if epoch == 0 {
            return;
        }
        let _ = self.terminalize(epoch, cause);
    }

    /// CAS to CommitPoisoned — only for proved-impossible post-authorization faults.
    pub fn poison_commit(&self, expected_epoch: u64) -> TerminalizeResult {
        let word = self.authority.load(Ordering::Acquire);
        let Ok(obs) = decode_epoch_state(word) else {
            return TerminalizeResult::NonCanonical;
        };
        if obs.epoch != expected_epoch {
            return TerminalizeResult::StaleEpoch;
        }
        if obs.state.is_terminal() {
            return TerminalizeResult::AlreadyTerminal {
                state: obs.state,
                cause: obs.cause,
            };
        }
        if !obs.state.is_post_authorization() {
            return TerminalizeResult::Invalid;
        }
        let Ok(expected) = encode_epoch_state(expected_epoch, obs.state, TerminalCause::None)
        else {
            return TerminalizeResult::NonCanonical;
        };
        let Ok(desired) = encode_epoch_state(
            expected_epoch,
            ApAuthorityState::CommitPoisoned,
            TerminalCause::CommitInvariantBroken,
        ) else {
            return TerminalizeResult::NonCanonical;
        };
        match self.authority.compare_exchange(
            expected,
            desired,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => TerminalizeResult::Accepted {
                previous: obs.state,
                cause: TerminalCause::CommitInvariantBroken,
            },
            Err(actual) => match decode_epoch_state(actual) {
                Ok(now) if now.state.is_terminal() => TerminalizeResult::AlreadyTerminal {
                    state: now.state,
                    cause: now.cause,
                },
                Ok(now) if now.epoch != expected_epoch => TerminalizeResult::StaleEpoch,
                Ok(now) => TerminalizeResult::TargetOrPostAuth {
                    observed: now.state,
                },
                Err(_) => TerminalizeResult::NonCanonical,
            },
        }
    }
}

fn classify_cas_failure(actual: u64, expected_epoch: u64) -> SlotError {
    match decode_epoch_state(actual) {
        Ok(obs) if obs.state.is_terminal() => SlotError::Terminal,
        Ok(obs) if obs.epoch != expected_epoch && obs.epoch != 0 => SlotError::StaleEpoch,
        Ok(obs)
            if matches!(
                obs.state,
                ApAuthorityState::Quarantined | ApAuthorityState::CommitPoisoned
            ) =>
        {
            SlotError::Terminal
        }
        Ok(_) => SlotError::Busy,
        Err(_) => SlotError::NonCanonical,
    }
}

fn classify_advance_failure(actual: u64, expected_epoch: u64) -> AdvanceRejected {
    match decode_epoch_state(actual) {
        Ok(obs) if obs.state.is_terminal() => AdvanceRejected::Terminal { observed: obs },
        Ok(obs) if obs.epoch != expected_epoch => AdvanceRejected::StaleEpoch { observed: obs },
        Ok(obs) => AdvanceRejected::WrongState { observed: obs },
        Err(_) => AdvanceRejected::NonCanonical,
    }
}

fn advance_rejected_to_slot_error(err: AdvanceRejected) -> SlotError {
    match err {
        AdvanceRejected::StaleEpoch { .. } | AdvanceRejected::EpochMismatch => {
            SlotError::StaleEpoch
        }
        AdvanceRejected::Terminal { .. } => SlotError::Terminal,
        AdvanceRejected::WrongState { .. } | AdvanceRejected::InvalidTransition => {
            SlotError::WrongState
        }
        AdvanceRejected::NonCanonical => SlotError::NonCanonical,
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
