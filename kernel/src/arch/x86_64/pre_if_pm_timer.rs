//! R0.2B-I.3A-F.0W — pre-IF ACPI PM Timer watchdog prerequisite.
//!
//! Provides an independent, read-only time source for the future F.0E HPET
//! temporary-enable transaction. This phase never enables HPET, never writes
//! PM Timer hardware, never uses PIT/TSC/scheduler ticks as the watchdog.
//!
//! ## Liveness honesty
//!
//! F.0W has no second independent clock. Establishing that the PM Timer
//! progresses therefore uses a **diagnostic** bounded sequence of ordered
//! reads solely to reject obvious stalls. That budget is **not** a normative
//! hardware deadline. After progress is observed, all watchdog deadlines are
//! pure PM Timer tick deltas (modular, width-masked).

use crate::acpi::fadt::{
    ACPI_PM_TIMER_FREQUENCY_HZ, FadtError, PmTimerAddressSpace, PmTimerDescriptor, PmTimerWidth,
};
use crate::mm::address::DIRECT_MAP_OFFSET;

/// Diagnostic-only bound for preflight progress observation.
/// Not a watchdog deadline and must never be cited as architectural liveness time.
pub const DIAGNOSTIC_OBSERVATION_READ_BUDGET: u32 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PmTimerPrereqState {
    Uninitialized = 0,
    FadtDiscovered = 1,
    FadtValidated = 2,
    TimerDescriptorFrozen = 3,
    AccessPrepared = 4,
    WidthValidated = 5,
    FrequencyEstablished = 6,
    ProgressObserved = 7,
    WatchdogReady = 8,
    PreInitRejected = 9,
}

