#![allow(dead_code)]
//! Test-only oracle helpers that derive expected frame-level tags and values
//! from an assessment via the PRODUCTION GETTERS (never the encoder, length, or
//! fingerprint functions). Used to cross-check the independent inspector.

use crate::component_manifest_canonical::CanonicalEntrypoint;
use crate::component_manifest_lifecycle_model::{
    ComponentVersionRelationV1, ResourceLimitRelationV1, RevisionChangeKindV1,
    UpdateCompatibilityFactsV1,
};
use crate::component_manifest_types::{Architecture, ExecutionBackend};
use crate::component_manifest_update_assessment::UpdateAssessmentV1;

pub fn arch_tag(value: Architecture) -> u8 {
    match value {
        Architecture::X86_64 => 1,
        Architecture::Aarch64 => 2,
        Architecture::ArchitectureIndependent => 3,
    }
}

pub fn backend_tag(value: ExecutionBackend) -> u8 {
    match value {
        ExecutionBackend::Native => 1,
        ExecutionBackend::LinuxGuest => 2,
    }
}

pub fn entrypoint_tag(value: CanonicalEntrypoint) -> u8 {
    match value {
        CanonicalEntrypoint::Native(_) => 1,
        CanonicalEntrypoint::LinuxGuest(_) => 2,
    }
}

pub fn version_relation_tag(value: ComponentVersionRelationV1) -> u8 {
    match value {
        ComponentVersionRelationV1::Equal => 1,
        ComponentVersionRelationV1::Forward => 2,
        ComponentVersionRelationV1::Backward => 3,
    }
}

pub fn resource_relation_tag(value: ResourceLimitRelationV1) -> u8 {
    match value {
        ResourceLimitRelationV1::Unchanged => 1,
        ResourceLimitRelationV1::Introduced => 2,
        ResourceLimitRelationV1::Removed => 3,
        ResourceLimitRelationV1::Increased => 4,
        ResourceLimitRelationV1::Decreased => 5,
    }
}

pub fn changed_kind_tag(value: RevisionChangeKindV1) -> u8 {
    match value {
        RevisionChangeKindV1::ComponentVersion => 1,
        RevisionChangeKindV1::DisplayName => 2,
        RevisionChangeKindV1::Architecture => 3,
        RevisionChangeKindV1::ExecutionBackend => 4,
        RevisionChangeKindV1::MemoryLimit => 5,
        RevisionChangeKindV1::CpuLimit => 6,
        RevisionChangeKindV1::StorageLimit => 7,
        RevisionChangeKindV1::Entrypoint => 8,
        RevisionChangeKindV1::ProvidedServices => 9,
        RevisionChangeKindV1::RequiredDependencies => 10,
        RevisionChangeKindV1::CapabilityRequests => 11,
    }
}

/// Recompute the expected fact flags directly from the fact getters.
pub fn expected_fact_flags(facts: &UpdateCompatibilityFactsV1) -> u16 {
    let mut flags: u16 = 0;
    if facts.same_canonical_content() {
        flags |= 1 << 0;
    }
    if facts.same_revision_identity() {
        flags |= 1 << 1;
    }
    if facts.fingerprint_changed() {
        flags |= 1 << 2;
    }
    if facts.version_changed() {
        flags |= 1 << 3;
    }
    if facts.content_changed_without_version_change() {
        flags |= 1 << 4;
    }
    if facts.version_only_change() {
        flags |= 1 << 5;
    }
    if facts.display_only_change() {
        flags |= 1 << 6;
    }
    if facts.execution_declaration_changed() {
        flags |= 1 << 7;
    }
    if facts.resource_declaration_changed() {
        flags |= 1 << 8;
    }
    flags
}

