//! R0.2B-ILD pure model: legacy bootstrap deadline observer.
//!
//! Budget is a count of observations without monotonic AP progress — not wall
//! time. No TSC/HPET/PIT/PM-timer/scheduler source is used. This module does
//! not own the AP state machine; it only classifies observations of the
//! existing authoritative slot stages.

/// Production base budget: observations without progress before final Acquire.
pub const LEGACY_POLL_BUDGET: u64 = 100_000;

/// Stages on the legal post-SIPI AP progress path toward Online, exclusive of
/// the Online target itself. Each may grant at most one budget renewal.
///
/// SipiSent → TrampolineEntered → RustEntered → PerCpuInitialized →
/// SchedulerReady → Online
pub const LEGAL_PROGRESS_STAGES_BEFORE_ONLINE: u32 = 4;

/// Raw stage values matching `ApBootstrapState` (bootstrap_slot.rs).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LegacyApStage {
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

impl LegacyApStage {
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

    pub const fn as_raw(self) -> u32 {
        self as u32
    }

    /// Strict legal forward progress toward Online (slot AP chain).
    pub const fn is_legal_progress_stage(self) -> bool {
        matches!(
            self,
            Self::SipiSent
                | Self::TrampolineEntered
                | Self::RustEntered
                | Self::PerCpuInitialized
                | Self::SchedulerReady
                | Self::Online
        )
    }

    pub const fn is_terminal_failure(self) -> bool {
        matches!(self, Self::Failed | Self::Quarantined)
    }
}

/// Classification of one observed stage relative to a wait target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassifyResult {
    TargetReached,
    ValidProgress,
    NoProgress,
    TerminalFailure,
    Regression,
    Invalid,
}

/// Classify `observed` against `target` and the high-water `last_observed`.
///
/// Does not invent equivalence: only the exact target (or an existing model
/// equivalent — none beyond Online for the Online target) counts as success.
/// Numerically greater terminal/error stages are not success.
pub fn classify_observed_stage(
    target: LegacyApStage,
    last_observed: LegacyApStage,
    observed: LegacyApStage,
) -> ClassifyResult {
    if observed.is_terminal_failure() {
        return ClassifyResult::TerminalFailure;
    }

    if !observed.is_legal_progress_stage() && observed != target {
        // Pre-SIPI leftovers during wait are treated as no-progress if equal
        // to last, otherwise invalid for renewal purposes.
        if observed.as_raw() == last_observed.as_raw() {
            return ClassifyResult::NoProgress;
        }
        if observed.as_raw() < last_observed.as_raw() {
            return ClassifyResult::Regression;
        }
        return ClassifyResult::Invalid;
    }

    if stage_satisfies_target(target, observed) {
        return ClassifyResult::TargetReached;
    }

    let obs = observed.as_raw();
    let last = last_observed.as_raw();

    if obs < last {
        return ClassifyResult::Regression;
    }
    if obs == last {
        return ClassifyResult::NoProgress;
    }

    // obs > last, not target, not terminal.
    if observed.is_legal_progress_stage() && obs <= LegacyApStage::Online.as_raw() {
        return ClassifyResult::ValidProgress;
    }

    ClassifyResult::Invalid
}

/// Whether `observed` satisfies the wait for `target`.
///
/// Online is only satisfied by Online. No synthetic "later stage" success.
fn stage_satisfies_target(target: LegacyApStage, observed: LegacyApStage) -> bool {
    observed == target
}

/// Outcome of the corrected legacy wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegacyWaitOutcome {
    Success,
    SuccessAtFinalObservation,
    LegacyTimeout {
        last_stage: u32,
        renewals: u32,
    },
    TerminalFailure {
        observed: u32,
    },
    WrongState {
        previous: u32,
        observed: u32,
    },
    BudgetConfigError,
}

/// Step result while the observer is still running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObserveStep {
    /// Target reached during normal polling.
    TargetReached,
    /// Target reached on the mandatory final Acquire.
    TargetReachedAtFinal,
    /// Monotonic progress; budget was renewed.
    ProgressRenewed {
        from: u32,
        to: u32,
        renewal: u32,
        budget: u64,
    },
    /// No progress; one budget unit consumed (or zero if already exhausted path).
    NoProgress {
        remaining: u64,
    },
    /// Terminal wait outcome (caller must stop).
    Done(LegacyWaitOutcome),
}

/// Corrected legacy progress-sensitive observer (A + B).
///
/// - A: after budget exhaustion, exactly one final Acquire classification.
/// - B: renew base budget only on strict monotonic legal progress, finite cap.
#[derive(Clone, Debug)]
pub struct LegacyProgressObserver {
    target: LegacyApStage,
    last_observed_stage: LegacyApStage,
    remaining_budget: u64,
    base_budget: u64,
    progress_renewals: u32,
    max_progress_renewals: u32,
    /// True after a final Acquire that found progress and renewed; cleared on
    /// the next non-final path so consecutive finals without progress cannot loop.
    pending_after_final_renewal: bool,
}

