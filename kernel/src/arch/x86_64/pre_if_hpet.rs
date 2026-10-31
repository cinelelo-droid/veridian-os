//! R0.2B-I.3A-F.0 — pre-interrupt HPET calibration prerequisite.
//!
//! Establishes a read-only HPET calibration *source* candidate:
//! ACPI discovery → immutable descriptor → narrow MMIO map → capability
//! validation → firmware-enabled counter observation.
//!
//! This phase deliberately does **not**:
//! - calibrate TSC frequency
//! - write any HPET register
//! - enable a disabled main counter
//! - use PIT
//! - publish AP slots or issue INIT/SIPI
//!
//! ## Writable page-table flag limitation
//!
//! The VMM mapper currently requires `WRITABLE` for MMIO pages (same pattern as
//! LAPIC/IOAPIC). F.0 sets that flag only because the API cannot express
//! read-only MMIO. **No HPET write is performed by this module.**

use crate::acpi::hpet::{HPET_REGISTER_SPAN, HpetDescriptor, HpetTableError};
use crate::mm::address::DIRECT_MAP_OFFSET;

/// Register offsets relative to the HPET base (IA-PC HPET specification).
const REG_GENERAL_CAPABILITIES: u64 = 0x00;
const REG_GENERAL_CONFIGURATION: u64 = 0x10;
const REG_MAIN_COUNTER: u64 = 0xF0;

/// ENABLE_CNF bit in General Configuration.
const CFG_ENABLE: u64 = 1 << 0;

/// Maximum representable counter period (femtoseconds). HPET periods are
/// typically ~10^5–10^6 fs; reject pathological values that would overflow
/// later calibration arithmetic when multiplied by a u64 delta.
pub const MAX_COUNTER_PERIOD_FS: u32 = 0x05F5_E100; // 100_000_000 fs = 100 ns

/// Diagnostic-only bound for ordered counter reads. This is **not** a
/// normative hardware deadline and must never be treated as proof of
/// real-time liveness. F.0 cannot measure independent hardware time without
/// the TSC frequency that F.0 is a prerequisite for.
pub const DIAGNOSTIC_OBSERVATION_READ_BUDGET: u32 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CounterWidth {
    Bits32,
    Bits64,
}

impl CounterWidth {
    pub const fn bits(self) -> u8 {
        match self {
            Self::Bits32 => 32,
            Self::Bits64 => 64,
        }
    }