/// Count field mismatches between an inspector result and the assessment.
///
/// Returns the number of mismatches (0 = fully consistent).
pub fn cross_layer_mismatches(
    assessment: &UpdateAssessmentV1<'_>,
    inspected: &super::inspector::InspectedAssessment,
) -> usize {
    use crate::component_manifest_types::OptionalLimit;
    let mut mismatches = 0;
    let before = assessment.before_manifest();
    let after = assessment.after_manifest();
    let delta = assessment.delta();
    let facts = assessment.facts();

    // Component ID.
    if inspected.component_id != before.component_id().as_bytes() {
        mismatches += 1;
    }
    // Manifest schema versions.
    if inspected.before_manifest_version
        != (
            before.manifest_version().major(),
            before.manifest_version().minor(),
        )
    {
        mismatches += 1;
    }
    if inspected.after_manifest_version
        != (
            after.manifest_version().major(),
            after.manifest_version().minor(),
        )
    {
        mismatches += 1;
    }
    // Versions.
    let bv = before.component_version();
    let av = after.component_version();
    if inspected.before_version.major != bv.major()
        || inspected.before_version.minor != bv.minor()
        || inspected.before_version.patch != bv.patch()
        || inspected.before_version.prerelease != bv.prerelease_bytes()
    {
        mismatches += 1;
    }
    if inspected.after_version.major != av.major()
        || inspected.after_version.minor != av.minor()
        || inspected.after_version.patch != av.patch()
        || inspected.after_version.prerelease != av.prerelease_bytes()
    {
        mismatches += 1;
    }
    // Revision fingerprints.
    if &inspected.before_fingerprint != assessment.before_revision().fingerprint().as_bytes() {
        mismatches += 1;
    }
    if &inspected.after_fingerprint != assessment.after_revision().fingerprint().as_bytes() {
        mismatches += 1;
    }
    // Display.
    if inspected.before_display != before.display_name().map(|d| d.as_bytes().to_vec()) {
        mismatches += 1;
    }
    if inspected.after_display != after.display_name().map(|d| d.as_bytes().to_vec()) {
        mismatches += 1;
    }
    // Architecture / backend.
    if inspected.before_architecture != arch_tag(before.architecture())
        || inspected.after_architecture != arch_tag(after.architecture())
    {
        mismatches += 1;
    }
    if inspected.before_backend != backend_tag(before.execution_backend())
        || inspected.after_backend != backend_tag(after.execution_backend())
    {
        mismatches += 1;
    }
    // Resources.
    let opt_u64 = |o: OptionalLimit<crate::component_manifest_types::ByteCount>| match o {
        OptionalLimit::Unspecified => None,
        OptionalLimit::Limited(v) => Some(v.get()),
    };
    let opt_u32 = |o: OptionalLimit<crate::component_manifest_types::MilliCores>| match o {
        OptionalLimit::Unspecified => None,
        OptionalLimit::Limited(v) => Some(v.get()),
    };
    if inspected.before_memory != opt_u64(before.resource_limits().memory())
        || inspected.after_memory != opt_u64(after.resource_limits().memory())
    {
        mismatches += 1;
    }
    if inspected.before_cpu != opt_u32(before.resource_limits().cpu())
        || inspected.after_cpu != opt_u32(after.resource_limits().cpu())
    {
        mismatches += 1;
    }
    if inspected.before_storage != opt_u64(before.resource_limits().storage())
        || inspected.after_storage != opt_u64(after.resource_limits().storage())
    {
        mismatches += 1;
    }
    // Entrypoints.
    let ep_target = |e: CanonicalEntrypoint| match e {
        CanonicalEntrypoint::Native(s) => s.as_bytes().to_vec(),
        CanonicalEntrypoint::LinuxGuest(p) => p.as_bytes().to_vec(),
    };
    if inspected.before_entrypoint.tag != entrypoint_tag(before.entrypoint())
        || inspected.before_entrypoint.target != ep_target(before.entrypoint())
    {
        mismatches += 1;
    }
    if inspected.after_entrypoint.tag != entrypoint_tag(after.entrypoint())
        || inspected.after_entrypoint.target != ep_target(after.entrypoint())
    {
        mismatches += 1;
    }
    // Relations.
    if inspected.version_relation != version_relation_tag(delta.version_relation()) {
        mismatches += 1;
    }
    if inspected.resource_relations[0] != resource_relation_tag(delta.memory_limit_relation())
        || inspected.resource_relations[1] != resource_relation_tag(delta.cpu_limit_relation())
        || inspected.resource_relations[2] != resource_relation_tag(delta.storage_limit_relation())
    {
        mismatches += 1;
    }
    // Changed kinds.
    let expected_kinds: Vec<u8> = delta.changed_iter().map(changed_kind_tag).collect();
    if inspected.changed_kinds != expected_kinds {
        mismatches += 1;
    }
    // Set items.
    let provided = delta.provided_services();
    let exp_prov_added: Vec<_> = provided.added_iter().collect();
    let exp_prov_removed: Vec<_> = provided.removed_iter().collect();
    if inspected.provided_added != exp_prov_added || inspected.provided_removed != exp_prov_removed
    {
        mismatches += 1;
    }
    let required = delta.required_dependencies();
    let exp_req_added: Vec<_> = required.added_iter().collect();
    let exp_req_removed: Vec<_> = required.removed_iter().collect();
    if inspected.required_added != exp_req_added || inspected.required_removed != exp_req_removed {
        mismatches += 1;
    }
    let capabilities = delta.capability_requests();
    let exp_cap_added: Vec<_> = capabilities.added_iter().collect();
    let exp_cap_removed: Vec<_> = capabilities.removed_iter().collect();
    if inspected.capability_added != exp_cap_added
        || inspected.capability_removed != exp_cap_removed
    {
        mismatches += 1;
    }
    // Fact flags.
    if inspected.facts_flags != expected_fact_flags(facts) {
        mismatches += 1;
    }
    // Set counts vs fact counters.
    if inspected.provided_added.len() != facts.provided_services_added() as usize
        || inspected.provided_removed.len() != facts.provided_services_removed() as usize
        || inspected.required_added.len() != facts.required_dependencies_added() as usize
        || inspected.required_removed.len() != facts.required_dependencies_removed() as usize
        || inspected.capability_added.len() != facts.capability_requests_added() as usize
        || inspected.capability_removed.len() != facts.capability_requests_removed() as usize
    {
        mismatches += 1;
    }

    mismatches
}
