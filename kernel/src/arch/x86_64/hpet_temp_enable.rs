//! R0.2B-I.3A-F.0E — transactional temporary HPET enable (pure models + contracts).
//!
//! Enables only ENABLE_CNF under a PM Timer deadline, then restores the exact
//! General Configuration snapshot. No TSC frequency, no INIT/SIPI, no PIT.

#[cfg(target_os = "none")]
use crate::acpi::fadt::PmTimerWidth;
#[cfg(target_os = "none")]
use crate::arch::x86_64::pre_if_hpet::{
    CounterObservation, CounterWidth, observe_counter_pair,
};
#[cfg(target_os = "none")]
use crate::arch::x86_64::pre_if_pm_timer::{
    deadline_after_ticks, elapsed_ticks, mask_raw, micros_to_ticks, PmDeadline,
};

// Host harness path-includes this module alongside the F.0/F.0W pure modules.
#[cfg(not(target_os = "none"))]
use crate::fadt::PmTimerWidth;
#[cfg(not(target_os = "none"))]
use crate::r02bi3af0_hpet::{CounterObservation, CounterWidth, observe_counter_pair};
#[cfg(not(target_os = "none"))]
use crate::r02bi3af0w_pm_timer::{
    deadline_after_ticks, elapsed_ticks, mask_raw, micros_to_ticks, PmDeadline,
};

/// General Configuration bit 0: main counter enable.
pub const CFG_ENABLE_CNF: u64 = 1 << 0;
/// General Configuration bit 1: legacy replacement route.
pub const CFG_LEG_RT_CNF: u64 = 1 << 1;
/// Timer N Configuration bit 2: interrupt enable.
pub const TN_INT_ENB_CNF: u64 = 1 << 2;

pub const REG_GENERAL_CONFIGURATION: u64 = 0x10;
pub const REG_MAIN_COUNTER: u64 = 0xF0;
pub const REG_TIMER0_CONFIG: u64 = 0x100;
pub const TIMER_CONFIG_STRIDE: u64 = 0x20;
pub const MAX_HPET_TIMERS: u8 = 32;

/// Wall-time budget for HPET progress under PM Timer (not a poll count).
pub const PROGRESS_TIMEOUT_MICROS: u64 = 100_000; // 100 ms

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HpetEnableState {
    Uninitialized = 0,
    CandidateReadyDisabled = 1,
    BspExclusiveChecked = 2,
    ConfigSnapshotted = 3,
    LegacyReplacementChecked = 4,
    TimersQuiescent = 5,
    WatchdogReady = 6,
    EnableWritten = 7,
    EnableReadbackPassed = 8,
    CounterProgressObserved = 9,
    RestoreWritten = 10,
    RestoreReadbackPassed = 11,
    Restored = 12,
    PreInitRejectedNoWrite = 13,
    PreInitRejectedRestoreUnproven = 14,
}

