//! R0.2B-I.3A-R2 AP bootstrap slot.
//!
//! A single packed `AtomicU64` is the complete normative authority for an
//! attempt. Payload memory and the optional observed epoch are diagnostic or
//! transport data; neither grants permission to progress or terminalize.

use core::mem::{align_of, size_of};
use core::sync::atomic::{AtomicU64, Ordering};

use crate::arch::x86_64::bootstrap_authority::{
    ApAuthorityState, AttemptEpoch, AuthorityError, DecodedAuthority, EpochStateWord,
    TerminalCause, TransitionOwner, transition_allowed,
};
use crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId;

pub const PAYLOAD_MAGIC: u64 = 0x5645_5249_4150_5332;
pub const PAYLOAD_VERSION: u32 = 1;
pub const PAYLOAD_SIZE: u32 = size_of::<ApBootstrapPayload>() as u32;
pub const X86_PHYS_ADDR_LIMIT: u64 = 1u64 << 52;

#[repr(C, align(8))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApBootstrapPayload {
    pub magic: u64, pub version: u32, pub size: u32, pub topology_epoch: u64,
    pub attempt_epoch: u64, pub logical_id: u32, pub expected_apic_id: u32,
    pub cr3: u64, pub stack_top: u64, pub rust_entry: u64, pub per_cpu_ptr: u64,
    pub payload_checksum: u64,
}
const _: () = assert!(size_of::<ApBootstrapPayload>() == 80);
const _: () = assert!(align_of::<ApBootstrapPayload>() == 8);
pub const OFFSET_MAGIC: usize = 0; pub const OFFSET_VERSION: usize = 8;
pub const OFFSET_SIZE: usize = 12; pub const OFFSET_TOPOLOGY_EPOCH: usize = 16;
pub const OFFSET_ATTEMPT_EPOCH: usize = 24; pub const OFFSET_LOGICAL_ID: usize = 32;
pub const OFFSET_EXPECTED_APIC_ID: usize = 36; pub const OFFSET_CR3: usize = 40;
pub const OFFSET_STACK_TOP: usize = 48; pub const OFFSET_RUST_ENTRY: usize = 56;
pub const OFFSET_PER_CPU_PTR: usize = 64; pub const OFFSET_CHECKSUM: usize = 72;