    pub const fn mask(self) -> u64 {
        match self {
            Self::Bits32 => u32::MAX as u64,
            Self::Bits64 => u64::MAX,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CounterObservation {
    /// Modular forward progress under the counter width.
    Progressed { delta: u64 },
    /// Identical consecutive values (no architectural time bound attached).
    Stalled,
    /// Apparent regression that is not a single modular wrap.
    Backwards,
    /// Single modular wrap (high → low within width).
    ValidWrap { delta: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HpetPrereqState {
    Uninitialized = 0,
    TableDiscovered = 1,
    TableValidated = 2,
    DescriptorFrozen = 3,
    MmioMapped = 4,
    CapabilitiesValidated = 5,
    CounterConfiguredByFirmware = 6,
    CounterObserved = 7,
    CandidateReady = 8,
    PreInitRejected = 9,
}

impl HpetPrereqState {
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Uninitialized),
            1 => Some(Self::TableDiscovered),
            2 => Some(Self::TableValidated),
            3 => Some(Self::DescriptorFrozen),
            4 => Some(Self::MmioMapped),
            5 => Some(Self::CapabilitiesValidated),
            6 => Some(Self::CounterConfiguredByFirmware),
            7 => Some(Self::CounterObserved),
            8 => Some(Self::CandidateReady),
            9 => Some(Self::PreInitRejected),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Uninitialized => "Uninitialized",
            Self::TableDiscovered => "TableDiscovered",
            Self::TableValidated => "TableValidated",
            Self::DescriptorFrozen => "DescriptorFrozen",
            Self::MmioMapped => "MmioMapped",
            Self::CapabilitiesValidated => "CapabilitiesValidated",
            Self::CounterConfiguredByFirmware => "CounterConfiguredByFirmware",
            Self::CounterObserved => "CounterObserved",
            Self::CandidateReady => "CandidateReady",
            Self::PreInitRejected => "PreInitRejected",
        }
    }

    /// Strict forward transition; no skips and no regression except to reject.
    pub const fn can_advance_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Uninitialized, Self::TableDiscovered)
                | (Self::TableDiscovered, Self::TableValidated)
                | (Self::TableValidated, Self::DescriptorFrozen)
                | (Self::DescriptorFrozen, Self::MmioMapped)
                | (Self::MmioMapped, Self::CapabilitiesValidated)
                | (
                    Self::CapabilitiesValidated,
                    Self::CounterConfiguredByFirmware
                )
                | (Self::CounterConfiguredByFirmware, Self::CounterObserved)
                | (Self::CounterObserved, Self::CandidateReady)
        )
    }

    pub const fn can_reject_from(self) -> bool {
        !matches!(self, Self::PreInitRejected | Self::CandidateReady)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HpetPrereqError {
    Table(HpetTableError),
    AlreadyRejected,
    InvalidTransition {
        from: HpetPrereqState,
        to: HpetPrereqState,
    },
    MmioMapFailed,
    AddressNotRepresentable,
    PeriodZero,
    PeriodOutOfRange,
    CounterDisabledByFirmware,
    CounterStalled,
    CounterInconsistent,
    CapabilitiesIncompatible,
    FaultInjected(&'static str),
}

impl HpetPrereqError {
    pub const fn reason(self) -> &'static str {
        match self {
            Self::Table(HpetTableError::Missing) => "hpet-absent",
            Self::Table(HpetTableError::BadSignature)
            | Self::Table(HpetTableError::Truncated)
            | Self::Table(HpetTableError::DeclaredLengthTooShort)
            | Self::Table(HpetTableError::DeclaredLengthMismatch)
            | Self::Table(HpetTableError::InvalidChecksum)
            | Self::Table(HpetTableError::UnsupportedRevision)
            | Self::Table(HpetTableError::ZeroAddress)
            | Self::Table(HpetTableError::AddressOverflow)
            | Self::Table(HpetTableError::UnsupportedAddressSpace { .. })
            | Self::Table(HpetTableError::InvalidGasBitWidth)
            | Self::Table(HpetTableError::InvalidGasBitOffset)
            | Self::Table(HpetTableError::InvalidGasAccessSize)
            | Self::Table(HpetTableError::AddressNotRepresentable)
            | Self::Table(HpetTableError::IncompatibleFields) => "hpet-table-invalid",
            Self::AlreadyRejected => "already-rejected",
            Self::InvalidTransition { .. } => "invalid-transition",
            Self::MmioMapFailed => "hpet-mmio-map-failed",
            Self::AddressNotRepresentable => "address-not-representable",
            Self::PeriodZero => "hpet-period-zero",
            Self::PeriodOutOfRange => "hpet-period-out-of-range",
            Self::CounterDisabledByFirmware => "hpet-disabled",
            Self::CounterStalled => "hpet-counter-stalled",
            Self::CounterInconsistent => "hpet-counter-inconsistent",
            Self::CapabilitiesIncompatible => "hpet-capabilities-incompatible",
            Self::FaultInjected(_) => "fault-injected",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HpetCapabilities {
    pub counter_period_fs: u32,
    pub counter_bits: CounterWidth,
    pub vendor_id: u16,
    pub hardware_revision: u8,
    pub comparator_count: u8,
    pub legacy_replacement_capable: bool,
}

/// Decode General Capabilities and ID (read-only architectural fields).
pub fn parse_capabilities(reg: u64) -> Result<HpetCapabilities, HpetPrereqError> {
    let hardware_revision = (reg & 0xFF) as u8;
    let comparator_count = ((reg >> 8) & 0x1F) as u8;
    let counter_bits = if (reg & (1 << 13)) != 0 {
        CounterWidth::Bits64
    } else {
        CounterWidth::Bits32
    };
    let legacy_replacement_capable = (reg & (1 << 15)) != 0;
    let vendor_id = ((reg >> 16) & 0xFFFF) as u16;
    let period = (reg >> 32) as u32;

    if hardware_revision == 0 || vendor_id == 0 {
        return Err(HpetPrereqError::CapabilitiesIncompatible);
    }
    if period == 0 {
        return Err(HpetPrereqError::PeriodZero);
    }
    if period > MAX_COUNTER_PERIOD_FS {
        return Err(HpetPrereqError::PeriodOutOfRange);
    }

    Ok(HpetCapabilities {
        counter_period_fs: period,
        counter_bits,
        vendor_id,
        hardware_revision,
        comparator_count,
        legacy_replacement_capable,
    })
}

/// Decode General Configuration: returns true when ENABLE_CNF is set.
///
/// F.0 never writes this register. A disabled counter is a hard reject.
pub fn parse_config_enabled(reg: u64) -> bool {
    (reg & CFG_ENABLE) != 0
}

/// Pure modular observation of two ordered counter samples.
pub fn observe_counter_pair(
    previous: u64,
    current: u64,
    width: CounterWidth,
) -> CounterObservation {
    let mask = width.mask();
    let prev = previous & mask;
    let curr = current & mask;
    if prev == curr {
        return CounterObservation::Stalled;
    }
    // Forward delta under modular arithmetic of the counter width.
    let delta = curr.wrapping_sub(prev) & mask;
    // A single wrap is indistinguishable from forward progress under modular
    // subtraction; ValidWrap is reported when current < previous in the
    // unsigned domain (the only visible wrap signature without a third sample).
    if curr < prev {
        CounterObservation::ValidWrap { delta }
    } else {
        CounterObservation::Progressed { delta }
    }
}

/// PTE flag bits required for the narrow HPET MMIO mapping (host-testable).
///
/// Layout matches `PageFlags` in `mm/vmm.rs`:
/// PRESENT|WRITABLE|WRITE_THROUGH|NO_CACHE|NO_EXECUTE; USER clear (supervisor-only).
/// WRITABLE is an API limitation of the page-table mapper (see module docs).
pub const HPET_MMIO_PTE_PRESENT: u64 = 1 << 0;
pub const HPET_MMIO_PTE_WRITABLE: u64 = 1 << 1;
pub const HPET_MMIO_PTE_USER: u64 = 1 << 2;
pub const HPET_MMIO_PTE_WRITE_THROUGH: u64 = 1 << 3;
pub const HPET_MMIO_PTE_NO_CACHE: u64 = 1 << 4;
pub const HPET_MMIO_PTE_NO_EXECUTE: u64 = 1u64 << 63;

pub const fn hpet_mmio_pte_bits() -> u64 {
    HPET_MMIO_PTE_PRESENT
        | HPET_MMIO_PTE_WRITABLE
        | HPET_MMIO_PTE_WRITE_THROUGH
        | HPET_MMIO_PTE_NO_CACHE
        | HPET_MMIO_PTE_NO_EXECUTE
}

pub const fn hpet_mmio_is_supervisor_only(bits: u64) -> bool {
    bits & HPET_MMIO_PTE_USER == 0
}

pub const fn hpet_mmio_has_nx(bits: u64) -> bool {
    bits & HPET_MMIO_PTE_NO_EXECUTE != 0
}

#[cfg(target_os = "none")]
pub fn hpet_mmio_page_flags() -> crate::mm::vmm::PageFlags {
    use crate::mm::vmm::PageFlags;
    PageFlags::PRESENT
        | PageFlags::WRITABLE
        | PageFlags::NO_CACHE
        | PageFlags::WRITE_THROUGH
        | PageFlags::NO_EXECUTE
}

/// Pure geometry for the minimal F.0 register window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HpetMmioGeometry {
    pub phys_base: u64,
    pub page_start: u64,
    pub page_count: u32,
    pub register_span: u64,
}

impl HpetMmioGeometry {
    pub fn from_descriptor(desc: &HpetDescriptor) -> Result<Self, HpetPrereqError> {
        let page_count = desc.mapping_page_count().map_err(HpetPrereqError::Table)?;
        Ok(Self {
            phys_base: desc.physical_address,
            page_start: desc.mapping_page_start(),
            page_count,
            register_span: HPET_REGISTER_SPAN,
        })
    }

    /// Virtual address of `phys` under DIRECT_MAP_OFFSET, checked.
    pub fn virt_for_phys(phys: u64) -> Result<u64, HpetPrereqError> {
        let virt = phys
            .checked_add(DIRECT_MAP_OFFSET)
            .ok_or(HpetPrereqError::AddressNotRepresentable)?;
        // Must fit in usize for pointer formation on the target.
        if usize::try_from(virt).is_err() {
            return Err(HpetPrereqError::AddressNotRepresentable);
        }
        Ok(virt)
    }
}

/// Read-only counter source used by the future I.3A-F calibration phase.
pub trait HpetCounterSource {
    fn counter_period_fs(&self) -> u32;
    fn counter_bits(&self) -> CounterWidth;
    fn read_counter(&self) -> u64;
}

/// Host/fake counter for deterministic tests (no MMIO).
#[derive(Clone, Debug)]
pub struct FakeHpetCounter {
    pub period_fs: u32,
    pub width: CounterWidth,
    pub values: heapless::Vec<u64, 16>,
    pub index: usize,
}

impl FakeHpetCounter {
    pub fn new(period_fs: u32, width: CounterWidth, values: &[u64]) -> Self {
        let mut v = heapless::Vec::new();
        for &x in values {
            let _ = v.push(x);
        }
        Self {
            period_fs,
            width,
            values: v,
            index: 0,
        }
    }
}

impl HpetCounterSource for FakeHpetCounter {
    fn counter_period_fs(&self) -> u32 {
        self.period_fs
    }
    fn counter_bits(&self) -> CounterWidth {
        self.width
    }
    fn read_counter(&self) -> u64 {
        // SAFETY: host-only fixture; index is bounded by values length.
        if self.values.is_empty() {
            return 0;
        }
        let i = core::cmp::min(self.index, self.values.len() - 1);
        self.values[i]
    }
}

impl FakeHpetCounter {
    pub fn advance(&mut self) {
        if self.index + 1 < self.values.len() {
            self.index += 1;
        }
    }
}

/// Observe progression using ordered reads against a counter source.
///
/// `diagnostic_budget` bounds the number of read pairs solely to prevent
/// infinite spin in diagnostics/fault fixtures. It is **not** an architectural
/// deadline and does not claim independent hardware time.
pub fn observe_progression_diagnostic(
    source: &mut impl HpetCounterSource,
    diagnostic_budget: u32,
) -> Result<CounterObservation, HpetPrereqError> {
    if diagnostic_budget == 0 {
        return Err(HpetPrereqError::CounterStalled);
    }
    let width = source.counter_bits();
    let mut prev = source.read_counter() & width.mask();
    for _ in 0..diagnostic_budget {
        // Allow fakes to advance between ordered reads.
        // Real MMIO sources ignore this hook (read_counter is pure MMIO).
        let curr = source.read_counter() & width.mask();
        let obs = observe_counter_pair(prev, curr, width);
        match obs {
            CounterObservation::Progressed { .. } | CounterObservation::ValidWrap { .. } => {
                return Ok(obs);
            }
            CounterObservation::Stalled => {
                prev = curr;
                continue;
            }
            CounterObservation::Backwards => return Err(HpetPrereqError::CounterInconsistent),
        }
    }
    Err(HpetPrereqError::CounterStalled)
}

/// Variant for fakes that must step between reads.
pub fn observe_progression_with_step<F>(
    source: &mut FakeHpetCounter,
    diagnostic_budget: u32,
    mut step: F,
) -> Result<CounterObservation, HpetPrereqError>
where
    F: FnMut(&mut FakeHpetCounter),
{
    if diagnostic_budget == 0 {
        return Err(HpetPrereqError::CounterStalled);
    }
    let width = source.counter_bits();
    let mut prev = source.read_counter() & width.mask();
    for _ in 0..diagnostic_budget {
        step(source);
        let curr = source.read_counter() & width.mask();
        let obs = observe_counter_pair(prev, curr, width);
        match obs {
            CounterObservation::Progressed { .. } | CounterObservation::ValidWrap { .. } => {
                return Ok(obs);
            }
            CounterObservation::Stalled => {
                prev = curr;
            }
            CounterObservation::Backwards => return Err(HpetPrereqError::CounterInconsistent),
        }
    }
    Err(HpetPrereqError::CounterStalled)
}

/// Pure state machine driver used by host tests and the runtime path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HpetPrereqMachine {
    state: HpetPrereqState,
    descriptor: Option<HpetDescriptor>,
    capabilities: Option<HpetCapabilities>,
    reject_reason: Option<&'static str>,
}

impl HpetPrereqMachine {
    pub const fn new() -> Self {
        Self {
            state: HpetPrereqState::Uninitialized,
            descriptor: None,
            capabilities: None,
            reject_reason: None,
        }
    }

    pub const fn state(&self) -> HpetPrereqState {
        self.state
    }

    pub const fn descriptor(&self) -> Option<HpetDescriptor> {
        self.descriptor
    }

    pub const fn capabilities(&self) -> Option<HpetCapabilities> {
        self.capabilities
    }

    pub const fn reject_reason(&self) -> Option<&'static str> {
        self.reject_reason
    }

    fn advance(&mut self, next: HpetPrereqState) -> Result<(), HpetPrereqError> {
        if self.state == HpetPrereqState::PreInitRejected {
            return Err(HpetPrereqError::AlreadyRejected);
        }
        if !self.state.can_advance_to(next) {
            return Err(HpetPrereqError::InvalidTransition {
                from: self.state,
                to: next,
            });
        }
        self.state = next;
        Ok(())
    }

    pub fn reject(&mut self, err: HpetPrereqError) -> HpetPrereqError {
        if self.state.can_reject_from() {
            self.state = HpetPrereqState::PreInitRejected;
            self.reject_reason = Some(err.reason());
            // Drop any partial capability publication; descriptor may remain
            // for diagnostics but is not usable after reject.
            self.capabilities = None;
        }
        err
    }

    pub fn on_table_discovered(&mut self) -> Result<(), HpetPrereqError> {
        self.advance(HpetPrereqState::TableDiscovered)
    }

    pub fn on_table_validated(
        &mut self,
        descriptor: HpetDescriptor,
    ) -> Result<(), HpetPrereqError> {
        self.advance(HpetPrereqState::TableValidated)?;
        self.descriptor = Some(descriptor);
        self.advance(HpetPrereqState::DescriptorFrozen)
    }

    pub fn on_mmio_mapped(&mut self) -> Result<(), HpetPrereqError> {
        self.advance(HpetPrereqState::MmioMapped)
    }

    pub fn on_capabilities(
        &mut self,
        caps: HpetCapabilities,
        enabled: bool,
    ) -> Result<(), HpetPrereqError> {
        self.advance(HpetPrereqState::CapabilitiesValidated)?;
        self.capabilities = Some(caps);
        if !enabled {
            return Err(self.reject(HpetPrereqError::CounterDisabledByFirmware));
        }
        self.advance(HpetPrereqState::CounterConfiguredByFirmware)
    }

    pub fn on_counter_observed(&mut self) -> Result<(), HpetPrereqError> {
        self.advance(HpetPrereqState::CounterObserved)?;
        self.advance(HpetPrereqState::CandidateReady)
    }
}

#[cfg(target_os = "none")]
mod runtime {
    use super::*;
    use crate::mm::address::PAGE_SIZE;
    use core::ptr::NonNull;
    use core::sync::atomic::{AtomicU8, Ordering};

    /// Runtime read-only HPET calibration source after a successful F.0 path.
    pub struct PreIfHpet {
        descriptor: HpetDescriptor,
        capabilities: HpetCapabilities,
        /// Virtual base of the HPET register block (not necessarily page-aligned
        /// relative offset already applied: points at physical_address mapping).
        mapped_base: NonNull<u8>,
        page_count: u32,
        /// Exclusive offset bound from physical base for allowed MMIO access.
        mapped_span: u64,
    }

    impl PreIfHpet {
        pub fn descriptor(&self) -> &HpetDescriptor {
            &self.descriptor
        }

        pub fn capabilities(&self) -> &HpetCapabilities {
            &self.capabilities
        }

        pub fn mapped_page_count(&self) -> u32 {
            self.page_count
        }

        /// Volatile read of a naturally aligned 64-bit register at `offset`.
        ///
        /// # Safety contract (documented for the unsafe inventory)
        /// - `mapped_base` was produced by [`map_hpet_mmio`] for this descriptor
        /// - `offset + 8 <= HPET_REGISTER_SPAN`
        /// - offset is 8-byte aligned
        /// - mapping is live for the lifetime of `self`
        /// - no mutable alias of the MMIO window exists in this phase
        fn read_u64_reg(&self, offset: u64) -> u64 {
            debug_assert!(offset % 8 == 0);
            debug_assert!(
                offset
                    .checked_add(8)
                    .map(|e| e <= self.mapped_span)
                    .unwrap_or(false)
            );
            // SAFETY: `offset` is bounded by the `mapped_span` check above; `mapped_base` is the mapped HPET window.
            let addr = unsafe { self.mapped_base.as_ptr().add(offset as usize) as *const u64 };
            // SAFETY: see method contract; volatile prevents the compiler from
            // eliding or reordering the MMIO load relative to surrounding code
            // without an explicit barrier (ordering among HPET reads is sequential
            // in this single-threaded pre-IF BSP path).
            unsafe { core::ptr::read_volatile(addr) }
        }

        /// Volatile store of a 64-bit HPET register. F.0E only writes offset 0x10.
        fn write_u64_reg(&self, offset: u64, value: u64) {
            debug_assert!(offset % 8 == 0);
            debug_assert!(
                offset
                    .checked_add(8)
                    .map(|e| e <= self.mapped_span)
                    .unwrap_or(false)
            );
            // SAFETY: `offset` is bounded by the `mapped_span` check above; `mapped_base` is the mapped HPET window.
            let addr = unsafe { self.mapped_base.as_ptr().add(offset as usize) as *mut u64 };
            // SAFETY: mapped_base is the F.0/F.0E HPET window; callers restrict
            // stores to General Configuration (0x10); BSP pre-IF exclusive; no
            // concurrent alias; volatile store for MMIO.
            unsafe { core::ptr::write_volatile(addr, value) }
        }

        pub fn read_capabilities_reg(&self) -> u64 {
            self.read_u64_reg(REG_GENERAL_CAPABILITIES)
        }

        pub fn read_config_reg(&self) -> u64 {
            self.read_u64_reg(REG_GENERAL_CONFIGURATION)
        }

        pub fn write_config_reg(&self, value: u64) {
            self.write_u64_reg(REG_GENERAL_CONFIGURATION, value)
        }

        pub fn read_main_counter_reg(&self) -> u64 {
            self.read_u64_reg(REG_MAIN_COUNTER)
        }

        pub fn read_timer_config_reg(&self, timer: u8) -> u64 {
            let offset = 0x100u64 + (timer as u64) * 0x20;
            self.read_u64_reg(offset)
        }

        pub fn mapped_span(&self) -> u64 {
            self.mapped_span
        }

        pub fn timer_count(&self) -> u8 {
            // NUM_TIM_CAP + 1 per IA-PC HPET.
            self.capabilities.comparator_count.saturating_add(1).min(32)
        }
    }

    impl HpetCounterSource for PreIfHpet {
        fn counter_period_fs(&self) -> u32 {
            self.capabilities.counter_period_fs
        }
        fn counter_bits(&self) -> CounterWidth {
            self.capabilities.counter_bits
        }
        fn read_counter(&self) -> u64 {
            self.read_main_counter_reg() & self.capabilities.counter_bits.mask()
        }
    }

    static PREREQ_STATE: AtomicU8 = AtomicU8::new(HpetPrereqState::Uninitialized as u8);

    pub fn current_state() -> HpetPrereqState {
        HpetPrereqState::from_u8(PREREQ_STATE.load(Ordering::Acquire))
            .unwrap_or(HpetPrereqState::PreInitRejected)
    }

    fn store_state(state: HpetPrereqState) {
        PREREQ_STATE.store(state as u8, Ordering::Release);
    }

    /// Map the minimal HPET MMIO window with the required flags and flush TLB
    /// entries before any register access.
    ///
    /// Does not expand the RAM direct map; maps only the pages covering the F.0
    /// register span at `DIRECT_MAP_OFFSET + phys`, matching LAPIC/IOAPIC style.
    pub fn map_hpet_mmio(desc: &HpetDescriptor) -> Result<(NonNull<u8>, u32), HpetPrereqError> {
        let geo = HpetMmioGeometry::from_descriptor(desc)?;

        // Reject if any page's virtual address is not representable.
        for i in 0..geo.page_count {
            let phys = geo
                .page_start
                .checked_add(i as u64 * PAGE_SIZE)
                .ok_or(HpetPrereqError::AddressNotRepresentable)?;
            let _ = HpetMmioGeometry::virt_for_phys(phys)?;
        }

        crate::mm::map_hpet_mmio_pages(geo.page_start, geo.page_count)
            .map_err(|_| HpetPrereqError::MmioMapFailed)?;

        // Explicit local flush before the first MMIO read (pre-SMP, BSP only).
        for i in 0..geo.page_count {
            let phys_u = geo.page_start + i as u64 * PAGE_SIZE;
            let virt_u = HpetMmioGeometry::virt_for_phys(phys_u)?;
            // SAFETY: invlpg on a kernel-mapped page address just installed above.
            unsafe {
                core::arch::asm!(
                    "invlpg [{}]",
                    in(reg) virt_u,
                    options(nostack, preserves_flags)
                );
            }
        }

        let base_virt = HpetMmioGeometry::virt_for_phys(desc.physical_address)?;
        let ptr = NonNull::new(base_virt as *mut u8).ok_or(HpetPrereqError::MmioMapFailed)?;
        Ok((ptr, geo.page_count))
    }

    /// Full F.0 establishment path from a frozen ACPI descriptor.
    pub fn establish_from_descriptor(
        descriptor: HpetDescriptor,
    ) -> Result<PreIfHpet, HpetPrereqError> {
        let mut machine = HpetPrereqMachine::new();

        #[cfg(feature = "r02b-i3af0-hpet-absent")]
        {
            let err = machine.reject(HpetPrereqError::FaultInjected("hpet-absent"));
            store_state(HpetPrereqState::PreInitRejected);
            crate::serial_println!(
                "[R02BI3AF0] HPET prerequisite rejected reason={}",
                err.reason()
            );
            crate::serial_println!("[R02BI3AF0] BSP-only before INIT");
            return Err(err);
        }

        #[cfg(feature = "r02b-i3af0-hpet-table-invalid")]
        {
            let err = machine.reject(HpetPrereqError::FaultInjected("hpet-table-invalid"));
            store_state(HpetPrereqState::PreInitRejected);
            crate::serial_println!(
                "[R02BI3AF0] HPET prerequisite rejected reason={}",
                err.reason()
            );
            crate::serial_println!("[R02BI3AF0] BSP-only before INIT");
            return Err(err);
        }

        if let Err(e) = machine.on_table_discovered() {
            store_state(HpetPrereqState::PreInitRejected);
            return Err(e);
        }
        store_state(HpetPrereqState::TableDiscovered);
        crate::serial_println!("[R02BI3AF0] HPET table discovered");

        if let Err(e) = machine.on_table_validated(descriptor) {
            let e = machine.reject(e);
            store_state(HpetPrereqState::PreInitRejected);
            crate::serial_println!(
                "[R02BI3AF0] HPET prerequisite rejected reason={}",
                e.reason()
            );
            crate::serial_println!("[R02BI3AF0] BSP-only before INIT");
            return Err(e);
        }
        store_state(HpetPrereqState::DescriptorFrozen);
        crate::serial_println!("[R02BI3AF0] HPET descriptor validated");

        #[cfg(feature = "r02b-i3af0-hpet-mmio-map-failed")]
        {
            let err = machine.reject(HpetPrereqError::MmioMapFailed);
            store_state(HpetPrereqState::PreInitRejected);
            crate::serial_println!(
                "[R02BI3AF0] HPET prerequisite rejected reason={}",
                err.reason()
            );
            crate::serial_println!("[R02BI3AF0] BSP-only before INIT");
            return Err(err);
        }

        let (mapped_base, page_count) = match map_hpet_mmio(&descriptor) {
            Ok(v) => v,
            Err(e) => {
                let e = machine.reject(e);
                store_state(HpetPrereqState::PreInitRejected);
                crate::serial_println!(
                    "[R02BI3AF0] HPET prerequisite rejected reason={}",
                    e.reason()
                );
                crate::serial_println!("[R02BI3AF0] BSP-only before INIT");
                return Err(e);
            }
        };
        if let Err(e) = machine.on_mmio_mapped() {
            let e = machine.reject(e);
            store_state(HpetPrereqState::PreInitRejected);
            return Err(e);
        }
        store_state(HpetPrereqState::MmioMapped);
        crate::serial_println!("[R02BI3AF0] HPET MMIO mapped");

        // Temporary handle for capability reads only; not published until ready.
        let probe = PreIfHpet {
            descriptor,
            capabilities: HpetCapabilities {
                counter_period_fs: 1,
                counter_bits: CounterWidth::Bits32,
                vendor_id: 0,
                hardware_revision: 0,
                comparator_count: 0,
                legacy_replacement_capable: false,
            },
            mapped_base,
            page_count,
            mapped_span: HPET_REGISTER_SPAN,
        };

        #[cfg(feature = "r02b-i3af0-hpet-period-zero")]
        {
            let _ = probe;
            let err = machine.reject(HpetPrereqError::PeriodZero);
            store_state(HpetPrereqState::PreInitRejected);
            crate::serial_println!(
                "[R02BI3AF0] HPET prerequisite rejected reason={}",
                err.reason()
            );
            crate::serial_println!("[R02BI3AF0] BSP-only before INIT");
            return Err(err);
        }

        let caps_reg = probe.read_capabilities_reg();
        let caps = match parse_capabilities(caps_reg) {
            Ok(c) => c,
            Err(e) => {
                let e = machine.reject(e);
                store_state(HpetPrereqState::PreInitRejected);
                crate::serial_println!(
                    "[R02BI3AF0] HPET prerequisite rejected reason={}",
                    e.reason()
                );
                crate::serial_println!("[R02BI3AF0] BSP-only before INIT");
                return Err(e);
            }
        };

        let cfg = probe.read_config_reg();
        let enabled = parse_config_enabled(cfg);
        crate::serial_println!(
            "[R02BI3AF0] HPET regcaps period_fs={} bits={} vendor={:#x} rev={} config={:#x} enable={}",
            caps.counter_period_fs,
            caps.counter_bits.bits(),
            caps.vendor_id,
            caps.hardware_revision,
            cfg,
            enabled as u8
        );

        #[cfg(feature = "r02b-i3af0-hpet-disabled")]
        {
            let err = machine.reject(HpetPrereqError::CounterDisabledByFirmware);
            store_state(HpetPrereqState::PreInitRejected);
            crate::serial_println!(
                "[R02BI3AF0] HPET prerequisite rejected reason={}",
                err.reason()
            );
            crate::serial_println!("[R02BI3AF0] BSP-only before INIT");
            return Err(err);
        }

        if let Err(e) = machine.on_capabilities(caps, enabled) {
            store_state(HpetPrereqState::PreInitRejected);
            crate::serial_println!(
                "[R02BI3AF0] HPET prerequisite rejected reason={}",
                e.reason()
            );
            crate::serial_println!("[R02BI3AF0] BSP-only before INIT");
            return Err(e);
        }
        store_state(HpetPrereqState::CounterConfiguredByFirmware);
        crate::serial_println!("[R02BI3AF0] HPET capabilities validated");

        let live = PreIfHpet {
            descriptor,
            capabilities: caps,
            mapped_base,
            page_count,
            mapped_span: HPET_REGISTER_SPAN,
        };

        #[cfg(feature = "r02b-i3af0-hpet-counter-stalled")]
        {
            let _ = &live;
            let err = machine.reject(HpetPrereqError::CounterStalled);
            store_state(HpetPrereqState::PreInitRejected);
            crate::serial_println!(
                "[R02BI3AF0] HPET prerequisite rejected reason={}",
                err.reason()
            );
            crate::serial_println!("[R02BI3AF0] BSP-only before INIT");
            return Err(err);
        }

        // Diagnostic-bounded observation only — not a hardware timeout contract.
        // On real hardware an enabled HPET advances between consecutive volatile
        // reads on modern hosts; if it does not within the diagnostic budget we
        // reject rather than spin forever. This does not prove wall-clock time.
        let mut prev = live.read_counter();
        let mut observed = CounterObservation::Stalled;
        for _ in 0..DIAGNOSTIC_OBSERVATION_READ_BUDGET {
            let curr = live.read_counter();
            observed = observe_counter_pair(prev, curr, caps.counter_bits);
            match observed {
                CounterObservation::Progressed { .. } | CounterObservation::ValidWrap { .. } => {
                    break;
                }
                CounterObservation::Stalled => {
                    prev = curr;
                }
                CounterObservation::Backwards => {
                    let e = machine.reject(HpetPrereqError::CounterInconsistent);
                    store_state(HpetPrereqState::PreInitRejected);
                    crate::serial_println!(
                        "[R02BI3AF0] HPET prerequisite rejected reason={}",
                        e.reason()
                    );
                    crate::serial_println!("[R02BI3AF0] BSP-only before INIT");
                    return Err(e);
                }
            }
        }

        match observed {
            CounterObservation::Progressed { .. } | CounterObservation::ValidWrap { .. } => {}
            CounterObservation::Stalled | CounterObservation::Backwards => {
                let e = machine.reject(HpetPrereqError::CounterStalled);
                store_state(HpetPrereqState::PreInitRejected);
                crate::serial_println!(
                    "[R02BI3AF0] HPET prerequisite rejected reason={}",
                    e.reason()
                );
                crate::serial_println!("[R02BI3AF0] BSP-only before INIT");
                return Err(e);
            }
        }

        if let Err(e) = machine.on_counter_observed() {
            let e = machine.reject(e);
            store_state(HpetPrereqState::PreInitRejected);
            return Err(e);
        }
        store_state(HpetPrereqState::CandidateReady);

        crate::serial_println!("[R02BI3AF0] HPET counter observed");
        crate::serial_println!(
            "[R02BI3AF0] HPET calibration candidate ready counter_period_fs={} counter_bits={} vendor_id={:#x} revision={} state={}",
            caps.counter_period_fs,
            caps.counter_bits.bits(),
            caps.vendor_id,
            caps.hardware_revision,
            HpetPrereqState::CandidateReady.as_str()
        );
        crate::serial_println!("[R02BI3AF0] HPET prerequisite protocol passed");

        // Address is only printed under the F.0 feature diagnostic path, which is
        // already gated; physical_address is intentional for F.0 validation logs.
        crate::serial_println!(
            "[R02BI3AF0] HPET physical_address={:#x}",
            descriptor.physical_address
        );

        Ok(live)
    }

    /// Map HPET covering at least `span` bytes from the physical base.
    pub fn map_hpet_mmio_span(
        desc: &HpetDescriptor,
        span: u64,
    ) -> Result<(NonNull<u8>, u32, u64), HpetPrereqError> {
        if span == 0 {
            return Err(HpetPrereqError::MmioMapFailed);
        }
        let page_start = desc.physical_address & !0xFFF;
        let end = desc
            .physical_address
            .checked_add(span)
            .ok_or(HpetPrereqError::AddressNotRepresentable)?;
        let page_end = end
            .checked_add(0xFFF)
            .ok_or(HpetPrereqError::AddressNotRepresentable)?
            & !0xFFF;
        let bytes = page_end
            .checked_sub(page_start)
            .ok_or(HpetPrereqError::AddressNotRepresentable)?;
        let page_count = (bytes / 4096) as u32;
        if page_count == 0 || page_count > 2 {
            return Err(HpetPrereqError::MmioMapFailed);
        }
        crate::mm::map_hpet_mmio_pages(page_start, page_count)
            .map_err(|_| HpetPrereqError::MmioMapFailed)?;
        for i in 0..page_count {
            let phys_u = page_start + i as u64 * 4096;
            let virt_u = HpetMmioGeometry::virt_for_phys(phys_u)?;
            // SAFETY: `invlpg [{}]` -- privileged op; operands/options declare the effects.
            unsafe {
                core::arch::asm!(
                    "invlpg [{}]",
                    in(reg) virt_u,
                    options(nostack, preserves_flags)
                );
            }
        }
        let base_virt = HpetMmioGeometry::virt_for_phys(desc.physical_address)?;
        let ptr = NonNull::new(base_virt as *mut u8).ok_or(HpetPrereqError::MmioMapFailed)?;
        Ok((ptr, page_count, span))
    }

    /// F.0E: establish a mapped HPET candidate that may be disabled (no progress required).
    pub fn establish_disabled_candidate(
        descriptor: HpetDescriptor,
    ) -> Result<PreIfHpet, HpetPrereqError> {
        // Map a window large enough for max timer configs (32 * 0x20 + 0x100 + 8).
        let span = 0x100u64 + 32 * 0x20 + 8;
        let (mapped_base, page_count, mapped_span) = map_hpet_mmio_span(&descriptor, span)?;
        let probe = PreIfHpet {
            descriptor,
            capabilities: HpetCapabilities {
                counter_period_fs: 1,
                counter_bits: CounterWidth::Bits32,
                vendor_id: 0,
                hardware_revision: 0,
                comparator_count: 0,
                legacy_replacement_capable: false,
            },
            mapped_base,
            page_count,
            mapped_span,
        };
        let caps_reg = probe.read_capabilities_reg();
        let caps = parse_capabilities(caps_reg)?;
        let live = PreIfHpet {
            descriptor,
            capabilities: caps,
            mapped_base,
            page_count,
            mapped_span,
        };
        crate::serial_println!(
            "[R02BI3AF0E] disabled HPET candidate mapped counter_bits={} timers={}",
            live.capabilities.counter_bits.bits(),
            live.timer_count()
        );
        Ok(live)
    }
}

#[cfg(target_os = "none")]
#[allow(unused_imports)]
pub use runtime::{
    PreIfHpet, current_state, establish_disabled_candidate, establish_from_descriptor,
    map_hpet_mmio, map_hpet_mmio_span,
};

/// Parse-only helper for ACPI table bytes → frozen descriptor.
pub fn validate_table_bytes(bytes: &[u8]) -> Result<HpetDescriptor, HpetPrereqError> {
    crate::acpi::hpet::parse_hpet_table(bytes).map_err(HpetPrereqError::Table)
}

/// R0.2B-I.3A-F.0E runtime transaction. Requires a disabled mapped HPET and
/// a WatchdogReady PM timer. At most two stores to offset 0x10.
///
/// Sole post-enable recovery path.
///
/// Implements the `restore_once_and_verify` contract:
/// 1. enable already written; 2. restore not yet attempted;
/// 3. store exactly `config_before` at offset 0x10; 4. mark RestoreWritten;
/// 5. full readback of 0x10; 6. bit-equal to `config_before`;
/// 7. RestoreReadbackPassed only if equal; 8. no second attempt.
///
/// Every failure after `EnableWritten` must call this helper.
#[cfg(all(target_os = "none", feature = "r02b-i3af0e-hpet-temp-enable"))]
fn f0e_restore_once(
    model: &mut crate::arch::x86_64::hpet_temp_enable::TempEnableModel,
    hpet: &PreIfHpet,
    config_before: u64,
    success_path: bool,
    original: crate::arch::x86_64::hpet_temp_enable::HpetEnableError,
) -> Result<(), crate::arch::x86_64::hpet_temp_enable::HpetEnableError> {
    use crate::arch::x86_64::hpet_temp_enable::*;

    // begin_restore_once enforces: enable done, restore not yet attempted, marks RestoreWritten.
    let before = match model.begin_restore_once() {
        Ok(v) => v,
        Err(e) => {
            // Dominated by RestoreUnproven when the single restore cannot complete.
            if !matches!(
                e,
                HpetEnableError::RestoreAlreadyAttempted | HpetEnableError::AlreadyTerminal
            ) {
                model.state = HpetEnableState::PreInitRejectedRestoreUnproven;
            }
            let err = HpetEnableError::RestoreUnproven {
                original_reason: original.reason(),
                restore_reason: e.reason(),
            };
            crate::serial_println!(
                "[R02BI3AF0E] restore unproven original_reason={} restore_reason={}",
                original.reason(),
                e.reason()
            );
            crate::serial_println!("[R02BI3AF0E] BSP-only before INIT");
            return Err(err);
        }
    };
    debug_assert_eq!(before, config_before);

    // Exactly one restore store (unless fault injection suppresses the write).
    #[cfg(all(
        not(feature = "r02b-i3af0e-restore-write-ignored"),
        not(feature = "r02b-i3af-restore-unproven")
    ))]
    hpet.write_config_reg(before);
    #[cfg(any(
        feature = "r02b-i3af0e-restore-write-ignored",
        feature = "r02b-i3af-restore-unproven"
    ))]
    {
        // Intentionally skip or ignore the restore store so readback cannot match.
        let _ = before;
    }

    // Exactly one restore readback; no retries.
    let observed = {
        #[cfg(any(
            feature = "r02b-i3af0e-restore-readback-mismatch",
            feature = "r02b-i3af-restore-unproven"
        ))]
        {
            let _ = hpet.read_config_reg();
            !config_before
        }
        #[cfg(all(
            not(feature = "r02b-i3af0e-restore-readback-mismatch"),
            not(feature = "r02b-i3af-restore-unproven")
        ))]
        {
            hpet.read_config_reg()
        }
    };

    let res = model.finish_restore_readback(observed, success_path, original);
    match &res {
        Ok(()) => {
            crate::serial_println!("[R02BI3AF0E] HPET original configuration restored");
            crate::serial_println!("[R02BI3AF0E] HPET restore readback passed");
        }
        Err(HpetEnableError::RejectedAfterVerifiedRestore { original_reason }) => {
            // Verified restore after operational failure — never "restore unproven".
            crate::serial_println!("[R02BI3AF0E] HPET original configuration restored");
            crate::serial_println!("[R02BI3AF0E] HPET restore readback passed");
            crate::serial_println!(
                "[R02BI3AF0E] transaction rejected after verified restore reason={}",
                original_reason
            );
            crate::serial_println!("[R02BI3AF0E] BSP-only before INIT");
        }
        Err(HpetEnableError::RestoreUnproven {
            original_reason,
            restore_reason,
        }) => {
            crate::serial_println!(
                "[R02BI3AF0E] restore unproven original_reason={} restore_reason={}",
                original_reason,
                restore_reason
            );
            crate::serial_println!("[R02BI3AF0E] BSP-only before INIT");
        }
        Err(e) => {
            // Any other restore-path error is still unproven (HPET may be altered).
            crate::serial_println!(
                "[R02BI3AF0E] restore unproven original_reason={} restore_reason={}",
                original.reason(),
                e.reason()
            );
            crate::serial_println!("[R02BI3AF0E] BSP-only before INIT");
        }
    }
    res
}

