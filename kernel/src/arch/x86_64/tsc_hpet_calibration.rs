//! R0.2B-I.3A-F — pure models for invariant-TSC frequency calibration against HPET.
//!
//! HPET is only a temporary measurement reference. The published clock remains
//! [`crate::arch::x86_64::bootstrap_deadline::BootstrapClock::InvariantTsc`].

#![allow(dead_code)]

#[cfg(target_os = "none")]
use crate::arch::x86_64::pre_if_hpet::{CounterObservation, CounterWidth, observe_counter_pair};
#[cfg(not(target_os = "none"))]
use crate::r02bi3af0_hpet::{CounterObservation, CounterWidth, observe_counter_pair};

/// Independent calibration windows (odd count for a unique median element).
pub const CALIBRATION_SAMPLE_COUNT: usize = 5;
/// Target HPET advance per window (microseconds of HPET wall time).
pub const CALIBRATION_WINDOW_US: u64 = 10_000;
/// PM Timer watchdog budget per window (microseconds).
pub const CALIBRATION_WATCHDOG_US: u64 = 100_000;
/// Maximum allowed |sample − median| relative to median, in parts-per-million (1%).
pub const MAX_SAMPLE_DEVIATION_PPM: u64 = 10_000;

/// Minimum accepted TSC frequency (1 MHz): still supports microsecond deadlines.
pub const MIN_TSC_FREQUENCY_HZ: u64 = 1_000_000;
/// Maximum accepted TSC frequency (20 GHz): blocks pathological overflow-class values.
pub const MAX_TSC_FREQUENCY_HZ: u64 = 20_000_000_000;

/// 1 µs = 10^9 fs.
pub const FEMTOSECONDS_PER_MICROSECOND: u128 = 1_000_000_000;
/// 1 s = 10^15 fs.
pub const FEMTOSECONDS_PER_SECOND: u128 = 1_000_000_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalibrationState {
    Uninitialized = 0,
    InvariantTscValidated = 1,
    CpuidFrequencyExamined = 2,
    HpetFallbackRequired = 3,
    HpetCandidateReady = 4,
    PmWatchdogReady = 5,
    TemporaryEnablePassed = 6,
    Sampling = 7,
    SamplesComplete = 8,
    FrequencyStable = 9,
    RestoreVerified = 10,
    HpetCalibratedFinal = 11,
    Cpuid15Final = 12,
    Cpuid16Final = 13,
    PreInitRejectedNoWrite = 14,
    PreInitRejectedRestored = 15,
    PreInitRejectedRestoreUnproven = 16,
}

