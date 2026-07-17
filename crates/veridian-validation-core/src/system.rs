use crate::ActorId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Setup,
    Api,
    InvalidApi,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expectation<O> {
    AnySuccess,
    AnyFailure,
    Exact(O),
}

/// Abstração genérica do sistema sob teste.
pub trait SystemUnderTest {
    type Operation;
    type Outcome: Clone + Eq + core::fmt::Debug;
    type Snapshot: Clone + Eq;

    /// Verifica se o resultado é considerado um sucesso genérico.
    fn is_success(outcome: &Self::Outcome) -> bool;

    /// Aplica uma operação no contexto de um ator e retorna o seu resultado.
    fn apply(&mut self, actor: ActorId, operation: &Self::Operation) -> Self::Outcome;

    /// Produz um snapshot canônico e determinístico do estado relevante.
    fn snapshot(&self) -> Self::Snapshot;
}