impl LegacyProgressObserver {
    /// Start waiting for `target` after an initial Acquire of `initial`.
    ///
    /// `base_budget` must be > 0. `max_progress_renewals` is capped by the
    /// legal stage count toward Online.
    pub fn start(
        target: LegacyApStage,
        initial: LegacyApStage,
        base_budget: u64,
        max_progress_renewals: u32,
    ) -> Result<Self, LegacyWaitOutcome> {
        if base_budget == 0 {
            return Err(LegacyWaitOutcome::BudgetConfigError);
        }
        // Checked: renewals cannot exceed the legal intermediate chain length.
        let max_progress_renewals = core::cmp::min(
            max_progress_renewals,
            LEGAL_PROGRESS_STAGES_BEFORE_ONLINE,
        );
        let obs = Self {
            target,
            last_observed_stage: initial,
            remaining_budget: base_budget,
            base_budget,
            progress_renewals: 0,
            max_progress_renewals,
            pending_after_final_renewal: false,
        };
        // Initial observation may already be success / terminal / etc.
        match classify_observed_stage(target, initial, initial) {
            ClassifyResult::TargetReached => Err(LegacyWaitOutcome::Success),
            ClassifyResult::TerminalFailure => Err(LegacyWaitOutcome::TerminalFailure {
                observed: initial.as_raw(),
            }),
            _ => Ok(obs),
        }
    }

    /// Production constructor: Online target, full budget, full renewal cap.
    pub fn start_online(
        initial: LegacyApStage,
    ) -> Result<Self, LegacyWaitOutcome> {
        Self::start(
            LegacyApStage::Online,
            initial,
            LEGACY_POLL_BUDGET,
            LEGAL_PROGRESS_STAGES_BEFORE_ONLINE,
        )
    }

    pub fn last_observed_stage(&self) -> LegacyApStage {
        self.last_observed_stage
    }

    pub fn remaining_budget(&self) -> u64 {
        self.remaining_budget
    }

    pub fn progress_renewals(&self) -> u32 {
        self.progress_renewals
    }

    pub fn base_budget(&self) -> u64 {
        self.base_budget
    }

    pub fn max_progress_renewals(&self) -> u32 {
        self.max_progress_renewals
    }

    /// Apply one Acquire observation during the normal budget loop.
    pub fn observe(&mut self, raw: u32) -> ObserveStep {
        let Some(observed) = LegacyApStage::from_raw(raw) else {
            return ObserveStep::Done(LegacyWaitOutcome::WrongState {
                previous: self.last_observed_stage.as_raw(),
                observed: raw,
            });
        };
        self.classify_and_apply(observed, false)
    }

    /// Mandatory final Acquire after budget reaches zero.
    pub fn final_observe(&mut self, raw: u32) -> ObserveStep {
        let Some(observed) = LegacyApStage::from_raw(raw) else {
            return ObserveStep::Done(LegacyWaitOutcome::WrongState {
                previous: self.last_observed_stage.as_raw(),
                observed: raw,
            });
        };
        self.classify_and_apply(observed, true)
    }

    fn classify_and_apply(&mut self, observed: LegacyApStage, is_final: bool) -> ObserveStep {
        match classify_observed_stage(self.target, self.last_observed_stage, observed) {
            ClassifyResult::TargetReached => {
                if is_final {
                    ObserveStep::TargetReachedAtFinal
                } else {
                    ObserveStep::TargetReached
                }
            }
            ClassifyResult::TerminalFailure => ObserveStep::Done(LegacyWaitOutcome::TerminalFailure {
                observed: observed.as_raw(),
            }),
            ClassifyResult::Regression | ClassifyResult::Invalid => {
                ObserveStep::Done(LegacyWaitOutcome::WrongState {
                    previous: self.last_observed_stage.as_raw(),
                    observed: observed.as_raw(),
                })
            }
            ClassifyResult::ValidProgress => self.apply_progress(observed, is_final),
            ClassifyResult::NoProgress => {
                if is_final {
                    // Same stage, below target → legacy timeout.
                    ObserveStep::Done(LegacyWaitOutcome::LegacyTimeout {
                        last_stage: self.last_observed_stage.as_raw(),
                        renewals: self.progress_renewals,
                    })
                } else {
                    self.consume_budget_unit()
                }
            }
        }
    }