impl CalibrationState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Uninitialized => "Uninitialized",
            Self::InvariantTscValidated => "InvariantTscValidated",
            Self::CpuidFrequencyExamined => "CpuidFrequencyExamined",
            Self::HpetFallbackRequired => "HpetFallbackRequired",
            Self::HpetCandidateReady => "HpetCandidateReady",
            Self::PmWatchdogReady => "PmWatchdogReady",
            Self::TemporaryEnablePassed => "TemporaryEnablePassed",
            Self::Sampling => "Sampling",
            Self::SamplesComplete => "SamplesComplete",
            Self::FrequencyStable => "FrequencyStable",
            Self::RestoreVerified => "RestoreVerified",
            Self::HpetCalibratedFinal => "HpetCalibratedFinal",
            Self::Cpuid15Final => "Cpuid15Final",
            Self::Cpuid16Final => "Cpuid16Final",
            Self::PreInitRejectedNoWrite => "PreInitRejectedNoWrite",
            Self::PreInitRejectedRestored => "PreInitRejectedRestored",
            Self::PreInitRejectedRestoreUnproven => "PreInitRejectedRestoreUnproven",
        }
    }

    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::HpetCalibratedFinal
                | Self::Cpuid15Final
                | Self::Cpuid16Final
                | Self::PreInitRejectedNoWrite
                | Self::PreInitRejectedRestored
                | Self::PreInitRejectedRestoreUnproven
        )
    }

    pub const fn allows_init(self) -> bool {
        matches!(
            self,
            Self::HpetCalibratedFinal | Self::Cpuid15Final | Self::Cpuid16Final
        )
    }

    pub const fn can_advance_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Uninitialized, Self::InvariantTscValidated)
                | (Self::InvariantTscValidated, Self::CpuidFrequencyExamined)
                | (Self::CpuidFrequencyExamined, Self::Cpuid15Final)
                | (Self::CpuidFrequencyExamined, Self::Cpuid16Final)
                | (Self::CpuidFrequencyExamined, Self::HpetFallbackRequired)
                | (Self::HpetFallbackRequired, Self::HpetCandidateReady)
                | (Self::HpetCandidateReady, Self::PmWatchdogReady)
                | (Self::PmWatchdogReady, Self::TemporaryEnablePassed)
                | (Self::TemporaryEnablePassed, Self::Sampling)
                | (Self::Sampling, Self::SamplesComplete)
                | (Self::SamplesComplete, Self::FrequencyStable)
                | (Self::FrequencyStable, Self::RestoreVerified)
                | (Self::RestoreVerified, Self::HpetCalibratedFinal)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalibrationError {
    InvalidStateTransition {
        from: CalibrationState,
        to: CalibrationState,
    },
    AlreadyTerminal,
    AlreadyPublished,
    HpetPeriodZero,
    HpetTargetOverflow,
    TscNonmonotonic,
    HpetBackwards,
    HpetNoProgress,
    TscNoProgress,
    CalculationOverflow,
    FrequencyZero,
    FrequencyOutOfBounds {
        hz: u64,
    },
    CalibrationUnstable {
        median_hz: u64,
        sample_hz: u64,
    },
    WatchdogExpired,
    DenominatorZero,
    SampleCountInvalid,
    DeltaZero,
    DowncastFailed,
    FaultInjected(&'static str),
}

impl CalibrationError {
    pub const fn reason(self) -> &'static str {
        match self {
            Self::InvalidStateTransition { .. } => "invalid-state-transition",
            Self::AlreadyTerminal => "already-terminal",
            Self::AlreadyPublished => "already-published",
            Self::HpetPeriodZero => "hpet-period-zero",
            Self::HpetTargetOverflow => "hpet-target-overflow",
            Self::TscNonmonotonic => "tsc-nonmonotonic",
            Self::HpetBackwards => "hpet-backwards",
            Self::HpetNoProgress => "hpet-no-progress",
            Self::TscNoProgress => "tsc-no-progress",
            Self::CalculationOverflow => "calculation-overflow",
            Self::FrequencyZero => "frequency-zero",
            Self::FrequencyOutOfBounds { .. } => "frequency-out-of-bounds",
            Self::CalibrationUnstable { .. } => "calibration-unstable",
            Self::WatchdogExpired => "watchdog-expired",
            Self::DenominatorZero => "denominator-zero",
            Self::SampleCountInvalid => "sample-count-invalid",
            Self::DeltaZero => "delta-zero",
            Self::DowncastFailed => "downcast-failed",
            Self::FaultInjected(_) => "fault-injected",
        }
    }
}

/// Target HPET ticks for a window: ceil(window_us × 10^9 / period_fs).
pub fn target_hpet_ticks(window_us: u64, period_fs: u32) -> Result<u64, CalibrationError> {
    if period_fs == 0 {
        return Err(CalibrationError::HpetPeriodZero);
    }
    let window = u128::from(window_us);
    let period = u128::from(period_fs);
    let numer = window
        .checked_mul(FEMTOSECONDS_PER_MICROSECOND)
        .ok_or(CalibrationError::HpetTargetOverflow)?;
    // ceil(n/d) = (n + d - 1) / d
    let adjusted = numer
        .checked_add(period - 1)
        .ok_or(CalibrationError::HpetTargetOverflow)?;
    let ticks = adjusted / period;
    if ticks == 0 {
        return Err(CalibrationError::DeltaZero);
    }
    u64::try_from(ticks).map_err(|_| CalibrationError::HpetTargetOverflow)
}