#[cfg(all(target_os = "none", feature = "r02b-i3af0e-hpet-temp-enable"))]
pub fn run_temporary_enable_transaction(
    hpet: &PreIfHpet,
    pm: &crate::arch::x86_64::pre_if_pm_timer::PreIfPmTimer,
) -> Result<(), crate::arch::x86_64::hpet_temp_enable::HpetEnableError> {
    use crate::arch::x86_64::hpet_temp_enable::*;
    use crate::arch::x86_64::pre_if_pm_timer::micros_to_ticks;

    if crate::arch::x86_64::pre_if_pm_timer::current_state()
        != crate::arch::x86_64::pre_if_pm_timer::PmTimerPrereqState::WatchdogReady
    {
        crate::serial_println!(
            "[R02BI3AF0E] enable rejected reason={}",
            HpetEnableError::WatchdogUnavailable.reason()
        );
        crate::serial_println!("[R02BI3AF0E] BSP-only before INIT");
        return Err(HpetEnableError::WatchdogUnavailable);
    }

    #[cfg(feature = "r02b-i3af0e-watchdog-unavailable")]
    {
        crate::serial_println!(
            "[R02BI3AF0E] enable rejected reason={}",
            HpetEnableError::WatchdogUnavailable.reason()
        );
        crate::serial_println!("[R02BI3AF0E] BSP-only before INIT");
        return Err(HpetEnableError::WatchdogUnavailable);
    }

    crate::serial_println!("[R02BI3AF0E] BSP-exclusive pre-IF transaction entered");

    let mut model = match TempEnableModel::new(hpet.timer_count(), hpet.capabilities().counter_bits)
    {
        Ok(m) => m,
        Err(e) => {
            crate::serial_println!("[R02BI3AF0E] enable rejected reason={}", e.reason());
            crate::serial_println!("[R02BI3AF0E] BSP-only before INIT");
            return Err(e);
        }
    };
    let pre = |e: HpetEnableError| {
        crate::serial_println!("[R02BI3AF0E] enable rejected reason={}", e.reason());
        crate::serial_println!("[R02BI3AF0E] BSP-only before INIT");
        e
    };

    model.enter_candidate_disabled().map_err(pre)?;
    model.check_bsp_exclusive(true, false).map_err(pre)?;

    let config_before = hpet.read_config_reg();
    #[cfg(feature = "r02b-i3af0e-legacy-replacement-active")]
    {
        return Err(pre(HpetEnableError::LegacyReplacementActive));
    }
    model.snapshot_config(config_before).map_err(pre)?;
    crate::serial_println!(
        "[R02BI3AF0E] HPET config snapshot value={:#x} enable=false legacy_replacement=false",
        config_before
    );
    model.check_legacy().map_err(pre)?;

    let timer_count = hpet.timer_count();
    #[cfg(feature = "r02b-i3af0e-comparator-enabled")]
    {
        return Err(pre(HpetEnableError::TimerInterruptEnabled { timer: 0 }));
    }
    for i in 0..timer_count {
        let cfg = hpet.read_timer_config_reg(i);
        if cfg & TN_INT_ENB_CNF != 0 {
            return Err(pre(HpetEnableError::TimerInterruptEnabled { timer: i }));
        }
    }
    {
        let mut v = heapless::Vec::<u64, 32>::new();
        for i in 0..timer_count {
            let _ = v.push(hpet.read_timer_config_reg(i));
        }
        model.check_timers_quiescent(&v).map_err(pre)?;
    }
    crate::serial_println!(
        "[R02BI3AF0E] HPET timers quiescent timer_count={}",
        timer_count
    );

    model.mark_watchdog_ready(true).map_err(pre)?;
    crate::serial_println!("[R02BI3AF0E] PM timer watchdog ready");

    let config_enabled = config_with_enable(config_before);
    model.mark_enable_written().map_err(pre)?;

    #[cfg(not(feature = "r02b-i3af0e-enable-write-ignored"))]
    hpet.write_config_reg(config_enabled);
    crate::serial_println!("[R02BI3AF0E] HPET temporary enable written");

    let after_enable = {
        #[cfg(feature = "r02b-i3af0e-enable-readback-mismatch")]
        {
            let _ = hpet.read_config_reg();
            !config_enabled
        }
        #[cfg(not(feature = "r02b-i3af0e-enable-readback-mismatch"))]
        {
            hpet.read_config_reg()
        }
    };

    if let Err(e) = model.check_enable_readback(after_enable) {
        return f0e_restore_once(&mut model, hpet, config_before, false, e);
    }
    crate::serial_println!("[R02BI3AF0E] HPET temporary enable readback passed");

    let ticks = match micros_to_ticks(PROGRESS_TIMEOUT_MICROS) {
        Ok(t) if t > 0 => t,
        _ => {
            return f0e_restore_once(
                &mut model,
                hpet,
                config_before,
                false,
                HpetEnableError::DeadlineConversionFailed,
            );
        }
    };
    let deadline = match pm.deadline_after_ticks(ticks) {
        Ok(d) => d,
        Err(_) => {
            return f0e_restore_once(
                &mut model,
                hpet,
                config_before,
                false,
                HpetEnableError::DeadlineCreationFailed,
            );
        }
    };

    let width = hpet.capabilities().counter_bits;
    let mut prev = hpet.read_main_counter_reg() & width.mask();
    let mut progressed = false;
    #[cfg(feature = "r02b-i3af0e-hpet-counter-stalled")]
    {
        while !pm.expired(deadline) {
            core::hint::spin_loop();
        }
        progressed = false;
    }
    #[cfg(not(feature = "r02b-i3af0e-hpet-counter-stalled"))]
    {
        while !pm.expired(deadline) {
            let curr = hpet.read_main_counter_reg() & width.mask();
            match observe_counter_pair(prev, curr, width) {
                CounterObservation::Progressed { .. } | CounterObservation::ValidWrap { .. } => {
                    progressed = true;
                    break;
                }
                CounterObservation::Stalled => {
                    prev = curr;
                    core::hint::spin_loop();
                }
                CounterObservation::Backwards => {
                    return f0e_restore_once(
                        &mut model,
                        hpet,
                        config_before,
                        false,
                        HpetEnableError::CounterInconsistent,
                    );
                }
            }
        }
    }

    if !progressed {
        return f0e_restore_once(
            &mut model,
            hpet,
            config_before,
            false,
            HpetEnableError::CounterStalled,
        );
    }
    let _ = model.mark_progress();
    crate::serial_println!("[R02BI3AF0E] HPET counter progress observed");

    f0e_restore_once(
        &mut model,
        hpet,
        config_before,
        true,
        HpetEnableError::AlreadyTerminal,
    )?;
    crate::serial_println!("[R02BI3AF0E] temporary enable protocol passed");
    Ok(())
}