impl HpetEnableState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Uninitialized => "Uninitialized",
            Self::CandidateReadyDisabled => "CandidateReadyDisabled",
            Self::BspExclusiveChecked => "BspExclusiveChecked",
            Self::ConfigSnapshotted => "ConfigSnapshotted",
            Self::LegacyReplacementChecked => "LegacyReplacementChecked",
            Self::TimersQuiescent => "TimersQuiescent",
            Self::WatchdogReady => "WatchdogReady",
            Self::EnableWritten => "EnableWritten",
            Self::EnableReadbackPassed => "EnableReadbackPassed",
            Self::CounterProgressObserved => "CounterProgressObserved",
            Self::RestoreWritten => "RestoreWritten",
            Self::RestoreReadbackPassed => "RestoreReadbackPassed",
            Self::Restored => "Restored",
            Self::PreInitRejectedNoWrite => "PreInitRejectedNoWrite",
            Self::PreInitRejectedRestoreUnproven => "PreInitRejectedRestoreUnproven",
        }
    }

    pub const fn can_advance_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Uninitialized, Self::CandidateReadyDisabled)
                | (Self::CandidateReadyDisabled, Self::BspExclusiveChecked)
                | (Self::BspExclusiveChecked, Self::ConfigSnapshotted)
                | (Self::ConfigSnapshotted, Self::LegacyReplacementChecked)
                | (Self::LegacyReplacementChecked, Self::TimersQuiescent)
                | (Self::TimersQuiescent, Self::WatchdogReady)
                | (Self::WatchdogReady, Self::EnableWritten)
                | (Self::EnableWritten, Self::EnableReadbackPassed)
                | (Self::EnableReadbackPassed, Self::CounterProgressObserved)
                | (Self::CounterProgressObserved, Self::RestoreWritten)
                | (Self::RestoreWritten, Self::RestoreReadbackPassed)
                | (Self::RestoreReadbackPassed, Self::Restored)
        )
    }

    pub const fn wrote_enable(self) -> bool {
        matches!(
            self,
            Self::EnableWritten
                | Self::EnableReadbackPassed
                | Self::CounterProgressObserved
                | Self::RestoreWritten
                | Self::RestoreReadbackPassed
                | Self::Restored
                | Self::PreInitRejectedRestoreUnproven
        )
    }

    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Restored
                | Self::PreInitRejectedNoWrite
                | Self::PreInitRejectedRestoreUnproven
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HpetEnableError {
    AlreadyTerminal,
    InvalidTransition {
        from: HpetEnableState,
        to: HpetEnableState,
    },
    AlreadyEnabledOutOfScope,
    LegacyReplacementActive,
    TimerInterruptEnabled { timer: u8 },
    InvalidTimerCount,
    TimerOffsetOverflow,
    WatchdogUnavailable,
    EnableReadbackMismatch {
        expected: u64,
        observed: u64,
    },
    CounterStalled,
    CounterInconsistent,
    RestoreReadbackMismatch {
        expected: u64,
        observed: u64,
    },
    FaultInjected(&'static str),
    NotBspExclusive,
    InterruptsEnabled,
}

impl HpetEnableError {
    pub const fn reason(self) -> &'static str {
        match self {
            Self::AlreadyTerminal => "already-terminal",
            Self::InvalidTransition { .. } => "invalid-transition",
            Self::AlreadyEnabledOutOfScope => "already-enabled-out-of-scope",
            Self::LegacyReplacementActive => "legacy-replacement-active",
            Self::TimerInterruptEnabled { .. } => "comparator-enabled",
            Self::InvalidTimerCount => "invalid-timer-count",
            Self::TimerOffsetOverflow => "timer-offset-overflow",
            Self::WatchdogUnavailable => "watchdog-unavailable",
            Self::EnableReadbackMismatch { .. } => "enable-readback-mismatch",
            Self::CounterStalled => "hpet-counter-stalled",
            Self::CounterInconsistent => "hpet-counter-inconsistent",
            Self::RestoreReadbackMismatch { .. } => "restore-readback-mismatch",
            Self::FaultInjected(_) => "fault-injected",
            Self::NotBspExclusive => "not-bsp-exclusive",
            Self::InterruptsEnabled => "interrupts-enabled",
        }
    }
}

/// Architectural timer count from NUM_TIM_CAP (field value + 1).
pub fn timer_count_from_num_tim_cap(num_tim_cap: u8) -> Result<u8, HpetEnableError> {
    let count = num_tim_cap.saturating_add(1);
    if count == 0 || count > MAX_HPET_TIMERS {
        return Err(HpetEnableError::InvalidTimerCount);
    }
    Ok(count)
}

pub fn timer_config_offset(timer: u8) -> Result<u64, HpetEnableError> {
    let off = REG_TIMER0_CONFIG
        .checked_add((timer as u64).checked_mul(TIMER_CONFIG_STRIDE).ok_or(HpetEnableError::TimerOffsetOverflow)?)
        .ok_or(HpetEnableError::TimerOffsetOverflow)?;
    Ok(off)
}

/// Exclusive end offset needed to cover general regs + timer configs.
pub fn mapped_span_for_timers(timer_count: u8) -> Result<u64, HpetEnableError> {
    let last = timer_config_offset(timer_count.saturating_sub(1))?;
    last.checked_add(8).ok_or(HpetEnableError::TimerOffsetOverflow)
}

pub fn config_with_enable(config_before: u64) -> u64 {
    config_before | CFG_ENABLE_CNF
}

/// Host-testable MMIO model for F.0E (records every store).
#[derive(Clone, Debug)]
pub struct FakeHpetRegs {
    pub config: u64,
    pub counter: u64,
    pub width: CounterWidth,
    pub timer_cfgs: heapless::Vec<u64, 32>,
    pub stores: heapless::Vec<(u64, u64), 8>,
    pub ignore_enable_write: bool,
    pub ignore_restore_write: bool,
    pub force_enable_readback: Option<u64>,
    pub force_restore_readback: Option<u64>,
    pub counter_sequence: heapless::Vec<u64, 16>,
    pub counter_index: usize,
}