/// Nearest-integer division with ties upward: (num + den/2) / den.
pub fn div_round_nearest_ties_up(
    numerator: u128,
    denominator: u128,
) -> Result<u128, CalibrationError> {
    if denominator == 0 {
        return Err(CalibrationError::DenominatorZero);
    }
    let half = denominator / 2;
    let adjusted = numerator
        .checked_add(half)
        .ok_or(CalibrationError::CalculationOverflow)?;
    Ok(adjusted / denominator)
}

/// Convert one sample into Hz using checked u128 arithmetic.
pub fn sample_frequency_hz(
    delta_tsc: u64,
    delta_hpet: u64,
    period_fs: u32,
) -> Result<u64, CalibrationError> {
    if period_fs == 0 {
        return Err(CalibrationError::HpetPeriodZero);
    }
    if delta_tsc == 0 {
        return Err(CalibrationError::TscNoProgress);
    }
    if delta_hpet == 0 {
        return Err(CalibrationError::HpetNoProgress);
    }
    let hpet_elapsed_fs = u128::from(delta_hpet)
        .checked_mul(u128::from(period_fs))
        .ok_or(CalibrationError::CalculationOverflow)?;
    if hpet_elapsed_fs == 0 {
        return Err(CalibrationError::DenominatorZero);
    }
    let numerator = u128::from(delta_tsc)
        .checked_mul(FEMTOSECONDS_PER_SECOND)
        .ok_or(CalibrationError::CalculationOverflow)?;
    let rounded = div_round_nearest_ties_up(numerator, hpet_elapsed_fs)?;
    if rounded == 0 {
        return Err(CalibrationError::FrequencyZero);
    }
    let hz = u64::try_from(rounded).map_err(|_| CalibrationError::DowncastFailed)?;
    validate_frequency_bounds(hz)?;
    Ok(hz)
}

pub fn validate_frequency_bounds(hz: u64) -> Result<(), CalibrationError> {
    if hz < MIN_TSC_FREQUENCY_HZ || hz > MAX_TSC_FREQUENCY_HZ {
        return Err(CalibrationError::FrequencyOutOfBounds { hz });
    }
    Ok(())
}

/// Midpoint TSC for a bracketed HPET read: tsc_before + (tsc_after − tsc_before) / 2.
pub fn tsc_midpoint(tsc_before: u64, tsc_after: u64) -> Result<u64, CalibrationError> {
    if tsc_after < tsc_before {
        return Err(CalibrationError::TscNonmonotonic);
    }
    let delta = tsc_after - tsc_before;
    Ok(tsc_before + delta / 2)
}

/// Modular HPET delta under the counter width (single wrap allowed).
pub fn hpet_delta(prev: u64, curr: u64, width: CounterWidth) -> Result<u64, CalibrationError> {
    match observe_counter_pair(prev, curr, width) {
        CounterObservation::Progressed { delta } | CounterObservation::ValidWrap { delta } => {
            if delta == 0 {
                Err(CalibrationError::HpetNoProgress)
            } else {
                Ok(delta)
            }
        }
        CounterObservation::Stalled => Err(CalibrationError::HpetNoProgress),
        CounterObservation::Backwards => Err(CalibrationError::HpetBackwards),
    }
}

/// Sort a fixed sample array and return the median (requires odd length).
pub fn median_hz(samples: &[u64]) -> Result<u64, CalibrationError> {
    let n = samples.len();
    if n == 0 || n % 2 == 0 || n > CALIBRATION_SAMPLE_COUNT {
        return Err(CalibrationError::SampleCountInvalid);
    }
    let mut buf = [0u64; CALIBRATION_SAMPLE_COUNT];
    buf[..n].copy_from_slice(samples);
    // Insertion sort — n ≤ 5.
    for i in 1..n {
        let mut j = i;
        while j > 0 && buf[j - 1] > buf[j] {
            buf.swap(j - 1, j);
            j -= 1;
        }
    }
    Ok(buf[n / 2])
}