/// I.3A-F: run a calibration consumer while HPET is temporarily enabled.
///
/// The consumer must not write HPET, restore, enable, or publish a clock.
/// Frequency results are provisional until restore readback succeeds; only
/// then is `Ok(T)` returned. Every post-enable path uses `f0e_restore_once`.
#[cfg(all(target_os = "none", feature = "r02b-i3af-hpet-tsc-calibration"))]
pub fn run_with_temporarily_enabled<F, T>(
    hpet: &PreIfHpet,
    pm: &crate::arch::x86_64::pre_if_pm_timer::PreIfPmTimer,
    consumer: F,
) -> Result<T, crate::arch::x86_64::tsc_hpet_calibration::CalibrationTxnError>
where
    F: FnOnce(
        &PreIfHpet,
        &crate::arch::x86_64::pre_if_pm_timer::PreIfPmTimer,
    ) -> Result<T, crate::arch::x86_64::tsc_hpet_calibration::CalibrationError>,
{
    use crate::arch::x86_64::hpet_temp_enable::*;
    use crate::arch::x86_64::tsc_hpet_calibration::CalibrationTxnError;

    if crate::arch::x86_64::pre_if_pm_timer::current_state()
        != crate::arch::x86_64::pre_if_pm_timer::PmTimerPrereqState::WatchdogReady
    {
        crate::serial_println!(
            "[R02BI3AF] calibration rejected reason={} restore=none; BSP-only before INIT",
            HpetEnableError::WatchdogUnavailable.reason()
        );
        return Err(CalibrationTxnError::PreEnable(
            HpetEnableError::WatchdogUnavailable.reason(),
        ));
    }

    crate::serial_println!("[R02BI3AF] temporary HPET calibration transaction entered");

    let mut model = match TempEnableModel::new(hpet.timer_count(), hpet.capabilities().counter_bits)
    {
        Ok(m) => m,
        Err(e) => {
            crate::serial_println!(
                "[R02BI3AF] calibration rejected reason={} restore=none; BSP-only before INIT",
                e.reason()
            );
            return Err(CalibrationTxnError::PreEnable(e.reason()));
        }
    };
    let pre = |e: HpetEnableError| {
        crate::serial_println!(
            "[R02BI3AF] calibration rejected reason={} restore=none; BSP-only before INIT",
            e.reason()
        );
        CalibrationTxnError::PreEnable(e.reason())
    };

    model.enter_candidate_disabled().map_err(|e| pre(e))?;
    model.check_bsp_exclusive(true, false).map_err(|e| pre(e))?;

    let config_before = hpet.read_config_reg();
    model.snapshot_config(config_before).map_err(|e| pre(e))?;
    model.check_legacy().map_err(|e| pre(e))?;

    let timer_count = hpet.timer_count();
    for i in 0..timer_count {
        let cfg = hpet.read_timer_config_reg(i);
        if cfg & TN_INT_ENB_CNF != 0 {
            return Err(pre(HpetEnableError::TimerInterruptEnabled { timer: i }));
        }
    }
    {
        let mut v = heapless::Vec::<u64, 32>::new();
        for i in 0..timer_count {
            let _ = v.push(hpet.read_timer_config_reg(i));
        }
        model.check_timers_quiescent(&v).map_err(|e| pre(e))?;
    }
    model.mark_watchdog_ready(true).map_err(|e| pre(e))?;

    let config_enabled = config_with_enable(config_before);
    model.mark_enable_written().map_err(|e| pre(e))?;
    hpet.write_config_reg(config_enabled);
    crate::serial_println!("[R02BI3AF0E] HPET temporary enable written");

    let after_enable = hpet.read_config_reg();
    if let Err(e) = model.check_enable_readback(after_enable) {
        // Must not discard restore: classify from the helper result only.
        let restore = f0e_restore_once(&mut model, hpet, config_before, false, e);
        return Err(i3af_classify_restore(restore, e.reason()));
    }
    crate::serial_println!("[R02BI3AF0E] HPET temporary enable readback passed");

    // Consumer while enabled — must not write/restore HPET.
    let provisional = match consumer(hpet, pm) {
        Ok(v) => v,
        Err(e) => {
            let cal_reason = e.reason();
            let mapped = HpetEnableError::FaultInjected(cal_reason);
            let restore = f0e_restore_once(&mut model, hpet, config_before, false, mapped);
            return Err(i3af_classify_restore(restore, cal_reason));
        }
    };

    // Success path: restore must verify before frequency is usable.
    match f0e_restore_once(
        &mut model,
        hpet,
        config_before,
        true,
        HpetEnableError::AlreadyTerminal,
    ) {
        Ok(()) => {
            crate::serial_println!("[R02BI3AF] HPET configuration restore verified");
            Ok(provisional)
        }
        Err(HpetEnableError::RestoreUnproven {
            original_reason,
            restore_reason,
        }) => {
            crate::serial_println!(
                "[R02BI3AF] calibration restore unproven reason={}; BSP-only before INIT",
                restore_reason
            );
            Err(CalibrationTxnError::RestoreUnproven {
                original_reason,
                restore_reason,
            })
        }
        Err(e) => {
            crate::serial_println!(
                "[R02BI3AF] calibration restore unproven reason={}; BSP-only before INIT",
                e.reason()
            );
            Err(CalibrationTxnError::RestoreUnproven {
                original_reason: "post-progress-restore",
                restore_reason: e.reason(),
            })
        }
    }
}

