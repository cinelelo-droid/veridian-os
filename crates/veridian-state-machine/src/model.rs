use crate::generator::DeterministicGenerator;
use alloc::vec::Vec;
use veridian_validation_core::{ActionKind, ActorId, Expectation};

#[derive(Clone, Debug)]
pub struct ModelAction<Op, O> {
    pub actor: ActorId,
    pub operation: Op,
    pub kind: ActionKind,
    pub expectation: Expectation<O>,
}

/// Define um modelo de estados para gerar operações determinísticas.
pub trait StateMachineModel {
    type Operation: Clone;
    type State;
    type Outcome: Clone;

    /// Cria o estado lógico inicial.
    fn initial_state() -> Self::State;

    /// Gera as possíveis ações válidas no estado atual.
    fn available_actions(
        &self,
        state: &Self::State,
        gen: &mut DeterministicGenerator,
    ) -> Vec<ModelAction<Self::Operation, Self::Outcome>>;

    /// Atualiza o estado lógico depois de aplicar uma ação e obter um resultado.
    fn next_state(
        &self,
        state: &mut Self::State,
        action: &ModelAction<Self::Operation, Self::Outcome>,
        outcome: &Self::Outcome,
    );
}