/// Require every sample within MAX_SAMPLE_DEVIATION_PPM of the median. No outliers dropped.
pub fn check_sample_stability(samples: &[u64], median: u64) -> Result<(), CalibrationError> {
    if median == 0 {
        return Err(CalibrationError::FrequencyZero);
    }
    for &sample in samples {
        let abs_diff = if sample >= median {
            sample - median
        } else {
            median - sample
        };
        let lhs = u128::from(abs_diff)
            .checked_mul(1_000_000)
            .ok_or(CalibrationError::CalculationOverflow)?;
        let rhs = u128::from(median)
            .checked_mul(u128::from(MAX_SAMPLE_DEVIATION_PPM))
            .ok_or(CalibrationError::CalculationOverflow)?;
        if lhs > rhs {
            return Err(CalibrationError::CalibrationUnstable {
                median_hz: median,
                sample_hz: sample,
            });
        }
    }
    Ok(())
}

/// Maximum deviation of any sample from median, in ppm (for markers).
pub fn max_deviation_ppm(samples: &[u64], median: u64) -> Result<u64, CalibrationError> {
    if median == 0 {
        return Err(CalibrationError::FrequencyZero);
    }
    let mut max_ppm: u128 = 0;
    for &sample in samples {
        let abs_diff = if sample >= median {
            u128::from(sample - median)
        } else {
            u128::from(median - sample)
        };
        let ppm = abs_diff
            .checked_mul(1_000_000)
            .ok_or(CalibrationError::CalculationOverflow)?
            / u128::from(median);
        if ppm > max_ppm {
            max_ppm = ppm;
        }
    }
    u64::try_from(max_ppm).map_err(|_| CalibrationError::DowncastFailed)
}

/// Pure state machine for I.3A-F selection / calibration.
#[derive(Clone, Debug)]
pub struct CalibrationModel {
    pub state: CalibrationState,
    pub published: bool,
    pub samples: heapless::Vec<u64, CALIBRATION_SAMPLE_COUNT>,
    pub median_hz: Option<u64>,
}

impl CalibrationModel {
    pub const fn new() -> Self {
        Self {
            state: CalibrationState::Uninitialized,
            published: false,
            samples: heapless::Vec::new(),
            median_hz: None,
        }
    }

    fn advance(&mut self, next: CalibrationState) -> Result<(), CalibrationError> {
        if self.state.is_terminal() {
            return Err(CalibrationError::AlreadyTerminal);
        }
        if !self.state.can_advance_to(next) {
            return Err(CalibrationError::InvalidStateTransition {
                from: self.state,
                to: next,
            });
        }
        self.state = next;
        Ok(())
    }

    pub fn reject_no_write(&mut self) {
        if !self.state.is_terminal() {
            self.state = CalibrationState::PreInitRejectedNoWrite;
        }
    }

    pub fn reject_restored(&mut self) {
        self.state = CalibrationState::PreInitRejectedRestored;
    }

    pub fn reject_restore_unproven(&mut self) {
        self.state = CalibrationState::PreInitRejectedRestoreUnproven;
    }

    pub fn mark_invariant_tsc(&mut self) -> Result<(), CalibrationError> {
        self.advance(CalibrationState::InvariantTscValidated)
    }

    pub fn mark_cpuid_examined(&mut self) -> Result<(), CalibrationError> {
        self.advance(CalibrationState::CpuidFrequencyExamined)
    }

    pub fn finalize_cpuid15(&mut self) -> Result<(), CalibrationError> {
        self.advance(CalibrationState::Cpuid15Final)
    }

    pub fn finalize_cpuid16(&mut self) -> Result<(), CalibrationError> {
        self.advance(CalibrationState::Cpuid16Final)
    }

    pub fn mark_hpet_fallback(&mut self) -> Result<(), CalibrationError> {
        self.advance(CalibrationState::HpetFallbackRequired)
    }

    pub fn mark_hpet_ready(&mut self) -> Result<(), CalibrationError> {
        self.advance(CalibrationState::HpetCandidateReady)
    }

    pub fn mark_watchdog_ready(&mut self) -> Result<(), CalibrationError> {
        self.advance(CalibrationState::PmWatchdogReady)
    }

    pub fn mark_enable_passed(&mut self) -> Result<(), CalibrationError> {
        self.advance(CalibrationState::TemporaryEnablePassed)
    }