impl PmTimerPrereqState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Uninitialized => "Uninitialized",
            Self::FadtDiscovered => "FadtDiscovered",
            Self::FadtValidated => "FadtValidated",
            Self::TimerDescriptorFrozen => "TimerDescriptorFrozen",
            Self::AccessPrepared => "AccessPrepared",
            Self::WidthValidated => "WidthValidated",
            Self::FrequencyEstablished => "FrequencyEstablished",
            Self::ProgressObserved => "ProgressObserved",
            Self::WatchdogReady => "WatchdogReady",
            Self::PreInitRejected => "PreInitRejected",
        }
    }

    pub const fn can_advance_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Uninitialized, Self::FadtDiscovered)
                | (Self::FadtDiscovered, Self::FadtValidated)
                | (Self::FadtValidated, Self::TimerDescriptorFrozen)
                | (Self::TimerDescriptorFrozen, Self::AccessPrepared)
                | (Self::AccessPrepared, Self::WidthValidated)
                | (Self::WidthValidated, Self::FrequencyEstablished)
                | (Self::FrequencyEstablished, Self::ProgressObserved)
                | (Self::ProgressObserved, Self::WatchdogReady)
        )
    }

    pub const fn can_reject_from(self) -> bool {
        !matches!(self, Self::PreInitRejected | Self::WatchdogReady)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PmTimerError {
    Fadt(FadtError),
    AlreadyRejected,
    InvalidTransition {
        from: PmTimerPrereqState,
        to: PmTimerPrereqState,
    },
    MapFailed,
    AddressNotRepresentable,
    CounterStalled,
    WidthInvalid,
    DurationAmbiguous,
    ConversionOverflow,
    ZeroDuration,
    FaultInjected(&'static str),
}

impl PmTimerError {
    pub const fn reason(self) -> &'static str {
        match self {
            Self::Fadt(FadtError::Missing) => "fadt-absent",
            Self::Fadt(FadtError::BadSignature)
            | Self::Fadt(FadtError::Truncated)
            | Self::Fadt(FadtError::DeclaredLengthTooShort)
            | Self::Fadt(FadtError::DeclaredLengthMismatch)
            | Self::Fadt(FadtError::InvalidChecksum)
            | Self::Fadt(FadtError::UnsupportedRevision)
            | Self::Fadt(FadtError::InvalidPmTmrLen)
            | Self::Fadt(FadtError::IncompatibleFields) => "fadt-invalid",
            Self::Fadt(FadtError::NoPmTimerBlock)
            | Self::Fadt(FadtError::ZeroAddress)
            | Self::Fadt(FadtError::AddressOverflow)
            | Self::Fadt(FadtError::PortOutOfRange)
            | Self::Fadt(FadtError::AddressNotRepresentable) => "pm-address-invalid",
            Self::Fadt(FadtError::UnsupportedAddressSpace { .. })
            | Self::Fadt(FadtError::InvalidGasBitWidth)
            | Self::Fadt(FadtError::InvalidGasBitOffset)
            | Self::Fadt(FadtError::InvalidGasAccessSize) => "pm-unsupported-space",
            Self::Fadt(FadtError::LegacyExtendedConflict) => "pm-conflict",
            Self::AlreadyRejected => "already-rejected",
            Self::InvalidTransition { .. } => "invalid-transition",
            Self::MapFailed => "pm-map-failed",
            Self::AddressNotRepresentable => "address-not-representable",
            Self::CounterStalled => "pm-stalled",
            Self::WidthInvalid => "pm-width-invalid",
            Self::DurationAmbiguous => "duration-ambiguous",
            Self::ConversionOverflow => "conversion-overflow",
            Self::ZeroDuration => "zero-duration",
            Self::FaultInjected(_) => "fault-injected",
        }
    }
}

/// Pure modular elapsed ticks under the counter width.
pub fn elapsed_ticks(start: u32, end: u32, width: PmTimerWidth) -> u32 {
    let mask = width.mask();
    let s = start & mask;
    let e = end & mask;
    e.wrapping_sub(s) & mask
}

/// Mask spurious high bits for a raw hardware read.
pub fn mask_raw(raw: u32, width: PmTimerWidth) -> u32 {
    raw & width.mask()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PmDeadline {
    /// Inclusive expiry sample (masked). Expired when modular forward distance
    /// from `start` reaches `ticks`, observed via current reading.
    pub start: u32,
    pub ticks: u32,
    pub width: PmTimerWidth,
}

impl PmDeadline {
    pub fn expired_at(self, now: u32) -> bool {
        elapsed_ticks(self.start, now, self.width) >= self.ticks
    }
}

/// Compute a deadline `ticks` after `start`. Rejects zero and ambiguous spans.
pub fn deadline_after_ticks(
    start: u32,
    ticks: u32,
    width: PmTimerWidth,
) -> Result<PmDeadline, PmTimerError> {
    if ticks == 0 {
        return Err(PmTimerError::ZeroDuration);
    }
    if ticks > width.max_safe_deadline_ticks() {
        return Err(PmTimerError::DurationAmbiguous);
    }
    Ok(PmDeadline {
        start: mask_raw(start, width),
        ticks,
        width,
    })
}

/// Convert microseconds to PM timer ticks with checked arithmetic (ceil).
pub fn micros_to_ticks(micros: u64) -> Result<u32, PmTimerError> {
    if micros == 0 {
        return Ok(0);
    }
    // ticks = ceil(micros * freq / 1_000_000)
    let num = micros
        .checked_mul(ACPI_PM_TIMER_FREQUENCY_HZ)
        .ok_or(PmTimerError::ConversionOverflow)?;
    let ticks = num
        .checked_add(1_000_000 - 1)
        .ok_or(PmTimerError::ConversionOverflow)?
        / 1_000_000;
    u32::try_from(ticks).map_err(|_| PmTimerError::ConversionOverflow)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PmTimerPrereqMachine {
    state: PmTimerPrereqState,
    descriptor: Option<PmTimerDescriptor>,
    reject_reason: Option<&'static str>,
}

impl PmTimerPrereqMachine {
    pub const fn new() -> Self {
        Self {
            state: PmTimerPrereqState::Uninitialized,
            descriptor: None,
            reject_reason: None,
        }
    }

    pub const fn state(&self) -> PmTimerPrereqState {
        self.state
    }

    pub const fn descriptor(&self) -> Option<PmTimerDescriptor> {
        self.descriptor
    }

    pub const fn reject_reason(&self) -> Option<&'static str> {
        self.reject_reason
    }

    fn advance(&mut self, next: PmTimerPrereqState) -> Result<(), PmTimerError> {
        if self.state == PmTimerPrereqState::PreInitRejected {
            return Err(PmTimerError::AlreadyRejected);
        }
        if !self.state.can_advance_to(next) {
            return Err(PmTimerError::InvalidTransition {
                from: self.state,
                to: next,
            });
        }
        self.state = next;
        Ok(())
    }

    pub fn reject(&mut self, err: PmTimerError) -> PmTimerError {
        if self.state.can_reject_from() {
            self.state = PmTimerPrereqState::PreInitRejected;
            self.reject_reason = Some(err.reason());
        }
        err
    }

    pub fn on_fadt_discovered(&mut self) -> Result<(), PmTimerError> {
        self.advance(PmTimerPrereqState::FadtDiscovered)
    }

    pub fn on_fadt_validated(&mut self, descriptor: PmTimerDescriptor) -> Result<(), PmTimerError> {
        self.advance(PmTimerPrereqState::FadtValidated)?;
        self.descriptor = Some(descriptor);
        self.advance(PmTimerPrereqState::TimerDescriptorFrozen)
    }

    pub fn on_access_prepared(&mut self) -> Result<(), PmTimerError> {
        self.advance(PmTimerPrereqState::AccessPrepared)
    }

    pub fn on_width_and_frequency(&mut self) -> Result<(), PmTimerError> {
        self.advance(PmTimerPrereqState::WidthValidated)?;
        self.advance(PmTimerPrereqState::FrequencyEstablished)
    }

    pub fn on_progress_observed(&mut self) -> Result<(), PmTimerError> {
        self.advance(PmTimerPrereqState::ProgressObserved)?;
        self.advance(PmTimerPrereqState::WatchdogReady)
    }
}

/// Host-testable fake PM timer (no I/O).
#[derive(Clone, Debug)]
pub struct FakePmTimer {
    pub width: PmTimerWidth,
    pub values: heapless::Vec<u32, 16>,
    pub index: usize,
}

impl FakePmTimer {
    pub fn new(width: PmTimerWidth, values: &[u32]) -> Self {
        let mut v = heapless::Vec::new();
        for &x in values {
            let _ = v.push(x);
        }
        Self {
            width,
            values: v,
            index: 0,
        }
    }

    pub fn read_raw(&self) -> u32 {
        if self.values.is_empty() {
            return 0;
        }
        let i = core::cmp::min(self.index, self.values.len() - 1);
        self.values[i]
    }

    pub fn advance(&mut self) {
        if self.index + 1 < self.values.len() {
            self.index += 1;
        }
    }

    pub fn width(&self) -> PmTimerWidth {
        self.width
    }

    pub fn frequency_hz(&self) -> u64 {
        ACPI_PM_TIMER_FREQUENCY_HZ
    }
}

/// Observe progress with a single step+read hook (host/fake). Diagnostic budget only.
///
/// `step_and_read` is called each iteration after the initial sample; it may
/// advance a fake source and must return the next raw reading.
pub fn observe_progress_with_step(
    width: PmTimerWidth,
    diagnostic_budget: u32,
    mut step_and_read: impl FnMut() -> u32,
) -> Result<(), PmTimerError> {
    if diagnostic_budget == 0 {
        return Err(PmTimerError::CounterStalled);
    }
    let mut prev = mask_raw(step_and_read(), width);
    for _ in 0..diagnostic_budget {
        let curr = mask_raw(step_and_read(), width);
        if elapsed_ticks(prev, curr, width) > 0 {
            return Ok(());
        }
        prev = curr;
    }
    Err(PmTimerError::CounterStalled)
}

// ── Runtime (freestanding kernel) ──────────────────────────────────────

#[cfg(target_os = "none")]
mod runtime {
    use super::*;
    use crate::mm::address::PAGE_SIZE;
    use core::ptr::NonNull;
    use core::sync::atomic::{AtomicU8, Ordering};

    #[derive(Clone, Copy, Debug)]
    pub enum PmTimerAccess {
        SystemIo { port: u16 },
        SystemMemory { mapped_base: NonNull<u8> },
    }

    pub struct PreIfPmTimer {
        descriptor: PmTimerDescriptor,
        access: PmTimerAccess,
    }

    impl PreIfPmTimer {
        pub fn descriptor(&self) -> &PmTimerDescriptor {
            &self.descriptor
        }

        pub fn width(&self) -> PmTimerWidth {
            self.descriptor.width
        }

        pub fn frequency_hz(&self) -> u64 {
            ACPI_PM_TIMER_FREQUENCY_HZ
        }

        pub fn address_space_str(&self) -> &'static str {
            match self.descriptor.address_space {
                PmTimerAddressSpace::SystemIo => "SystemIO",
                PmTimerAddressSpace::SystemMemory => "SystemMemory",
            }
        }

        /// Read the PM timer value (masked to width).
        pub fn read_raw(&self) -> u32 {
            let raw = match self.access {
                PmTimerAccess::SystemIo { port } => read_pm_io(port),
                PmTimerAccess::SystemMemory { mapped_base } => read_pm_mmio(mapped_base),
            };
            mask_raw(raw, self.descriptor.width)
        }

        pub fn elapsed_ticks(&self, start: u32, end: u32) -> u32 {
            elapsed_ticks(start, end, self.descriptor.width)
        }

        pub fn deadline_after_ticks(&self, ticks: u32) -> Result<PmDeadline, PmTimerError> {
            let start = self.read_raw();
            deadline_after_ticks(start, ticks, self.descriptor.width)
        }

        pub fn expired(&self, deadline: PmDeadline) -> bool {
            deadline.expired_at(self.read_raw())
        }
    }

    fn read_pm_io(port: u16) -> u32 {
        // SAFETY: port is a firmware-validated ACPI PM_TMR I/O address;
        // F.0W performs a single 32-bit read and never writes the port.
        // Ownership is BSP pre-IF exclusive; lifetime is the frozen descriptor.
        let value: u32;
        // SAFETY: `inl %dx, %eax` -- privileged op; operands/options declare the effects.
        unsafe {
            // AT&T: inl %dx, %eax — 32-bit I/O read from firmware PM_TMR port.
            core::arch::asm!(
                "inl %dx, %eax",
                in("dx") port,
                out("eax") value,
                options(nostack, preserves_flags, att_syntax)
            );
        }
        value
    }

    fn read_pm_mmio(base: NonNull<u8>) -> u32 {
        let addr = base.as_ptr() as *const u32;
        // SAFETY: mapped_base was produced by map_pm_mmio for this descriptor;
        // the mapping is NX/supervisor/UC, 4-byte aligned register; volatile
        // load; no mutable alias; BSP pre-IF only.
        unsafe { core::ptr::read_volatile(addr) }
    }

    fn map_pm_mmio(phys: u64) -> Result<NonNull<u8>, PmTimerError> {
        let page_start = phys & !0xFFF;
        let page_end = phys
            .checked_add(4)
            .ok_or(PmTimerError::AddressNotRepresentable)?
            .checked_add(0xFFF)
            .ok_or(PmTimerError::AddressNotRepresentable)?
            & !0xFFF;
        let pages = ((page_end - page_start) / PAGE_SIZE) as u32;
        if pages == 0 || pages > 2 {
            return Err(PmTimerError::MapFailed);
        }
        crate::mm::map_hpet_mmio_pages(page_start, pages).map_err(|_| PmTimerError::MapFailed)?;
        for i in 0..pages {
            let virt = page_start
                .checked_add(i as u64 * PAGE_SIZE)
                .ok_or(PmTimerError::AddressNotRepresentable)?
                .checked_add(DIRECT_MAP_OFFSET)
                .ok_or(PmTimerError::AddressNotRepresentable)?;
            // SAFETY: invlpg on kernel page just mapped.
            unsafe {
                core::arch::asm!("invlpg [{}]", in(reg) virt, options(nostack, preserves_flags));
            }
        }
        let virt = phys
            .checked_add(DIRECT_MAP_OFFSET)
            .ok_or(PmTimerError::AddressNotRepresentable)?;
        let _ = usize::try_from(virt).map_err(|_| PmTimerError::AddressNotRepresentable)?;
        NonNull::new(virt as *mut u8).ok_or(PmTimerError::MapFailed)
    }

    static PREREQ_STATE: AtomicU8 = AtomicU8::new(PmTimerPrereqState::Uninitialized as u8);

    pub fn current_state() -> PmTimerPrereqState {
        match PREREQ_STATE.load(Ordering::Acquire) {
            0 => PmTimerPrereqState::Uninitialized,
            1 => PmTimerPrereqState::FadtDiscovered,
            2 => PmTimerPrereqState::FadtValidated,
            3 => PmTimerPrereqState::TimerDescriptorFrozen,
            4 => PmTimerPrereqState::AccessPrepared,
            5 => PmTimerPrereqState::WidthValidated,
            6 => PmTimerPrereqState::FrequencyEstablished,
            7 => PmTimerPrereqState::ProgressObserved,
            8 => PmTimerPrereqState::WatchdogReady,
            _ => PmTimerPrereqState::PreInitRejected,
        }
    }

    fn store_state(state: PmTimerPrereqState) {
        PREREQ_STATE.store(state as u8, Ordering::Release);
    }

    pub fn establish_from_descriptor(
        descriptor: PmTimerDescriptor,
    ) -> Result<PreIfPmTimer, PmTimerError> {
        let mut machine = PmTimerPrereqMachine::new();

        #[cfg(feature = "r02b-i3af0w-fadt-absent")]
        {
            let err = machine.reject(PmTimerError::FaultInjected("fadt-absent"));
            store_state(PmTimerPrereqState::PreInitRejected);
            crate::serial_println!("[R02BI3AF0W] watchdog rejected reason={}", err.reason());
            crate::serial_println!("[R02BI3AF0W] BSP-only before INIT");
            return Err(err);
        }

        #[cfg(feature = "r02b-i3af0w-fadt-invalid")]
        {
            let err = machine.reject(PmTimerError::FaultInjected("fadt-invalid"));
            store_state(PmTimerPrereqState::PreInitRejected);
            crate::serial_println!("[R02BI3AF0W] watchdog rejected reason={}", err.reason());
            crate::serial_println!("[R02BI3AF0W] BSP-only before INIT");
            return Err(err);
        }

        #[cfg(feature = "r02b-i3af0w-pm-address-invalid")]
        {
            let err = machine.reject(PmTimerError::FaultInjected("pm-address-invalid"));
            store_state(PmTimerPrereqState::PreInitRejected);
            crate::serial_println!("[R02BI3AF0W] watchdog rejected reason={}", err.reason());
            crate::serial_println!("[R02BI3AF0W] BSP-only before INIT");
            return Err(err);
        }

        #[cfg(feature = "r02b-i3af0w-pm-unsupported-space")]
        {
            let err = machine.reject(PmTimerError::FaultInjected("pm-unsupported-space"));
            store_state(PmTimerPrereqState::PreInitRejected);
            crate::serial_println!("[R02BI3AF0W] watchdog rejected reason={}", err.reason());
            crate::serial_println!("[R02BI3AF0W] BSP-only before INIT");
            return Err(err);
        }

        #[cfg(feature = "r02b-i3af0w-pm-conflict")]
        {
            let err = machine.reject(PmTimerError::FaultInjected("pm-conflict"));
            store_state(PmTimerPrereqState::PreInitRejected);
            crate::serial_println!("[R02BI3AF0W] watchdog rejected reason={}", err.reason());
            crate::serial_println!("[R02BI3AF0W] BSP-only before INIT");
            return Err(err);
        }

        #[cfg(feature = "r02b-i3af0w-pm-width-invalid")]
        {
            let err = machine.reject(PmTimerError::WidthInvalid);
            store_state(PmTimerPrereqState::PreInitRejected);
            crate::serial_println!("[R02BI3AF0W] watchdog rejected reason={}", err.reason());
            crate::serial_println!("[R02BI3AF0W] BSP-only before INIT");
            return Err(err);
        }

        if let Err(e) = machine.on_fadt_discovered() {
            store_state(PmTimerPrereqState::PreInitRejected);
            return Err(e);
        }
        store_state(PmTimerPrereqState::FadtDiscovered);

        if let Err(e) = machine.on_fadt_validated(descriptor) {
            let e = machine.reject(e);
            store_state(PmTimerPrereqState::PreInitRejected);
            crate::serial_println!("[R02BI3AF0W] watchdog rejected reason={}", e.reason());
            crate::serial_println!("[R02BI3AF0W] BSP-only before INIT");
            return Err(e);
        }
        store_state(PmTimerPrereqState::TimerDescriptorFrozen);
        crate::serial_println!("[R02BI3AF0W] FADT validated");
        crate::serial_println!(
            "[R02BI3AF0W] PM timer descriptor validated address_space={} width={} frequency_hz={} state={}",
            match descriptor.address_space {
                PmTimerAddressSpace::SystemIo => "SystemIO",
                PmTimerAddressSpace::SystemMemory => "SystemMemory",
            },
            descriptor.width.bits(),
            ACPI_PM_TIMER_FREQUENCY_HZ,
            PmTimerPrereqState::TimerDescriptorFrozen.as_str()
        );

        #[cfg(feature = "r02b-i3af0w-pm-map-failed")]
        {
            let err = machine.reject(PmTimerError::MapFailed);
            store_state(PmTimerPrereqState::PreInitRejected);
            crate::serial_println!("[R02BI3AF0W] watchdog rejected reason={}", err.reason());
            crate::serial_println!("[R02BI3AF0W] BSP-only before INIT");
            return Err(err);
        }

        let access = match descriptor.address_space {
            PmTimerAddressSpace::SystemIo => {
                let port = match u16::try_from(descriptor.address) {
                    Ok(p) => p,
                    Err(_) => {
                        let e = machine.reject(PmTimerError::AddressNotRepresentable);
                        store_state(PmTimerPrereqState::PreInitRejected);
                        crate::serial_println!(
                            "[R02BI3AF0W] watchdog rejected reason={}",
                            e.reason()
                        );
                        crate::serial_println!("[R02BI3AF0W] BSP-only before INIT");
                        return Err(e);
                    }
                };
                PmTimerAccess::SystemIo { port }
            }
            PmTimerAddressSpace::SystemMemory => match map_pm_mmio(descriptor.address) {
                Ok(ptr) => PmTimerAccess::SystemMemory { mapped_base: ptr },
                Err(e) => {
                    let e = machine.reject(e);
                    store_state(PmTimerPrereqState::PreInitRejected);
                    crate::serial_println!("[R02BI3AF0W] watchdog rejected reason={}", e.reason());
                    crate::serial_println!("[R02BI3AF0W] BSP-only before INIT");
                    return Err(e);
                }
            },
        };

        if let Err(e) = machine.on_access_prepared() {
            let e = machine.reject(e);
            store_state(PmTimerPrereqState::PreInitRejected);
            return Err(e);
        }
        store_state(PmTimerPrereqState::AccessPrepared);
        crate::serial_println!("[R02BI3AF0W] PM timer access prepared");

        // Width already frozen from FADT; re-validate mask geometry.
        if descriptor.width.bits() != 24 && descriptor.width.bits() != 32 {
            let e = machine.reject(PmTimerError::WidthInvalid);
            store_state(PmTimerPrereqState::PreInitRejected);
            crate::serial_println!("[R02BI3AF0W] watchdog rejected reason={}", e.reason());
            crate::serial_println!("[R02BI3AF0W] BSP-only before INIT");
            return Err(e);
        }
        if let Err(e) = machine.on_width_and_frequency() {
            let e = machine.reject(e);
            store_state(PmTimerPrereqState::PreInitRejected);
            return Err(e);
        }
        store_state(PmTimerPrereqState::FrequencyEstablished);
        crate::serial_println!("[R02BI3AF0W] PM timer width validated");

        let timer = PreIfPmTimer { descriptor, access };

        #[cfg(feature = "r02b-i3af0w-pm-stalled")]
        {
            let _ = &timer;
            let err = machine.reject(PmTimerError::CounterStalled);
            store_state(PmTimerPrereqState::PreInitRejected);
            crate::serial_println!("[R02BI3AF0W] watchdog rejected reason={}", err.reason());
            crate::serial_println!("[R02BI3AF0W] BSP-only before INIT");
            return Err(err);
        }

        // Diagnostic progress observation — not a hardware timeout.
        let mut prev = timer.read_raw();
        let mut progressed = false;
        for _ in 0..DIAGNOSTIC_OBSERVATION_READ_BUDGET {
            let curr = timer.read_raw();
            if timer.elapsed_ticks(prev, curr) > 0 {
                progressed = true;
                break;
            }
            prev = curr;
        }
        if !progressed {
            let e = machine.reject(PmTimerError::CounterStalled);
            store_state(PmTimerPrereqState::PreInitRejected);
            crate::serial_println!("[R02BI3AF0W] watchdog rejected reason={}", e.reason());
            crate::serial_println!("[R02BI3AF0W] BSP-only before INIT");
            return Err(e);
        }

        if let Err(e) = machine.on_progress_observed() {
            let e = machine.reject(e);
            store_state(PmTimerPrereqState::PreInitRejected);
            return Err(e);
        }
        store_state(PmTimerPrereqState::WatchdogReady);
        crate::serial_println!("[R02BI3AF0W] PM timer progress observed");
        crate::serial_println!(
            "[R02BI3AF0W] PM timer watchdog ready address_space={} width={} frequency_hz={} state={}",
            timer.address_space_str(),
            timer.width().bits(),
            timer.frequency_hz(),
            PmTimerPrereqState::WatchdogReady.as_str()
        );
        crate::serial_println!("[R02BI3AF0W] prerequisite protocol passed");
        // Address only under feature-gated F.0W path.
        crate::serial_println!("[R02BI3AF0W] PM timer address={:#x}", descriptor.address);

        Ok(timer)
    }
}

#[cfg(target_os = "none")]
#[allow(unused_imports)]
pub use runtime::{PreIfPmTimer, current_state, establish_from_descriptor};

pub fn validate_fadt_bytes(bytes: &[u8]) -> Result<PmTimerDescriptor, PmTimerError> {
    crate::acpi::fadt::parse_fadt_pm_timer(bytes).map_err(PmTimerError::Fadt)
}
