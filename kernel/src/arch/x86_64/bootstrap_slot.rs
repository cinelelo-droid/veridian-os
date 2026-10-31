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
        // Publish Failed then Quarantined with Release. AP advances use
        // compare_exchange against expected live stages, so either terminal
        // value rejects late SchedulerReady→Online (and all other AP CAS).
        self.state
            .store(ApBootstrapState::Failed as u32, Ordering::Release);
        self.state
            .store(ApBootstrapState::Quarantined as u32, Ordering::Release);
    }

    /// True when the slot is in a terminal failure/quarantine state.
    pub fn is_terminal(&self) -> bool {
        matches!(
            self.state(),
            ApBootstrapState::Failed | ApBootstrapState::Quarantined
        )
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
