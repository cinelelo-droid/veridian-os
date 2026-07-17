#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod generator;
pub mod model;
pub mod runner;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::DeterministicGenerator;
    use alloc::string::String;
    use alloc::vec;
    use alloc::vec::Vec;
    use model::{ModelAction, StateMachineModel};
    use veridian_validation_core::{
        ActionKind, ActorId, CompositeInvariantSet, Expectation, InvariantId, InvariantSet,
        SystemUnderTest, Violation, ViolationCategory,
    };

    #[derive(Clone)]
    enum Op {
        Inc,
        Dec,
    }

    struct CounterModel;

    impl StateMachineModel for CounterModel {
        type Operation = Op;
        type State = i32;
        type Outcome = Result<(), ()>;

        fn initial_state() -> Self::State {
            0
        }

        fn available_actions(
            &self,
            state: &Self::State,
            _gen: &mut DeterministicGenerator,
        ) -> Vec<ModelAction<Self::Operation, Self::Outcome>> {
            let actor = ActorId(0);
            if *state == 0 {
                vec![ModelAction {
                    actor,
                    operation: Op::Inc,
                    kind: ActionKind::Api,
                    expectation: Expectation::AnySuccess,
                }]
            } else {
                vec![ModelAction {
                    actor,
                    operation: Op::Dec,
                    kind: ActionKind::Api,
                    expectation: Expectation::AnySuccess,
                }]
            }
        }

        fn next_state(
            &self,
            state: &mut Self::State,
            action: &ModelAction<Self::Operation, Self::Outcome>,
            outcome: &Self::Outcome,
        ) {
            if outcome.is_ok() {
                match action.operation {
                    Op::Inc => *state += 1,
                    Op::Dec => *state -= 1,
                }
            }
        }
    }

    struct CounterSystem {
        val: i32,
    }

    impl SystemUnderTest for CounterSystem {
        type Operation = Op;
        type Outcome = Result<(), ()>;
        type Snapshot = i32;

        fn is_success(outcome: &Self::Outcome) -> bool {
            outcome.is_ok()
        }

        fn apply(&mut self, _actor: ActorId, operation: &Self::Operation) -> Self::Outcome {
            match operation {
                Op::Inc => self.val += 1,
                Op::Dec => self.val -= 1,
            }
            Ok(())
        }

        fn snapshot(&self) -> Self::Snapshot {
            self.val
        }
    }

    struct PositiveInvariant;

    impl InvariantSet<Op, Result<(), ()>, i32> for PositiveInvariant {
        fn check(
            &self,
            obs: &veridian_validation_core::StepObservation<'_, Op, Result<(), ()>, i32>,
            output: &mut Vec<Violation>,
        ) {
            if *obs.after < 0 {
                output.push(Violation::new(
                    InvariantId::new("POS-001"),
                    0,
                    ViolationCategory::Safety,
                    String::from("Negative state"),
                ));
            }
        }
    }

    #[test]
    fn test_runner() {
        let model = CounterModel;
        let sut = CounterSystem { val: 0 };
        let mut invs = CompositeInvariantSet::new();
        invs.add(PositiveInvariant);

        let mut runner = runner::StateMachineRunner {
            model,
            sut,
            invariants: invs,
        };

        let report = runner.run(42, 10, true);
        assert_eq!(report.steps.len(), 10);
        for step in report.steps {
            assert!(step.is_valid());
            assert!(step.after_snapshot >= 0);
        }
    }
}
