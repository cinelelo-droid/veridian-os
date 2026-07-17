#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod id;
pub mod invariant;
pub mod report;
pub mod system;
pub mod violation;

pub use id::*;
pub use invariant::*;
pub use report::*;
pub use system::*;
pub use violation::*;

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::String;
    use alloc::vec::Vec;

    #[derive(Clone, PartialEq, Eq)]
    struct DummySnapshot(u32);

    struct DummySystem {
        state: u32,
    }

    impl SystemUnderTest for DummySystem {
        type Operation = u32;
        type Outcome = Result<(), ()>;
        type Snapshot = DummySnapshot;

        fn is_success(outcome: &Self::Outcome) -> bool {
            outcome.is_ok()
        }

        fn apply(&mut self, _actor: ActorId, operation: &Self::Operation) -> Self::Outcome {
            self.state += operation;
            Ok(())
        }

        fn snapshot(&self) -> Self::Snapshot {
            DummySnapshot(self.state)
        }
    }

    struct MaxStateInvariant;

    impl InvariantSet<u32, Result<(), ()>, DummySnapshot> for MaxStateInvariant {
        fn check(
            &self,
            obs: &crate::invariant::StepObservation<'_, u32, Result<(), ()>, DummySnapshot>,
            output: &mut Vec<Violation>,
        ) {
            if obs.after.0 > 10 {
                output.push(Violation::new(
                    InvariantId::new("MAX-10"),
                    obs.step,
                    ViolationCategory::Safety,
                    String::from("State exceeded 10"),
                ));
            }
        }
    }

    #[test]
    fn test_core_abstractions() {
        let mut sys = DummySystem { state: 0 };
        let mut invs = CompositeInvariantSet::new();
        invs.add(MaxStateInvariant);

        let actor = ActorId(1);
        let op = 5;
        let before = sys.snapshot();
        let outcome = sys.apply(actor.clone(), &op);
        let after = sys.snapshot();

        let mut violations = Vec::new();
        let obs1 = StepObservation {
            step: 1,
            actor: &actor,
            operation: &op,
            before: &before,
            outcome: &outcome,
            after: &after,
        };
        invs.check(&obs1, &mut violations);

        let report = StepReport {
            step: 1,
            actor: actor.clone(),
            kind: ActionKind::Api,
            expectation: Expectation::AnySuccess,
            operation: op,
            before_snapshot: before,
            outcome,
            after_snapshot: after,
            violations,
        };

        assert!(report.is_valid());

        // Break invariant
        let op2 = 6;
        let before2 = sys.snapshot();
        let outcome2 = sys.apply(actor.clone(), &op2);
        let after2 = sys.snapshot();
        let mut violations2 = Vec::new();
        let obs2 = StepObservation {
            step: 2,
            actor: &actor,
            operation: &op2,
            before: &before2,
            outcome: &outcome2,
            after: &after2,
        };
        invs.check(&obs2, &mut violations2);

        assert_eq!(violations2.len(), 1);
        assert_eq!(violations2[0].invariant.0, "MAX-10");
        assert_eq!(violations2[0].step, 2);
    }
}
