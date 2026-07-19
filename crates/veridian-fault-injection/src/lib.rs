#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;
use veridian_validation_core::{
    ActorId, InvariantId, SystemUnderTest, Violation, ViolationCategory,
};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FaultPhase {
    PreCommitRollbackRequired,
    PostCommitStateCommitted,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FaultPointId {
    pub name: String,
    pub phase: FaultPhase,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InjectedFault {
    pub point: FaultPointId,
    pub occurrence: usize,
    pub phase: FaultPhase,
}

impl FaultPointId {
    pub fn pre_commit(name: &str) -> Self {
        Self {
            name: String::from(name),
            phase: FaultPhase::PreCommitRollbackRequired,
        }
    }

    pub fn post_commit(name: &str) -> Self {
        Self {
            name: String::from(name),
            phase: FaultPhase::PostCommitStateCommitted,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultDecision {
    Continue,
    Fail,
}

#[derive(Clone, Debug)]
pub enum FaultConfig {
    /// Disabled fault injection.
    Disabled,
    /// Fails exactly at a specific fault point on the Nth occurrence.
    FailAtOccurrence {
        point: FaultPointId,
        occurrence: usize,
    },
}

#[derive(Clone, Debug)]
pub struct FaultController {
    pub config: FaultConfig,
    pub observed_points: Vec<FaultPointId>,
    pub injected_faults: Vec<InjectedFault>,
}

impl FaultController {
    pub fn new(config: FaultConfig) -> Self {
        Self {
            config,
            observed_points: Vec::new(),
            injected_faults: Vec::new(),
        }
    }

    pub fn check(&mut self, point: FaultPointId) -> FaultDecision {
        self.observed_points.push(point.clone());

        match &self.config {
            FaultConfig::Disabled => FaultDecision::Continue,
            FaultConfig::FailAtOccurrence {
                point: target,
                occurrence,
            } => {
                if target == &point {
                    let count = self.observed_points.iter().filter(|p| *p == target).count();
                    if count == *occurrence {
                        let inj = InjectedFault {
                            point: target.clone(),
                            occurrence: *occurrence,
                            phase: target.phase.clone(),
                        };
                        self.injected_faults.push(inj);
                        return FaultDecision::Fail;
                    }
                }
                FaultDecision::Continue
            }
        }
    }
}

pub trait RollbackCheck<S> {
    fn assert_rollback(state_before: &S, state_after: &S) -> bool;
}

pub struct FaultCampaign<SUT: SystemUnderTest> {
    pub sut: SUT,
}

pub struct CampaignReport<S> {
    pub total_points_observed: usize,
    pub successful_rollbacks: usize,
    pub violations: Vec<Violation>,
    pub final_state: Option<S>,
    pub injected_faults: Vec<InjectedFault>,
    pub outcomes: Vec<(FaultPointId, usize, String)>, // point, occ, outcome summary
}

pub trait FaultInjectableSystem: SystemUnderTest {
    /// Applies an operation with a provided fault controller
    fn apply_with_faults(
        &mut self,
        actor: ActorId,
        operation: &Self::Operation,
        fault_ctrl: &mut FaultController,
    ) -> Self::Outcome;
}

impl<SUT> FaultCampaign<SUT>
where
    SUT: FaultInjectableSystem + Clone,
    SUT::Snapshot: PartialEq,
{
    pub fn new(sut: SUT) -> Self {
        Self { sut }
    }

    pub fn run_operation(
        &self,
        actor: ActorId,
        operation: &SUT::Operation,
    ) -> CampaignReport<SUT::Snapshot> {
        let mut report = CampaignReport {
            total_points_observed: 0,
            successful_rollbacks: 0,
            violations: Vec::new(),
            final_state: None,
            injected_faults: Vec::new(),
            outcomes: Vec::new(),
        };

        let initial_snapshot = self.sut.snapshot();

        // 1. Dry run to collect fault points
        let mut dry_sut = self.sut.clone();
        let mut dry_ctrl = FaultController::new(FaultConfig::Disabled);
        dry_sut.apply_with_faults(actor.clone(), operation, &mut dry_ctrl);

        report.total_points_observed = dry_ctrl.observed_points.len();

        // Count occurrences per point
        let mut occurrences = alloc::collections::BTreeMap::new();
        for p in &dry_ctrl.observed_points {
            *occurrences.entry(p.clone()).or_insert(0) += 1;
        }

        // Baseline successful for postcommit comparison
        let mut baseline_sut = self.sut.clone();
        let _baseline_outcome = baseline_sut.apply(actor.clone(), operation);
        let baseline_snapshot = baseline_sut.snapshot();

        // 2. Systematically fail each occurrence of each point
        for (point, max_occ) in occurrences {
            for occ in 1..=max_occ {
                let mut test_sut = self.sut.clone();
                let mut test_ctrl = FaultController::new(FaultConfig::FailAtOccurrence {
                    point: point.clone(),
                    occurrence: occ,
                });

                let before = test_sut.snapshot();
                let outcome = test_sut.apply_with_faults(actor.clone(), operation, &mut test_ctrl);
                let after = test_sut.snapshot();

                let inj = InjectedFault {
                    point: point.clone(),
                    occurrence: occ,
                    phase: point.phase.clone(),
                };
                report.injected_faults.push(inj.clone());
                report
                    .outcomes
                    .push((point.clone(), occ, alloc::format!("{:?}", outcome)));

                match point.phase {
                    FaultPhase::PreCommitRollbackRequired => {
                        // exact normalized rollback
                        if after != before {
                            report.violations.push(Violation::new(
                                InvariantId::new("FAULT-ROLLBACK"),
                                occ as u64,
                                ViolationCategory::StateMismatch,
                                alloc::format!(
                                    "Precommit rollback not exact at {:?} occ {}",
                                    point.name,
                                    occ
                                ),
                            ));
                        } else {
                            report.successful_rollbacks += 1;
                        }
                    }
                    FaultPhase::PostCommitStateCommitted => {
                        // compare with baseline successful operation, do not auto-accept
                        if after == initial_snapshot {
                            report.violations.push(Violation::new(
                                InvariantId::new("FAULT-POSTCOMMIT"),
                                occ as u64,
                                ViolationCategory::StateMismatch,
                                alloc::format!("Postcommit fault left state as initial (unexpected) at {:?} occ {}", point.name, occ),
                            ));
                        } else if after != baseline_snapshot {
                            // outcome may differ but state must match committed baseline policy
                            report.violations.push(Violation::new(
                                InvariantId::new("FAULT-POSTCOMMIT"),
                                occ as u64,
                                ViolationCategory::StateMismatch,
                                alloc::format!("Postcommit state differs from successful baseline at {:?} occ {}", point.name, occ),
                            ));
                        } else {
                            report.successful_rollbacks += 1;
                        }
                    }
                }
            }
        }

        report.final_state = Some(self.sut.snapshot());
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fault_controller() {
        let mut ctrl = FaultController::new(FaultConfig::Disabled);
        assert_eq!(
            ctrl.check(FaultPointId::pre_commit("A")),
            FaultDecision::Continue
        );

        let mut ctrl = FaultController::new(FaultConfig::FailAtOccurrence {
            point: FaultPointId::pre_commit("B"),
            occurrence: 2,
        });

        assert_eq!(
            ctrl.check(FaultPointId::pre_commit("B")),
            FaultDecision::Continue
        );
        assert_eq!(
            ctrl.check(FaultPointId::pre_commit("A")),
            FaultDecision::Continue
        );
        assert_eq!(
            ctrl.check(FaultPointId::pre_commit("B")),
            FaultDecision::Fail
        );
        assert_eq!(
            ctrl.check(FaultPointId::pre_commit("B")),
            FaultDecision::Continue
        );
    }
}