/// Map a single `f0e_restore_once` result after a post-enable operational error.
/// `RestoreUnproven` always dominates; never claim verified restore without proof.
#[cfg(all(target_os = "none", feature = "r02b-i3af-hpet-tsc-calibration"))]
fn i3af_classify_restore(
    restore: Result<(), crate::arch::x86_64::hpet_temp_enable::HpetEnableError>,
    original_reason: &'static str,
) -> crate::arch::x86_64::tsc_hpet_calibration::CalibrationTxnError {
    use crate::arch::x86_64::hpet_temp_enable::HpetEnableError;
    use crate::arch::x86_64::tsc_hpet_calibration::CalibrationTxnError;

    match restore {
        Ok(()) | Err(HpetEnableError::RejectedAfterVerifiedRestore { .. }) => {
            crate::serial_println!(
                "[R02BI3AF] calibration rejected reason={} restore=verified; BSP-only before INIT",
                original_reason
            );
            CalibrationTxnError::RejectedRestored(original_reason)
        }
        Err(HpetEnableError::RestoreUnproven { restore_reason, .. }) => {
            crate::serial_println!(
                "[R02BI3AF] calibration restore unproven reason={}; BSP-only before INIT",
                restore_reason
            );
            CalibrationTxnError::RestoreUnproven {
                original_reason,
                restore_reason,
            }
        }
        Err(e) => {
            crate::serial_println!(
                "[R02BI3AF] calibration restore unproven reason={}; BSP-only before INIT",
                e.reason()
            );
            CalibrationTxnError::RestoreUnproven {
                original_reason,
                restore_reason: e.reason(),
            }
        }
    }
}
