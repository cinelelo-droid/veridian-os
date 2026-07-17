use crate::Violation;
use alloc::vec::Vec;

use crate::id::ActorId;

pub struct StepObservation<'a, Op, O, S> {
    pub step: u64,
    pub actor: &'a ActorId,
    pub operation: &'a Op,
    pub before: &'a S,
    pub outcome: &'a O,
    pub after: &'a S,
}

/// Define a verificação de invariantes sobre um snapshot.
pub trait InvariantSet<Op, O, S> {
    /// Verifica as propriedades após a execução de uma operação.
    fn check(&self, obs: &StepObservation<'_, Op, O, S>, output: &mut Vec<Violation>);
}

/// Permite combinar várias definições de invariantes.
pub struct CompositeInvariantSet<Op, O, S> {
    sets: Vec<alloc::boxed::Box<dyn InvariantSet<Op, O, S>>>,
}

impl<Op, O, S> CompositeInvariantSet<Op, O, S> {
    pub fn new() -> Self {
        Self { sets: Vec::new() }
    }

    pub fn add<I: InvariantSet<Op, O, S> + 'static>(&mut self, invariant: I) {
        self.sets.push(alloc::boxed::Box::new(invariant));
    }
}

impl<Op, O, S> InvariantSet<Op, O, S> for CompositeInvariantSet<Op, O, S> {
    fn check(&self, obs: &StepObservation<'_, Op, O, S>, output: &mut Vec<Violation>) {
        for set in &self.sets {
            set.check(obs, output);
        }
    }
}

impl<Op, O, S> Default for CompositeInvariantSet<Op, O, S> {
    fn default() -> Self {
        Self::new()
    }
}