impl FakeHpetRegs {
    pub fn new_disabled(width: CounterWidth, timer_count: u8, config: u64) -> Self {
        let mut timer_cfgs = heapless::Vec::new();
        for _ in 0..timer_count {
            let _ = timer_cfgs.push(0);
        }
        Self {
            config,
            counter: 0,
            width,
            timer_cfgs,
            stores: heapless::Vec::new(),
            ignore_enable_write: false,
            ignore_restore_write: false,
            force_enable_readback: None,
            force_restore_readback: None,
            counter_sequence: heapless::Vec::new(),
            counter_index: 0,
        }
    }

    pub fn read_u64(&self, offset: u64) -> u64 {
        match offset {
            REG_GENERAL_CONFIGURATION => self.config,
            REG_MAIN_COUNTER => {
                if self.counter_sequence.is_empty() {
                    self.counter
                } else {
                    let i = core::cmp::min(self.counter_index, self.counter_sequence.len() - 1);
                    self.counter_sequence[i]
                }
            }
            o if o >= REG_TIMER0_CONFIG => {
                let rel = o - REG_TIMER0_CONFIG;
                if rel % TIMER_CONFIG_STRIDE != 0 {
                    return 0;
                }
                let idx = (rel / TIMER_CONFIG_STRIDE) as usize;
                self.timer_cfgs.get(idx).copied().unwrap_or(0)
            }
            _ => 0,
        }
    }

    pub fn write_u64(&mut self, offset: u64, value: u64) {
        let _ = self.stores.push((offset, value));
        if offset != REG_GENERAL_CONFIGURATION {
            return;
        }
        // Fault models: ignore first enable (config_before|1) or restore writes.
        let is_enable = value & CFG_ENABLE_CNF != 0;
        if is_enable && self.ignore_enable_write {
            return;
        }
        if !is_enable && self.ignore_restore_write {
            return;
        }
        if is_enable {
            if let Some(forced) = self.force_enable_readback {
                self.config = forced;
                return;
            }
        } else if let Some(forced) = self.force_restore_readback {
            self.config = forced;
            return;
        }
        self.config = value;
    }

    pub fn advance_counter_seq(&mut self) {
        if self.counter_index + 1 < self.counter_sequence.len() {
            self.counter_index += 1;
        }
    }

    pub fn store_trace(&self) -> &[(u64, u64)] {
        &self.stores
    }
}

/// Pure PM timer fake paired with FakeHpetRegs waits.
#[derive(Clone, Debug)]
pub struct FakePmWatchdog {
    pub width: PmTimerWidth,
    pub now: u32,
    pub step: u32,
    pub ready: bool,
}

impl FakePmWatchdog {
    pub fn ready() -> Self {
        Self {
            width: PmTimerWidth::Bits24,
            now: 1000,
            step: 100,
            ready: true,
        }
    }

    pub fn unavailable() -> Self {
        Self {
            width: PmTimerWidth::Bits24,
            now: 0,
            step: 0,
            ready: false,
        }
    }

    pub fn read(&self) -> u32 {
        mask_raw(self.now, self.width)
    }

    pub fn tick(&mut self) {
        self.now = self.now.wrapping_add(self.step);
    }

    pub fn deadline_after_micros(&self, micros: u64) -> Result<PmDeadline, HpetEnableError> {
        if !self.ready {
            return Err(HpetEnableError::WatchdogUnavailable);
        }
        let ticks = micros_to_ticks(micros).map_err(|_| HpetEnableError::WatchdogUnavailable)?;
        if ticks == 0 {
            return Err(HpetEnableError::WatchdogUnavailable);
        }
        deadline_after_ticks(self.read(), ticks, self.width)
            .map_err(|_| HpetEnableError::WatchdogUnavailable)
    }

    pub fn expired(&self, deadline: PmDeadline) -> bool {
        deadline.expired_at(self.read())
    }
}

/// Pure transactional model used by host tests.
#[derive(Clone, Debug)]
pub struct TempEnableModel {
    pub state: HpetEnableState,
    pub config_before: Option<u64>,
    pub config_enabled: Option<u64>,
    pub timer_count: u8,
    pub width: CounterWidth,
}