    pub fn begin_sampling(&mut self) -> Result<(), CalibrationError> {
        self.advance(CalibrationState::Sampling)
    }

    pub fn push_sample(&mut self, hz: u64) -> Result<(), CalibrationError> {
        if self.state != CalibrationState::Sampling {
            return Err(CalibrationError::InvalidStateTransition {
                from: self.state,
                to: CalibrationState::Sampling,
            });
        }
        if self.samples.len() >= CALIBRATION_SAMPLE_COUNT {
            return Err(CalibrationError::SampleCountInvalid);
        }
        validate_frequency_bounds(hz)?;
        self.samples
            .push(hz)
            .map_err(|_| CalibrationError::SampleCountInvalid)?;
        Ok(())
    }

    pub fn complete_samples_and_stabilize(&mut self) -> Result<u64, CalibrationError> {
        if self.samples.len() != CALIBRATION_SAMPLE_COUNT {
            return Err(CalibrationError::SampleCountInvalid);
        }
        self.advance(CalibrationState::SamplesComplete)?;
        let median = median_hz(&self.samples)?;
        check_sample_stability(&self.samples, median)?;
        self.median_hz = Some(median);
        self.advance(CalibrationState::FrequencyStable)?;
        Ok(median)
    }

    pub fn mark_restore_verified(&mut self) -> Result<(), CalibrationError> {
        self.advance(CalibrationState::RestoreVerified)
    }

    /// Publish final HPET-calibrated frequency only after restore is verified.
    pub fn finalize_hpet_calibrated(&mut self) -> Result<u64, CalibrationError> {
        if self.published {
            return Err(CalibrationError::AlreadyPublished);
        }
        let hz = self.median_hz.ok_or(CalibrationError::FrequencyZero)?;
        self.advance(CalibrationState::HpetCalibratedFinal)?;
        self.published = true;
        Ok(hz)
    }
}

impl Default for CalibrationModel {
    fn default() -> Self {
        Self::new()
    }
}

/// Transaction-level result for I.3A-F temporary-enable + calibration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalibrationTxnError {
    /// Failure before any HPET enable store.
    PreEnable(&'static str),
    /// Operational failure after enable; restore bit-equality proven.
    RejectedRestored(&'static str),
    /// Restore could not prove `config_before` (dominates any prior error).
    RestoreUnproven {
        original_reason: &'static str,
        restore_reason: &'static str,
    },
}

impl CalibrationTxnError {
    pub const fn reason(self) -> &'static str {
        match self {
            Self::PreEnable(r) | Self::RejectedRestored(r) => r,
            Self::RestoreUnproven {
                original_reason, ..
            } => original_reason,
        }
    }

    pub const fn is_restore_unproven(self) -> bool {
        matches!(self, Self::RestoreUnproven { .. })
    }

    pub const fn is_rejected_restored(self) -> bool {
        matches!(self, Self::RejectedRestored(_))
    }
}

/// Result of a successful HPET sample set (still provisional until restore).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProvisionalHpetFrequency {
    pub median_hz: u64,
    pub samples: [u64; CALIBRATION_SAMPLE_COUNT],
    pub max_deviation_ppm: u64,
}

// ---------------------------------------------------------------------------
// Host-testable pure sampling against injectable sources
// ---------------------------------------------------------------------------

/// Host/fake progress sources for one calibration window.
pub trait CalibrationSources {
    fn read_tsc(&mut self) -> u64;
    fn read_hpet(&mut self) -> u64;
    fn hpet_period_fs(&self) -> u32;
    fn hpet_width(&self) -> CounterWidth;
    /// Advance fake time; production ignores (spin/poll real hardware).
    fn tick(&mut self);
    /// Whether the PM watchdog for this window has expired.
    fn watchdog_expired(&self) -> bool;
    fn arm_watchdog_for_window(&mut self) -> Result<(), CalibrationError>;
}