/// Public compatibility view. `Online` is exactly `OnlineCommitted`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApBootstrapState {
    Empty, Prepared, Published, InitSent, SipiSent, TrampolineEntered,
    RustEntered, PerCpuInitialized, SchedulerReady, OnlineAuthorized,
    A1EffectsPublished, TlbEffectsPublished, Online, Quarantined, CommitPoisoned,
}
impl ApBootstrapState {
    pub(crate) const fn authority(self) -> ApAuthorityState {
        match self {
            Self::Empty => ApAuthorityState::Empty, Self::Prepared => ApAuthorityState::Prepared,
            Self::Published => ApAuthorityState::Published, Self::InitSent => ApAuthorityState::InitSent,
            Self::SipiSent => ApAuthorityState::SipiSent, Self::TrampolineEntered => ApAuthorityState::TrampolineEntered,
            Self::RustEntered => ApAuthorityState::RustEntered, Self::PerCpuInitialized => ApAuthorityState::PerCpuInitialized,
            Self::SchedulerReady => ApAuthorityState::SchedulerReady, Self::OnlineAuthorized => ApAuthorityState::OnlineAuthorized,
            Self::A1EffectsPublished => ApAuthorityState::A1EffectsPublished,
            Self::TlbEffectsPublished => ApAuthorityState::TlbEffectsPublished,
            Self::Online => ApAuthorityState::OnlineCommitted, Self::Quarantined => ApAuthorityState::Quarantined,
            Self::CommitPoisoned => ApAuthorityState::CommitPoisoned,
        }
    }
    const fn from_authority(state: ApAuthorityState) -> Self {
        match state {
            ApAuthorityState::Empty => Self::Empty, ApAuthorityState::Prepared => Self::Prepared,
            ApAuthorityState::Published => Self::Published, ApAuthorityState::InitSent => Self::InitSent,
            ApAuthorityState::SipiSent => Self::SipiSent, ApAuthorityState::TrampolineEntered => Self::TrampolineEntered,
            ApAuthorityState::RustEntered => Self::RustEntered, ApAuthorityState::PerCpuInitialized => Self::PerCpuInitialized,
            ApAuthorityState::SchedulerReady => Self::SchedulerReady, ApAuthorityState::OnlineAuthorized => Self::OnlineAuthorized,
            ApAuthorityState::A1EffectsPublished => Self::A1EffectsPublished,
            ApAuthorityState::TlbEffectsPublished => Self::TlbEffectsPublished,
            ApAuthorityState::OnlineCommitted => Self::Online, ApAuthorityState::Quarantined => Self::Quarantined,
            ApAuthorityState::CommitPoisoned => Self::CommitPoisoned,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotError {
    InvalidPayload, InvalidCr3, InvalidAddress, EpochZero, EpochOverflow, Busy,
    WrongState, StaleEpoch, IdentityMismatch, ChecksumMismatch, Terminal,
    LateTransitionRejected, NonCanonical,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeadlineArbitration {
    TargetWon { observed: ApAuthorityState },
    TimeoutWon { previous: ApAuthorityState },
    AlreadyTerminal { observed: ApAuthorityState },
    StaleEpoch, WrongState { observed: ApAuthorityState }, NonCanonical,
}

pub struct ApBootstrapControl { authority: AtomicU64, observed_epoch: AtomicU64 }
impl ApBootstrapControl {
    pub const fn new() -> Self { Self { authority: AtomicU64::new(0), observed_epoch: AtomicU64::new(0) } }
    fn load(&self) -> Result<DecodedAuthority, SlotError> { EpochStateWord::from_raw(self.authority.load(Ordering::Acquire)).decode().map_err(|_| SlotError::NonCanonical) }
    pub fn state(&self) -> ApBootstrapState { self.load().map(|v| ApBootstrapState::from_authority(v.state)).unwrap_or(ApBootstrapState::Quarantined) }
    pub fn published_epoch(&self) -> u64 { self.load().ok().and_then(|v| v.epoch).map(AttemptEpoch::get).unwrap_or(0) }
    pub fn observed_epoch(&self) -> u64 { self.observed_epoch.load(Ordering::Acquire) }
    pub fn is_online_committed(&self) -> bool { matches!(self.load(), Ok(v) if matches!(v.state, ApAuthorityState::OnlineCommitted)) }
    pub fn next_attempt_epoch(&self) -> Result<u64, SlotError> {
        let value = self.load()?;
        match value.state {
            ApAuthorityState::Empty => Ok(1),
            ApAuthorityState::OnlineCommitted => value.epoch.ok_or(SlotError::NonCanonical)?.next().map(AttemptEpoch::get).map_err(map_authority_error),
            state if state.is_terminal() => Err(SlotError::Terminal), _ => Err(SlotError::Busy),
        }
    }
    pub unsafe fn prepare_and_publish(&self, payload: *mut ApBootstrapPayload, mut value: ApBootstrapPayload) -> Result<(), SlotError> {
        validate_payload(&value)?;
        let epoch = AttemptEpoch::new(value.attempt_epoch).map_err(map_authority_error)?;
        let before = self.load()?;
        let expected = match before.state { ApAuthorityState::Empty => EpochStateWord::EMPTY, ApAuthorityState::OnlineCommitted => EpochStateWord::encode(before.epoch, ApAuthorityState::OnlineCommitted, TerminalCause::None).map_err(map_authority_error)?, state if state.is_terminal() => return Err(SlotError::Terminal), _ => return Err(SlotError::Busy) };
        let prepared = EpochStateWord::encode(Some(epoch), ApAuthorityState::Prepared, TerminalCause::None).map_err(map_authority_error)?;
        self.authority.compare_exchange(expected.raw(), prepared.raw(), Ordering::AcqRel, Ordering::Acquire).map_err(classify_cas_error)?;
        value.payload_checksum = payload_checksum(&value);
        unsafe { payload.write_volatile(value) };
        let published = EpochStateWord::encode(Some(epoch), ApAuthorityState::Published, TerminalCause::None).map_err(map_authority_error)?;
        self.authority.compare_exchange(prepared.raw(), published.raw(), Ordering::Release, Ordering::Acquire).map_err(classify_cas_error)?;
        self.observed_epoch.store(0, Ordering::Relaxed);
        Ok(())
    }
    pub fn advance_bsp(&self, expected: ApBootstrapState, next: ApBootstrapState) -> Result<(), SlotError> { self.advance(TransitionOwner::Bsp, expected.authority(), next.authority()) }
    pub fn advance_ap(&self, expected: ApBootstrapState, next: ApBootstrapState) -> Result<(), SlotError> { self.advance(TransitionOwner::Ap, expected.authority(), next.authority()) }
    fn advance(&self, owner: TransitionOwner, expected: ApAuthorityState, next: ApAuthorityState) -> Result<(), SlotError> {
        if !transition_allowed(owner, expected, next) { return Err(SlotError::WrongState); }
        let value = self.load()?; let epoch = value.epoch.ok_or(SlotError::EpochZero)?;
        if value.state != expected { return Err(classify_state(value.state)); }
        let from = EpochStateWord::encode(Some(epoch), expected, TerminalCause::None).map_err(map_authority_error)?;
        let to = EpochStateWord::encode(Some(epoch), next, TerminalCause::None).map_err(map_authority_error)?;
        self.authority.compare_exchange(from.raw(), to.raw(), Ordering::AcqRel, Ordering::Acquire).map_err(classify_cas_error)?;
        Ok(())
    }
    pub fn observe_ap(&self, payload: &ApBootstrapPayload, logical: LogicalCpuId, observed_apic: u32, observed_cr3: u64, expected_per_cpu: u64) -> Result<(), SlotError> {
        validate_payload(payload)?;
        let epoch = self.load()?.epoch.ok_or(SlotError::EpochZero)?;
        if payload.attempt_epoch != epoch.get() { return Err(SlotError::StaleEpoch); }
        if payload.logical_id != logical.index() as u32 || payload.expected_apic_id != observed_apic || payload.per_cpu_ptr != expected_per_cpu || payload.cr3 != observed_cr3 { return Err(SlotError::IdentityMismatch); }
        self.advance_ap(ApBootstrapState::SipiSent, ApBootstrapState::TrampolineEntered)?;
        self.observed_epoch.store(epoch.get(), Ordering::Release);
        self.advance_ap(ApBootstrapState::TrampolineEntered, ApBootstrapState::RustEntered)
    }
    pub fn arbitrate_deadline_expiry(&self, epoch: u64, target: ApBootstrapState) -> DeadlineArbitration {
        let Ok(expected_epoch) = AttemptEpoch::new(epoch) else { return DeadlineArbitration::StaleEpoch };
        let mut raw = self.authority.load(Ordering::Acquire);
        for _ in 0..9 {
            let Ok(observed) = EpochStateWord::from_raw(raw).decode() else { return DeadlineArbitration::NonCanonical };
            if observed.epoch != Some(expected_epoch) { return DeadlineArbitration::StaleEpoch; }
            if observed.state.is_terminal() { return DeadlineArbitration::AlreadyTerminal { observed: observed.state }; }
            if observed.state.nibble() >= target.authority().nibble() { return DeadlineArbitration::TargetWon { observed: observed.state }; }
            if !observed.state.is_pre_authorization() { return DeadlineArbitration::WrongState { observed: observed.state }; }
            let quarantine = match EpochStateWord::encode(Some(expected_epoch), ApAuthorityState::Quarantined, TerminalCause::Timeout) { Ok(value) => value, Err(_) => return DeadlineArbitration::NonCanonical };
            match self.authority.compare_exchange(raw, quarantine.raw(), Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => return DeadlineArbitration::TimeoutWon { previous: observed.state },
                Err(actual) => raw = actual,
            }
        }
        match EpochStateWord::from_raw(raw).decode() { Ok(v) if v.state.is_terminal() => DeadlineArbitration::AlreadyTerminal { observed: v.state }, Ok(v) => DeadlineArbitration::WrongState { observed: v.state }, Err(_) => DeadlineArbitration::NonCanonical }
    }
    pub fn terminalize_pre_authorization(&self, epoch: u64, cause: TerminalCause) -> DeadlineArbitration {
        if matches!(cause, TerminalCause::None) { return DeadlineArbitration::NonCanonical; }
        let Ok(expected_epoch) = AttemptEpoch::new(epoch) else { return DeadlineArbitration::StaleEpoch };
        let mut raw = self.authority.load(Ordering::Acquire);
        for _ in 0..9 {
            let Ok(observed) = EpochStateWord::from_raw(raw).decode() else { return DeadlineArbitration::NonCanonical };
            if observed.epoch != Some(expected_epoch) { return DeadlineArbitration::StaleEpoch; }
            if observed.state.is_terminal() { return DeadlineArbitration::AlreadyTerminal { observed: observed.state }; }
            if !observed.state.is_pre_authorization() { return DeadlineArbitration::WrongState { observed: observed.state }; }
            let terminal = match EpochStateWord::encode(Some(expected_epoch), ApAuthorityState::Quarantined, cause) { Ok(v) => v, Err(_) => return DeadlineArbitration::NonCanonical };
            match self.authority.compare_exchange(raw, terminal.raw(), Ordering::AcqRel, Ordering::Acquire) { Ok(_) => return DeadlineArbitration::TimeoutWon { previous: observed.state }, Err(actual) => raw = actual }
        }
        DeadlineArbitration::WrongState { observed: self.load().map(|v| v.state).unwrap_or(ApAuthorityState::Quarantined) }
    }

    /// Complete the Online transaction with real, caller-supplied effects.
    ///
    /// There is intentionally no authority-only helper: each effect-state CAS
    /// follows the effect that it certifies. The finite loop has at most the
    /// three remaining transitions and contains no clock, allocation or I/O.
    pub(crate) fn help_online_commit<A, T>(
        &self,
        epoch: u64,
        mut publish_a1: A,
        mut publish_tlb: T,
    ) -> Result<(), SlotError>
    where
        A: FnMut() -> Result<(), SlotError>,
        T: FnMut() -> Result<(), SlotError>,
    {
        let expected_epoch = AttemptEpoch::new(epoch).map_err(map_authority_error)?;
        for _ in 0..3 {
            let observed = self.load()?;
            if observed.epoch != Some(expected_epoch) {
                return Err(SlotError::StaleEpoch);
            }
            match observed.state {
                ApAuthorityState::OnlineCommitted => return Ok(()),
                ApAuthorityState::OnlineAuthorized => {
                    publish_a1()?;
                    match self.advance(TransitionOwner::Helper, ApAuthorityState::OnlineAuthorized, ApAuthorityState::A1EffectsPublished) {
                        Ok(()) | Err(SlotError::WrongState) => {}
                        Err(error) => return Err(error),
                    }
                }
                ApAuthorityState::A1EffectsPublished => {
                    publish_tlb()?;
                    match self.advance(TransitionOwner::Helper, ApAuthorityState::A1EffectsPublished, ApAuthorityState::TlbEffectsPublished) {
                        Ok(()) | Err(SlotError::WrongState) => {}
                        Err(error) => return Err(error),
                    }
                }
                ApAuthorityState::TlbEffectsPublished => {
                    match self.advance(TransitionOwner::Helper, ApAuthorityState::TlbEffectsPublished, ApAuthorityState::OnlineCommitted) {
                        Ok(()) | Err(SlotError::WrongState) => {}
                        Err(error) => return Err(error),
                    }
                }
                state if state.is_terminal() => return Err(SlotError::LateTransitionRejected),
                _ => return Err(SlotError::WrongState),
            }
        }
        if self.is_online_committed() { Ok(()) } else { Err(SlotError::WrongState) }
    }
}
pub static AP_BOOTSTRAP_CONTROL: ApBootstrapControl = ApBootstrapControl::new();

fn map_authority_error(error: AuthorityError) -> SlotError { match error { AuthorityError::EpochZero => SlotError::EpochZero, AuthorityError::EpochOverflow => SlotError::EpochOverflow, _ => SlotError::NonCanonical } }
fn classify_state(state: ApAuthorityState) -> SlotError { if state.is_terminal() { SlotError::LateTransitionRejected } else { SlotError::WrongState } }
fn classify_cas_error(raw: u64) -> SlotError { match EpochStateWord::from_raw(raw).decode() { Ok(v) => classify_state(v.state), Err(_) => SlotError::NonCanonical } }

pub fn make_payload(topology_epoch: u64, attempt_epoch: u64, logical: LogicalCpuId, expected_apic_id: u32, cr3: u64, stack_top: u64, rust_entry: u64, per_cpu_ptr: u64) -> ApBootstrapPayload { ApBootstrapPayload { magic: PAYLOAD_MAGIC, version: PAYLOAD_VERSION, size: PAYLOAD_SIZE, topology_epoch, attempt_epoch, logical_id: logical.index() as u32, expected_apic_id, cr3, stack_top, rust_entry, per_cpu_ptr, payload_checksum: 0 } }
pub fn validate_payload(value: &ApBootstrapPayload) -> Result<(), SlotError> {
    if value.magic != PAYLOAD_MAGIC || value.version != PAYLOAD_VERSION || value.size != PAYLOAD_SIZE { return Err(SlotError::InvalidPayload); }
    if value.topology_epoch == 0 || value.attempt_epoch == 0 { return Err(SlotError::EpochZero); }
    if LogicalCpuId::try_new(value.logical_id as u8).is_err() || value.expected_apic_id > u8::MAX as u32 { return Err(SlotError::InvalidPayload); }
    if value.cr3 == 0 || value.cr3 & 0xfff != 0 || value.cr3 >= X86_PHYS_ADDR_LIMIT { return Err(SlotError::InvalidCr3); }
    if value.stack_top == 0 || value.stack_top & 0xf != 0 || !is_canonical(value.stack_top) || !is_canonical(value.rust_entry) || value.per_cpu_ptr == 0 || value.per_cpu_ptr & 0x7 != 0 { return Err(SlotError::InvalidAddress); }
    if value.payload_checksum != 0 && value.payload_checksum != payload_checksum(value) { return Err(SlotError::ChecksumMismatch); }
    Ok(())
}
pub fn payload_checksum(value: &ApBootstrapPayload) -> u64 { let words = [value.magic, ((value.version as u64) << 32) | value.size as u64, value.topology_epoch, value.attempt_epoch, ((value.logical_id as u64) << 32) | value.expected_apic_id as u64, value.cr3, value.stack_top, value.rust_entry, value.per_cpu_ptr]; let mut hash = 0xcbf2_9ce4_8422u64; for word in words { hash ^= word; hash = hash.wrapping_mul(0x100_0000_01b3); } hash }
const fn is_canonical(value: u64) -> bool { let sign = (value >> 47) & 1; let high = value >> 48; (sign == 0 && high == 0) || (sign == 1 && high == 0xffff) }