    fn apply_progress(&mut self, observed: LegacyApStage, is_final: bool) -> ObserveStep {
        if self.progress_renewals >= self.max_progress_renewals {
            // Legitimate advance beyond the finite renewal cap: do not renew;
            // keep last stage so we never re-credit this stage; continue on
            // remaining budget only.
            let from = self.last_observed_stage.as_raw();
            self.last_observed_stage = observed;
            if is_final {
                // Final observation saw progress but cannot renew → timeout
                // with updated last stage (still below target).
                return ObserveStep::Done(LegacyWaitOutcome::LegacyTimeout {
                    last_stage: self.last_observed_stage.as_raw(),
                    renewals: self.progress_renewals,
                });
            }
            // Treat as no-progress for budget purposes (no renewal credit).
            let _ = from;
            return self.consume_budget_unit();
        }

        let from = self.last_observed_stage.as_raw();
        let to = observed.as_raw();
        self.last_observed_stage = observed;

        // Checked renewal counter — cannot overflow past max (u32).
        let next = match self.progress_renewals.checked_add(1) {
            Some(n) if n <= self.max_progress_renewals => n,
            _ => {
                return ObserveStep::Done(LegacyWaitOutcome::BudgetConfigError);
            }
        };
        self.progress_renewals = next;
        // Restore base budget (not additive); saturating assign of known value.
        self.remaining_budget = self.base_budget;
        if is_final {
            self.pending_after_final_renewal = true;
        } else {
            self.pending_after_final_renewal = false;
        }

        ObserveStep::ProgressRenewed {
            from,
            to,
            renewal: self.progress_renewals,
            budget: self.remaining_budget,
        }
    }

    fn consume_budget_unit(&mut self) -> ObserveStep {
        self.remaining_budget = self.remaining_budget.saturating_sub(1);
        ObserveStep::NoProgress {
            remaining: self.remaining_budget,
        }
    }

    /// Drive the observer with a sequence of raw stage observations.
    ///
    /// When `remaining_budget` hits zero, performs exactly one final observation
    /// using the next sequence value if present, else re-observes the last
    /// supplied value (model of a stable published stage).
    ///
    /// Used by host tests with small injectable budgets.
    pub fn run_with_sequence(mut self, sequence: &[u32]) -> LegacyWaitOutcome {
        if sequence.is_empty() {
            return self
                .final_observe(self.last_observed_stage.as_raw())
                .into_outcome();
        }

        let mut idx = 0usize;
        let mut last_raw = sequence[0];

        loop {
            while self.remaining_budget > 0 {
                if idx >= sequence.len() {
                    // Hold last observed stage (AP stalled at last publication).
                    last_raw = sequence[sequence.len() - 1];
                } else {
                    last_raw = sequence[idx];
                    idx = idx.saturating_add(1);
                }
                match self.observe(last_raw) {
                    ObserveStep::TargetReached => return LegacyWaitOutcome::Success,
                    ObserveStep::TargetReachedAtFinal => {
                        return LegacyWaitOutcome::SuccessAtFinalObservation
                    }
                    ObserveStep::ProgressRenewed { .. } | ObserveStep::NoProgress { .. } => {}
                    ObserveStep::Done(outcome) => return outcome,
                }
            }

            // Budget exhausted: exactly one final Acquire.
            let final_raw = if idx < sequence.len() {
                let v = sequence[idx];
                idx = idx.saturating_add(1);
                v
            } else {
                last_raw
            };

            match self.final_observe(final_raw) {
                ObserveStep::TargetReached | ObserveStep::TargetReachedAtFinal => {
                    return LegacyWaitOutcome::SuccessAtFinalObservation
                }
                ObserveStep::ProgressRenewed { .. } => {
                    // Single renewal from final observation; continue normal loop.
                    // Do not issue another final without consuming budget again.
                    continue;
                }
                ObserveStep::NoProgress { .. } => {
                    return LegacyWaitOutcome::LegacyTimeout {
                        last_stage: self.last_observed_stage.as_raw(),
                        renewals: self.progress_renewals,
                    }
                }
                ObserveStep::Done(outcome) => return outcome,
            }
        }
    }
}

impl ObserveStep {
    fn into_outcome(self) -> LegacyWaitOutcome {
        match self {
            ObserveStep::TargetReached => LegacyWaitOutcome::Success,
            ObserveStep::TargetReachedAtFinal => LegacyWaitOutcome::SuccessAtFinalObservation,
            ObserveStep::Done(o) => o,
            ObserveStep::ProgressRenewed { .. } | ObserveStep::NoProgress { .. } => {
                LegacyWaitOutcome::LegacyTimeout {
                    last_stage: 0,
                    renewals: 0,
                }
            }
        }
    }
}