/// Collect exactly [`CALIBRATION_SAMPLE_COUNT`] windows with no retries.
pub fn collect_calibration_samples<S: CalibrationSources>(
    sources: &mut S,
) -> Result<ProvisionalHpetFrequency, CalibrationError> {
    #[cfg(feature = "r02b-i3af-hpet-period-zero")]
    {
        let _ = sources;
        return Err(CalibrationError::HpetPeriodZero);
    }
    #[cfg(feature = "r02b-i3af-calculation-overflow")]
    {
        let _ = sources;
        return Err(CalibrationError::CalculationOverflow);
    }
    #[cfg(feature = "r02b-i3af-frequency-zero")]
    {
        let _ = sources;
        return Err(CalibrationError::FrequencyZero);
    }

    let period = sources.hpet_period_fs();
    #[cfg(not(feature = "r02b-i3af-hpet-period-zero"))]
    if period == 0 {
        return Err(CalibrationError::HpetPeriodZero);
    }

    let target = target_hpet_ticks(CALIBRATION_WINDOW_US, period)?;
    #[cfg(feature = "r02b-i3af-hpet-target-overflow")]
    {
        let _ = target;
        return Err(CalibrationError::HpetTargetOverflow);
    }

    let mut samples = [0u64; CALIBRATION_SAMPLE_COUNT];
    for i in 0..CALIBRATION_SAMPLE_COUNT {
        sources.arm_watchdog_for_window()?;
        let sample = run_one_calibration_window(sources, target, period)?;
        samples[i] = sample;
    }

    #[cfg(feature = "r02b-i3af-calibration-unstable")]
    {
        // Force an unstable set without collecting extra samples.
        samples[CALIBRATION_SAMPLE_COUNT - 1] =
            samples[0].saturating_mul(2).max(MIN_TSC_FREQUENCY_HZ * 2);
    }

    let median = median_hz(&samples)?;
    check_sample_stability(&samples, median)?;
    let max_ppm = max_deviation_ppm(&samples, median)?;
    Ok(ProvisionalHpetFrequency {
        median_hz: median,
        samples,
        max_deviation_ppm: max_ppm,
    })
}

fn run_one_calibration_window<S: CalibrationSources>(
    sources: &mut S,
    target_ticks: u64,
    period_fs: u32,
) -> Result<u64, CalibrationError> {
    let width = sources.hpet_width();

    // Fault inject: force PM watchdog terminal before any progress wait.
    #[cfg(feature = "r02b-i3af-watchdog-expired")]
    {
        let _ = (sources, target_ticks, period_fs, width);
        return Err(CalibrationError::WatchdogExpired);
    }

    let tsc_b0 = sources.read_tsc();
    let hpet_start = sources.read_hpet() & width.mask();
    let tsc_a0 = sources.read_tsc();
    #[cfg(feature = "r02b-i3af-tsc-nonmonotonic")]
    {
        let _ = (tsc_b0, tsc_a0, hpet_start);
        return Err(CalibrationError::TscNonmonotonic);
    }
    let tsc_start = tsc_midpoint(tsc_b0, tsc_a0)?;

    let mut prev = hpet_start;
    let mut delta_hpet: u64 = 0;
    loop {
        if sources.watchdog_expired() {
            return Err(CalibrationError::WatchdogExpired);
        }
        sources.tick();
        let curr = sources.read_hpet() & width.mask();
        #[cfg(feature = "r02b-i3af-hpet-backwards")]
        {
            let _ = curr;
            return Err(CalibrationError::HpetBackwards);
        }
        match observe_counter_pair(prev, curr, width) {
            CounterObservation::Progressed { delta } | CounterObservation::ValidWrap { delta } => {
                delta_hpet = delta_hpet
                    .checked_add(delta)
                    .ok_or(CalibrationError::CalculationOverflow)?;
                prev = curr;
                if delta_hpet >= target_ticks {
                    break;
                }
            }
            CounterObservation::Stalled => {
                prev = curr;
            }
            CounterObservation::Backwards => {
                return Err(CalibrationError::HpetBackwards);
            }
        }
    }

    let tsc_b1 = sources.read_tsc();
    let _hpet_end = sources.read_hpet() & width.mask();
    let tsc_a1 = sources.read_tsc();
    let tsc_end = tsc_midpoint(tsc_b1, tsc_a1)?;
    if tsc_end <= tsc_start {
        return Err(CalibrationError::TscNoProgress);
    }
    let delta_tsc = tsc_end - tsc_start;
    sample_frequency_hz(delta_tsc, delta_hpet, period_fs)
}

