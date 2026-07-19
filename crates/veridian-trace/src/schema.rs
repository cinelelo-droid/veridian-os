use serde::{Deserialize, Serialize};
use std::string::String;
use std::vec::Vec;

/// Canonical digest algorithm identifier for all traces and replays.
pub const DIGEST_ALGORITHM: &str = "fnv1a64-canonical-json-v1";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TraceHeader {
    pub schema_version: u32,
    pub model_version: String,
    /// Must be exactly DIGEST_ALGORITHM for supported replay
    pub digest_algorithm: String,
    pub seed: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct NormalizedInput {
    pub op_kind: String,
    pub pid_source: Option<u64>,
    pub pid_target: Option<u64>,
    pub handle: Option<u64>,
    pub rights: Option<u32>,
    pub delivery_id: Option<u64>,
}

/// Typed flag for setup vs normal ops (to protect indispensable setup in shrink without Debug inference).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Copy)]
pub enum ActionKind {
    Setup,
    Operation,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum FaultDecisionTrace {
    Continue,
    Fail {
        point: String,
        occurrence: usize,
        phase: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct SnapshotDto {
    pub processes: Vec<u64>,
    pub contexts: Vec<u64>,
    pub num_handles: usize,
    pub num_deliveries: usize,
    pub next_id: u64,
    // Full VFS state for differential replay per Gate 1/2
    pub process_contexts: std::collections::BTreeMap<u64, u64>,
    pub context_epochs: std::collections::BTreeMap<u64, u64>,
    pub process_creds: std::collections::BTreeMap<u64, u32>,
    pub handles: std::collections::BTreeMap<u64, Vec<HandleSnapshotDto>>,
    pub deliveries: std::collections::BTreeMap<u64, DeliverySnapshotDto>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct HandleSnapshotDto {
    pub handle: u64,
    pub object_id: u64,
    pub rights: u32,
    pub activation: u32,
    pub offset: u64,
    pub flags: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeliverySnapshotDto {
    pub delivery_id: u64,
    pub mode: u32,
    pub state: u32,
    pub source_pid: u64,
    pub target_pid: u64,
    pub source_handle: u64,
    pub target_handle: u64,
    pub source_context_id: u64,
    pub source_epoch: u64,
    pub target_context_id: u64,
    pub target_epoch: u64,
    pub granted_rights: u32,
    pub pending_target_metadata: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TraceStep<O, Out> {
    pub step: u64,
    pub actor: u64,
    pub operation: O,
    pub normalized_input: Option<NormalizedInput>,
    pub outcome: Out,
    pub outcome_digest: String,
    pub fault_decision: Option<FaultDecisionTrace>,
    pub snapshot_digest: String,
    pub snapshot: Option<SnapshotDto>,
    pub violations: Vec<TraceViolation>,
    #[serde(default)]
    pub action_kind: Option<ActionKind>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TraceViolation {
    pub invariant_id: String,
    pub category: String,
    pub context: String,
    pub actor: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ViolationCategoryTrace {
    Safety,
    ResourceLeak,
    StateMismatch,
    Other(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ViolationContextDto {
    pub step: u64,
    pub invariant: String,
    pub details: String,
}

/// Production FailureSignature for real shrinker (Gate 3)
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FailureSignature {
    pub invariant_id: String,
    pub category: String,
    pub context_class: String,
    pub diff_kind: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum TraceEntry<O, Out> {
    Header(TraceHeader),
    Step(Box<TraceStep<O, Out>>),
}

/// Structured observation produced by replay executor for direct comparison against TraceStep.
/// Enables elimination of fakable compare callbacks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayObservation<Op, Out, Snap> {
    pub actor: u64,
    pub operation: Op,
    pub normalized_input: Option<NormalizedInput>,
    pub outcome: Out,
    pub snapshot: Snap,
    pub fault_decision: Option<FaultDecisionTrace>,
    pub violations: Vec<TraceViolation>,
}

/// Simple FNV-1a 64-bit string hasher for deterministic digests without external dependencies.
pub fn compute_digest(input: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in input.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    std::format!("{:016x}", hash)
}
