use crate::{ActorId, InvariantId};
use alloc::string::String;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViolationCategory {
    Safety,
    Liveness,
    ResourceLeak,
    StateMismatch,
    AbiContract,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViolationContext(pub String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    pub invariant: InvariantId,
    pub step: u64,
    pub actor: Option<ActorId>,
    pub category: ViolationCategory,
    pub context: ViolationContext,
}

impl Violation {
    pub fn new(
        invariant: InvariantId,
        step: u64,
        category: ViolationCategory,
        context: String,
    ) -> Self {
        Self {
            invariant,
            step,
            actor: None,
            category,
            context: ViolationContext(context),
        }
    }

    pub fn with_actor(mut self, actor: ActorId) -> Self {
        self.actor = Some(actor);
        self
    }
}