// ---------------------------------------------------------------------------
// Freestanding runtime (KVM / real BSP)
// ---------------------------------------------------------------------------

#[cfg(all(target_os = "none", feature = "r02b-i3af-hpet-tsc-calibration"))]
mod runtime {
    use super::*;
    use crate::arch::x86_64::bootstrap_deadline::read_ordered_tsc;
    use crate::arch::x86_64::pre_if_hpet::PreIfHpet;
    use crate::arch::x86_64::pre_if_pm_timer::{self, PreIfPmTimer, micros_to_ticks};

    struct LiveSources<'a> {
        hpet: &'a PreIfHpet,
        pm: &'a PreIfPmTimer,
        deadline: Option<pre_if_pm_timer::PmDeadline>,
    }

    impl CalibrationSources for LiveSources<'_> {
        fn read_tsc(&mut self) -> u64 {
            read_ordered_tsc()
        }
        fn read_hpet(&mut self) -> u64 {
            self.hpet.read_main_counter_reg()
        }
        fn hpet_period_fs(&self) -> u32 {
            self.hpet.capabilities().counter_period_fs
        }
        fn hpet_width(&self) -> CounterWidth {
            self.hpet.capabilities().counter_bits
        }
        fn tick(&mut self) {
            core::hint::spin_loop();
        }
        fn watchdog_expired(&self) -> bool {
            match self.deadline {
                Some(d) => self.pm.expired(d),
                None => true,
            }
        }
        fn arm_watchdog_for_window(&mut self) -> Result<(), CalibrationError> {
            let ticks = micros_to_ticks(CALIBRATION_WATCHDOG_US)
                .map_err(|_| CalibrationError::WatchdogExpired)?;
            if ticks == 0 {
                return Err(CalibrationError::WatchdogExpired);
            }
            let d = self
                .pm
                .deadline_after_ticks(ticks)
                .map_err(|_| CalibrationError::WatchdogExpired)?;
            self.deadline = Some(d);
            Ok(())
        }
    }

    /// Consumer body: collect samples while HPET is enabled (no HPET writes).
    pub fn calibrate_tsc_consumer(
        hpet: &PreIfHpet,
        pm: &PreIfPmTimer,
    ) -> Result<ProvisionalHpetFrequency, CalibrationError> {
        let mut sources = LiveSources {
            hpet,
            pm,
            deadline: None,
        };
        let result = collect_calibration_samples(&mut sources)?;
        for (i, hz) in result.samples.iter().enumerate() {
            // Keep sample detail under the validation profile marker namespace.
            crate::serial_println!(
                "[R02BI3AF] calibration sample index={} frequency_hz={}",
                i,
                hz
            );
        }
        crate::serial_println!(
            "[R02BI3AF] calibration samples stable samples={} median_hz={} max_deviation_ppm={}",
            CALIBRATION_SAMPLE_COUNT,
            result.median_hz,
            result.max_deviation_ppm
        );
        Ok(result)
    }

    /// Full I.3A-F HPET fallback: temporary enable → sample → restore → final Hz.
    pub fn calibrate_invariant_tsc_against_hpet(
        hpet: &PreIfHpet,
        pm: &PreIfPmTimer,
    ) -> Result<u64, CalibrationTxnError> {
        use crate::arch::x86_64::pre_if_hpet::run_with_temporarily_enabled;

        crate::serial_println!("[R02BI3AF] HPET calibration required");
        let provisional =
            run_with_temporarily_enabled(hpet, pm, |h, p| calibrate_tsc_consumer(h, p))?;
        // Restore already verified by run_with_temporarily_enabled.
        Ok(provisional.median_hz)
    }
}

#[cfg(all(target_os = "none", feature = "r02b-i3af-hpet-tsc-calibration"))]
pub use runtime::calibrate_invariant_tsc_against_hpet;
