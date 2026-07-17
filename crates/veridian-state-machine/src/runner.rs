use crate::generator::DeterministicGenerator;
use crate::model::StateMachineModel;
use alloc::vec::Vec;
use veridian_validation_core::{CompositeInvariantSet, InvariantSet, StepReport, SystemUnderTest};

pub struct StateMachineRunner<M: StateMachineModel, SUT: SystemUnderTest> {
    pub model: M,
    pub sut: SUT,
    pub invariants: CompositeInvariantSet<SUT::Operation, SUT::Outcome, SUT::Snapshot>,
}

pub struct ExecutionReport<Op, O, S> {
    pub seed: u64,
    pub steps: Vec<StepReport<Op, O, S>>,
}

impl<M, SUT> StateMachineRunner<M, SUT>
where
    M: StateMachineModel<Operation = SUT::Operation, Outcome = SUT::Outcome>,
    M::State: PartialEq<SUT::Snapshot>,
    SUT: SystemUnderTest,
    SUT::Operation: Clone,
    SUT::Outcome: Clone,
{
    pub fn run(
        &mut self,
        seed: u64,
        max_steps: usize,
        stop_on_error: bool,
    ) -> ExecutionReport<SUT::Operation, SUT::Outcome, SUT::Snapshot> {
        let mut gen = DeterministicGenerator::new(seed);
        let mut state = M::initial_state();
        let mut steps_report = Vec::new();

        for step_idx in 0..max_steps {
            let available = self.model.available_actions(&state, &mut gen);
            if available.is_empty() {
                break;
            }

            let op_idx = gen.next_usize(available.len());
            let action = available[op_idx].clone();

            let before_snapshot = self.sut.snapshot();
            let outcome = self.sut.apply(action.actor.clone(), &action.operation);
            let after_snapshot = self.sut.snapshot();

            self.model.next_state(&mut state, &action, &outcome);

            let mut violations = Vec::new();
            let obs = veridian_validation_core::StepObservation {
                step: step_idx as u64,
                actor: &action.actor,
                operation: &action.operation,
                before: &before_snapshot,
                outcome: &outcome,
                after: &after_snapshot,
            };
            self.invariants.check(&obs, &mut violations);

            // Expectation divergence check
            match &action.expectation {
                veridian_validation_core::Expectation::AnySuccess => {
                    if !SUT::is_success(&outcome) {
                        violations.push(veridian_validation_core::Violation::new(
                            veridian_validation_core::InvariantId::new("EXPECTATION-SUCCESS"),
                            step_idx as u64,
                            veridian_validation_core::ViolationCategory::StateMismatch,
                            alloc::string::String::from("Expected any success, got failure"),
                        ));
                    }
                }
                veridian_validation_core::Expectation::AnyFailure => {
                    if SUT::is_success(&outcome) {
                        violations.push(veridian_validation_core::Violation::new(
                            veridian_validation_core::InvariantId::new("EXPECTATION-FAILURE"),
                            step_idx as u64,
                            veridian_validation_core::ViolationCategory::StateMismatch,
                            alloc::string::String::from("Expected any failure, got success"),
                        ));
                    }
                }
                veridian_validation_core::Expectation::Exact(expected) => {
                    if expected != &outcome {
                        violations.push(veridian_validation_core::Violation::new(
                            veridian_validation_core::InvariantId::new("EXPECTATION-EXACT"),
                            step_idx as u64,
                            veridian_validation_core::ViolationCategory::StateMismatch,
                            alloc::format!(
                                "Expected exact outcome {:?}, got {:?}",
                                expected,
                                outcome
                            ),
                        ));
                    }
                }
            }

            // Differential runner tipado (Gate 4): direct PartialEq on normalized snapshots
            // (M::State and SUT::Snapshot are the same VfsSnapshot type with explicit normalization)
            if state != after_snapshot {
                violations.push(veridian_validation_core::Violation::new(
                    veridian_validation_core::InvariantId::new("SNAPSHOT-MISMATCH"),
                    step_idx as u64,
                    veridian_validation_core::ViolationCategory::StateMismatch,
                    alloc::string::String::from("Reference snapshot != SUT snapshot"),
                ));
            }

            // Canonical sorting of violations
            violations.sort_by(|a, b| {
                a.invariant
                    .cmp(&b.invariant)
                    .then_with(|| a.context.0.cmp(&b.context.0))
            });

            let has_errors = !violations.is_empty();
            let report = StepReport {
                step: step_idx as u64,
                actor: action.actor,
                kind: action.kind,
                expectation: action.expectation,
                operation: action.operation,
                before_snapshot,
                outcome,
                after_snapshot,
                violations,
            };
            steps_report.push(report);

            if stop_on_error && has_errors {
                break;
            }
        }

        ExecutionReport {
            seed,
            steps: steps_report,
        }
    }
}