/// Maximum renewals for the pre-I.2 ready path when a monotonic progress
/// stage is available (A.1 stage atomics). Bounded by the legal A.1 chain
/// TrampolineEntered..OnlinePublished (7 stages).
pub const LEGAL_A1_PROGRESS_STAGES: u32 = 7;

/// Binary ready-flag observer (pre-I.2 historical path).
///
/// Success is only `ready == true` (the authoritative ready flag). Optional
/// monotonic `progress_stage` values may renew the budget (finite cap) but
/// never substitute for ready. Final Acquire after budget exhaustion is
/// mandatory.
#[derive(Clone, Debug)]
pub struct LegacyReadyObserver {
    remaining_budget: u64,
    base_budget: u64,
    last_progress: u32,
    progress_renewals: u32,
    max_progress_renewals: u32,
}

impl LegacyReadyObserver {
    pub fn start(base_budget: u64) -> Result<Self, LegacyWaitOutcome> {
        Self::start_with_progress(base_budget, 0, LEGAL_A1_PROGRESS_STAGES)
    }

    pub fn start_with_progress(
        base_budget: u64,
        initial_progress: u32,
        max_progress_renewals: u32,
    ) -> Result<Self, LegacyWaitOutcome> {
        if base_budget == 0 {
            return Err(LegacyWaitOutcome::BudgetConfigError);
        }
        let max_progress_renewals = core::cmp::min(max_progress_renewals, LEGAL_A1_PROGRESS_STAGES);
        Ok(Self {
            remaining_budget: base_budget,
            base_budget,
            last_progress: initial_progress,
            progress_renewals: 0,
            max_progress_renewals,
        })
    }

    pub fn remaining_budget(&self) -> u64 {
        self.remaining_budget
    }

    pub fn progress_renewals(&self) -> u32 {
        self.progress_renewals
    }

    pub fn last_progress(&self) -> u32 {
        self.last_progress
    }

    /// Observe ready flag plus optional monotonic progress stage.
    pub fn observe_ready(&mut self, ready: bool, progress_stage: u32) -> ObserveStep {
        self.apply_ready(ready, progress_stage, false)
    }

    pub fn final_observe_ready(&mut self, ready: bool, progress_stage: u32) -> ObserveStep {
        self.apply_ready(ready, progress_stage, true)
    }

    fn apply_ready(&mut self, ready: bool, progress_stage: u32, is_final: bool) -> ObserveStep {
        if ready {
            return if is_final {
                ObserveStep::TargetReachedAtFinal
            } else {
                ObserveStep::TargetReached
            };
        }

        if progress_stage < self.last_progress {
            return ObserveStep::Done(LegacyWaitOutcome::WrongState {
                previous: self.last_progress,
                observed: progress_stage,
            });
        }

        if progress_stage > self.last_progress {
            if self.progress_renewals >= self.max_progress_renewals {
                self.last_progress = progress_stage;
                if is_final {
                    return ObserveStep::Done(LegacyWaitOutcome::LegacyTimeout {
                        last_stage: self.last_progress,
                        renewals: self.progress_renewals,
                    });
                }
                self.remaining_budget = self.remaining_budget.saturating_sub(1);
                return ObserveStep::NoProgress {
                    remaining: self.remaining_budget,
                };
            }
            let from = self.last_progress;
            self.last_progress = progress_stage;
            let next = match self.progress_renewals.checked_add(1) {
                Some(n) if n <= self.max_progress_renewals => n,
                _ => return ObserveStep::Done(LegacyWaitOutcome::BudgetConfigError),
            };
            self.progress_renewals = next;
            self.remaining_budget = self.base_budget;
            return ObserveStep::ProgressRenewed {
                from,
                to: progress_stage,
                renewal: self.progress_renewals,
                budget: self.remaining_budget,
            };
        }

        // progress_stage == last_progress, not ready
        if is_final {
            ObserveStep::Done(LegacyWaitOutcome::LegacyTimeout {
                last_stage: self.last_progress,
                renewals: self.progress_renewals,
            })
        } else {
            self.remaining_budget = self.remaining_budget.saturating_sub(1);
            ObserveStep::NoProgress {
                remaining: self.remaining_budget,
            }
        }
    }
}

#[cfg(test)]
mod model_unit_tests {
    use super::*;

    #[test]
    fn budget_constant_is_one_hundred_thousand() {
        assert_eq!(LEGACY_POLL_BUDGET, 100_000);
    }

    #[test]
    fn zero_budget_rejected() {
        let err = LegacyProgressObserver::start(
            LegacyApStage::Online,
            LegacyApStage::SipiSent,
            0,
            4,
        );
        assert!(matches!(err, Err(LegacyWaitOutcome::BudgetConfigError)));
    }
}