impl TempEnableModel {
    pub fn new(timer_count: u8, width: CounterWidth) -> Result<Self, HpetEnableError> {
        if timer_count == 0 || timer_count > MAX_HPET_TIMERS {
            return Err(HpetEnableError::InvalidTimerCount);
        }
        Ok(Self {
            state: HpetEnableState::Uninitialized,
            config_before: None,
            config_enabled: None,
            timer_count,
            width,
        })
    }

    fn advance(&mut self, next: HpetEnableState) -> Result<(), HpetEnableError> {
        if self.state.is_terminal() {
            return Err(HpetEnableError::AlreadyTerminal);
        }
        if !self.state.can_advance_to(next) {
            return Err(HpetEnableError::InvalidTransition {
                from: self.state,
                to: next,
            });
        }
        self.state = next;
        Ok(())
    }

    fn reject_no_write(&mut self, err: HpetEnableError) -> HpetEnableError {
        if !self.state.is_terminal() && !self.state.wrote_enable() {
            self.state = HpetEnableState::PreInitRejectedNoWrite;
        }
        err
    }

    fn reject_restore_unproven(&mut self, err: HpetEnableError) -> HpetEnableError {
        if !self.state.is_terminal() {
            self.state = HpetEnableState::PreInitRejectedRestoreUnproven;
        }
        err
    }

    pub fn enter_candidate_disabled(&mut self) -> Result<(), HpetEnableError> {
        self.advance(HpetEnableState::CandidateReadyDisabled)
    }

    pub fn check_bsp_exclusive(
        &mut self,
        is_bsp: bool,
        interrupts_enabled: bool,
    ) -> Result<(), HpetEnableError> {
        if !is_bsp {
            return Err(self.reject_no_write(HpetEnableError::NotBspExclusive));
        }
        if interrupts_enabled {
            return Err(self.reject_no_write(HpetEnableError::InterruptsEnabled));
        }
        self.advance(HpetEnableState::BspExclusiveChecked)
    }

    pub fn snapshot_config(&mut self, config: u64) -> Result<(), HpetEnableError> {
        if config & CFG_ENABLE_CNF != 0 {
            return Err(self.reject_no_write(HpetEnableError::AlreadyEnabledOutOfScope));
        }
        self.config_before = Some(config);
        self.advance(HpetEnableState::ConfigSnapshotted)
    }

    pub fn check_legacy(&mut self) -> Result<(), HpetEnableError> {
        let cfg = self.config_before.unwrap_or(0);
        if cfg & CFG_LEG_RT_CNF != 0 {
            return Err(self.reject_no_write(HpetEnableError::LegacyReplacementActive));
        }
        self.advance(HpetEnableState::LegacyReplacementChecked)
    }

    pub fn check_timers_quiescent(
        &mut self,
        timer_cfgs: &[u64],
    ) -> Result<(), HpetEnableError> {
        if timer_cfgs.len() as u8 != self.timer_count {
            return Err(self.reject_no_write(HpetEnableError::InvalidTimerCount));
        }
        for (i, cfg) in timer_cfgs.iter().enumerate() {
            if *cfg & TN_INT_ENB_CNF != 0 {
                return Err(self.reject_no_write(HpetEnableError::TimerInterruptEnabled {
                    timer: i as u8,
                }));
            }
        }
        self.advance(HpetEnableState::TimersQuiescent)
    }

    pub fn mark_watchdog_ready(&mut self, ready: bool) -> Result<(), HpetEnableError> {
        if !ready {
            return Err(self.reject_no_write(HpetEnableError::WatchdogUnavailable));
        }
        self.advance(HpetEnableState::WatchdogReady)
    }

    pub fn mark_enable_written(&mut self) -> Result<(), HpetEnableError> {
        if self.state.is_terminal() {
            return Err(HpetEnableError::AlreadyTerminal);
        }
        if !self.state.can_advance_to(HpetEnableState::EnableWritten) {
            return Err(HpetEnableError::InvalidTransition {
                from: self.state,
                to: HpetEnableState::EnableWritten,
            });
        }
        let before = self.config_before.ok_or(HpetEnableError::InvalidTransition {
            from: self.state,
            to: HpetEnableState::EnableWritten,
        })?;
        self.config_enabled = Some(config_with_enable(before));
        self.advance(HpetEnableState::EnableWritten)
    }

