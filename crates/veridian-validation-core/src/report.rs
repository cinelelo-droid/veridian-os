use crate::{ActionKind, ActorId, Expectation, Violation};
use alloc::vec::Vec;

/// Registo determinístico do resultado de uma operação.
#[derive(Clone, Debug)]
pub struct StepReport<Op, O, S> {
    pub step: u64,
    pub actor: ActorId,
    pub kind: ActionKind,
    pub expectation: Expectation<O>,
    pub operation: Op,
    pub before_snapshot: S,
    pub outcome: O,
    pub after_snapshot: S,
    pub violations: Vec<Violation>,
}

impl<Op, O, S> StepReport<Op, O, S> {
    pub fn is_valid(&self) -> bool {
        self.violations.is_empty()
    }
}