    pub fn check_enable_readback(&mut self, observed: u64) -> Result<(), HpetEnableError> {
        let expected = self.config_enabled.unwrap_or(0);
        if observed != expected {
            return Err(self.reject_restore_unproven(
                HpetEnableError::EnableReadbackMismatch { expected, observed },
            ));
        }
        self.advance(HpetEnableState::EnableReadbackPassed)
    }

    pub fn mark_progress(&mut self) -> Result<(), HpetEnableError> {
        self.advance(HpetEnableState::CounterProgressObserved)
    }

    pub fn mark_restore_written(&mut self) -> Result<(), HpetEnableError> {
        self.advance(HpetEnableState::RestoreWritten)
    }

    pub fn check_restore_readback(&mut self, observed: u64) -> Result<(), HpetEnableError> {
        let expected = self.config_before.unwrap_or(0);
        if observed != expected {
            return Err(self.reject_restore_unproven(
                HpetEnableError::RestoreReadbackMismatch { expected, observed },
            ));
        }
        self.advance(HpetEnableState::RestoreReadbackPassed)?;
        self.advance(HpetEnableState::Restored)
    }
}

/// Observe HPET progress under a fake PM deadline (host).
pub fn observe_hpet_progress_under_pm_fake(
    hpet: &mut FakeHpetRegs,
    pm: &mut FakePmWatchdog,
    timeout_micros: u64,
) -> Result<(), HpetEnableError> {
    let deadline = pm.deadline_after_micros(timeout_micros)?;
    let width = hpet.width;
    let mut prev = hpet.read_u64(REG_MAIN_COUNTER) & width.mask();
    // Bound host simulation steps far below any claim of fixed-poll timeout.
    // Termination is still deadline-driven via FakePmWatchdog.expired.
    for _ in 0..10_000 {
        hpet.advance_counter_seq();
        pm.tick();
        let curr = hpet.read_u64(REG_MAIN_COUNTER) & width.mask();
        match observe_counter_pair(prev, curr, width) {
            CounterObservation::Progressed { .. } | CounterObservation::ValidWrap { .. } => {
                return Ok(());
            }
            CounterObservation::Stalled => {
                prev = curr;
            }
            CounterObservation::Backwards => {
                return Err(HpetEnableError::CounterInconsistent);
            }
        }
        if pm.expired(deadline) {
            return Err(HpetEnableError::CounterStalled);
        }
    }
    Err(HpetEnableError::CounterStalled)
}

/// Run full pure transaction against fakes (host).
pub fn run_temp_enable_model(
    hpet: &mut FakeHpetRegs,
    pm: &mut FakePmWatchdog,
) -> Result<TempEnableModel, HpetEnableError> {
    let timer_count = hpet.timer_cfgs.len() as u8;
    let mut m = TempEnableModel::new(timer_count, hpet.width)?;
    m.enter_candidate_disabled()?;
    m.check_bsp_exclusive(true, false)?;
    let cfg = hpet.read_u64(REG_GENERAL_CONFIGURATION);
    m.snapshot_config(cfg)?;
    m.check_legacy()?;
    let cfgs: heapless::Vec<u64, 32> = hpet.timer_cfgs.clone();
    m.check_timers_quiescent(&cfgs)?;
    m.mark_watchdog_ready(pm.ready)?;
    m.mark_enable_written()?;
    let enabled = m.config_enabled.unwrap();
    hpet.write_u64(REG_GENERAL_CONFIGURATION, enabled);
    let rb = hpet.read_u64(REG_GENERAL_CONFIGURATION);
    if let Err(e) = m.check_enable_readback(rb) {
        // Explicit restore attempt after enable-path failure.
        if let Some(before) = m.config_before {
            hpet.write_u64(REG_GENERAL_CONFIGURATION, before);
        }
        return Err(e);
    }
    observe_hpet_progress_under_pm_fake(hpet, pm, PROGRESS_TIMEOUT_MICROS)?;
    m.mark_progress()?;
    let before = m.config_before.unwrap();
    hpet.write_u64(REG_GENERAL_CONFIGURATION, before);
    m.mark_restore_written()?;
    let after = hpet.read_u64(REG_GENERAL_CONFIGURATION);
    m.check_restore_readback(after)?;
    Ok(m)
}

// Silence unused import warnings for pure math helpers in some cfgs.
#[allow(dead_code)]
fn _keep_elapsed(a: u32, b: u32, w: PmTimerWidth) -> u32 {
    elapsed_ticks(a, b, w)
}
