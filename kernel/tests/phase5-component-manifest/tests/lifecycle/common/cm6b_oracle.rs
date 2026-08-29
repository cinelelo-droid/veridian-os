#![allow(dead_code)]

use crate::component_manifest_canonical::{fingerprint_v3, CanonicalManifestV3};
use crate::component_manifest_lifecycle_model::{
    ComponentVersionRelationV1, ResourceLimitRelationV1, RevisionChangeKindV1, RevisionDeltaErrorV1,
};
use crate::component_manifest_types::{
    CapabilityRequest, ComponentId, ComponentVersion, DependencyId, OptionalLimit, ServiceId,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReferenceRevision {
    pub component_id: ComponentId,
    pub component_version: ComponentVersion,
    pub fingerprint: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReferenceFacts {
    pub same_canonical_content: bool,
    pub same_revision_identity: bool,
    pub fingerprint_changed: bool,
    pub version_relation: ComponentVersionRelationV1,
    pub content_changed_without_version_change: bool,
    pub version_only_change: bool,
    pub display_only_change: bool,
    pub execution_declaration_changed: bool,
    pub resource_declaration_changed: bool,
    pub provided_services_added: u8,
    pub provided_services_removed: u8,
    pub required_dependencies_added: u8,
    pub required_dependencies_removed: u8,
    pub capability_requests_added: u8,
    pub capability_requests_removed: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReferenceDelta {
    pub before_revision: ReferenceRevision,
    pub after_revision: ReferenceRevision,
    pub version_relation: ComponentVersionRelationV1,
    pub changed_kinds: Vec<RevisionChangeKindV1>,
    pub memory_relation: ResourceLimitRelationV1,
    pub cpu_relation: ResourceLimitRelationV1,
    pub storage_relation: ResourceLimitRelationV1,
    pub provided_added: Vec<ServiceId>,
    pub provided_removed: Vec<ServiceId>,
    pub required_added: Vec<DependencyId>,
    pub required_removed: Vec<DependencyId>,
    pub capability_added: Vec<CapabilityRequest>,
    pub capability_removed: Vec<CapabilityRequest>,
    pub facts: ReferenceFacts,
}

#[allow(clippy::result_large_err)]
pub fn reference_delta(
    before: &CanonicalManifestV3,
    after: &CanonicalManifestV3,
) -> Result<ReferenceDelta, RevisionDeltaErrorV1> {
    let before_id = before.component_id();
    let after_id = after.component_id();
    if before_id != after_id {
        return Err(RevisionDeltaErrorV1::ComponentIdentityMismatch {
            before: before_id,
            after: after_id,
        });
    }

    let before_revision = ReferenceRevision {
        component_id: before_id,
        component_version: before.component_version(),
        fingerprint: *fingerprint_v3(before).as_bytes(),
    };
    let after_revision = ReferenceRevision {
        component_id: after_id,
        component_version: after.component_version(),
        fingerprint: *fingerprint_v3(after).as_bytes(),
    };
    let version_relation = version_relation(
        &before_revision.component_version,
        &after_revision.component_version,
    );
    let memory_relation = resource_relation(
        before.resource_limits().memory(),
        after.resource_limits().memory(),
    );
    let cpu_relation = resource_relation(
        before.resource_limits().cpu(),
        after.resource_limits().cpu(),
    );
    let storage_relation = resource_relation(
        before.resource_limits().storage(),
        after.resource_limits().storage(),
    );

    let mut changed_kinds = Vec::new();
    if version_relation != ComponentVersionRelationV1::Equal {
        changed_kinds.push(RevisionChangeKindV1::ComponentVersion);
    }
    if before.display_name() != after.display_name() {
        changed_kinds.push(RevisionChangeKindV1::DisplayName);
    }
    if before.architecture() != after.architecture() {
        changed_kinds.push(RevisionChangeKindV1::Architecture);
    }
    if before.execution_backend() != after.execution_backend() {
        changed_kinds.push(RevisionChangeKindV1::ExecutionBackend);
    }
    if memory_relation != ResourceLimitRelationV1::Unchanged {
        changed_kinds.push(RevisionChangeKindV1::MemoryLimit);
    }
    if cpu_relation != ResourceLimitRelationV1::Unchanged {
        changed_kinds.push(RevisionChangeKindV1::CpuLimit);
    }
    if storage_relation != ResourceLimitRelationV1::Unchanged {
        changed_kinds.push(RevisionChangeKindV1::StorageLimit);
    }
    if before.entrypoint() != after.entrypoint() {
        changed_kinds.push(RevisionChangeKindV1::Entrypoint);
    }

    let before_provided: Vec<_> = before.service_dependencies().provided_iter().collect();
    let after_provided: Vec<_> = after.service_dependencies().provided_iter().collect();
    let before_required: Vec<_> = before.service_dependencies().required_iter().collect();
    let after_required: Vec<_> = after.service_dependencies().required_iter().collect();
    let before_capabilities: Vec<_> = before.capability_requests().iter().collect();
    let after_capabilities: Vec<_> = after.capability_requests().iter().collect();

    if before_provided != after_provided {
        changed_kinds.push(RevisionChangeKindV1::ProvidedServices);
    }
    if before_required != after_required {
        changed_kinds.push(RevisionChangeKindV1::RequiredDependencies);
    }
    if before_capabilities != after_capabilities {
        changed_kinds.push(RevisionChangeKindV1::CapabilityRequests);
    }

    let provided_added = difference(&after_provided, &before_provided);
    let provided_removed = difference(&before_provided, &after_provided);
    let required_added = difference(&after_required, &before_required);
    let required_removed = difference(&before_required, &after_required);
    let capability_added = difference(&after_capabilities, &before_capabilities);
    let capability_removed = difference(&before_capabilities, &after_capabilities);
    let same_canonical_content = changed_kinds.is_empty();
    let same_revision_identity = before_revision == after_revision;
    let fingerprint_changed = before_revision.fingerprint != after_revision.fingerprint;
    let version_only_change = changed_kinds.as_slice() == [RevisionChangeKindV1::ComponentVersion];
    let display_only_change = changed_kinds.as_slice() == [RevisionChangeKindV1::DisplayName];
    let execution_declaration_changed = changed_kinds.iter().any(|kind| {
        matches!(
            kind,
            RevisionChangeKindV1::Architecture
                | RevisionChangeKindV1::ExecutionBackend
                | RevisionChangeKindV1::Entrypoint
        )
    });
    let resource_declaration_changed = changed_kinds.iter().any(|kind| {
        matches!(
            kind,
            RevisionChangeKindV1::MemoryLimit
                | RevisionChangeKindV1::CpuLimit
                | RevisionChangeKindV1::StorageLimit
        )
    });
    let facts = ReferenceFacts {
        same_canonical_content,
        same_revision_identity,
        fingerprint_changed,
        version_relation,
        content_changed_without_version_change: version_relation
            == ComponentVersionRelationV1::Equal
            && !same_canonical_content,
        version_only_change,
        display_only_change,
        execution_declaration_changed,
        resource_declaration_changed,
        provided_services_added: provided_added.len() as u8,
        provided_services_removed: provided_removed.len() as u8,
        required_dependencies_added: required_added.len() as u8,
        required_dependencies_removed: required_removed.len() as u8,
        capability_requests_added: capability_added.len() as u8,
        capability_requests_removed: capability_removed.len() as u8,
    };

    Ok(ReferenceDelta {
        before_revision,
        after_revision,
        version_relation,
        changed_kinds,
        memory_relation,
        cpu_relation,
        storage_relation,
        provided_added,
        provided_removed,
        required_added,
        required_removed,
        capability_added,
        capability_removed,
        facts,
    })
}

fn version_relation(
    before: &ComponentVersion,
    after: &ComponentVersion,
) -> ComponentVersionRelationV1 {
    match before.cmp(after) {
        core::cmp::Ordering::Equal => ComponentVersionRelationV1::Equal,
        core::cmp::Ordering::Less => ComponentVersionRelationV1::Forward,
        core::cmp::Ordering::Greater => ComponentVersionRelationV1::Backward,
    }
}

fn resource_relation<T: Copy + Ord>(
    before: OptionalLimit<T>,
    after: OptionalLimit<T>,
) -> ResourceLimitRelationV1 {
    match (before, after) {
        (OptionalLimit::Unspecified, OptionalLimit::Unspecified) => {
            ResourceLimitRelationV1::Unchanged
        }
        (OptionalLimit::Unspecified, OptionalLimit::Limited(_)) => {
            ResourceLimitRelationV1::Introduced
        }
        (OptionalLimit::Limited(_), OptionalLimit::Unspecified) => ResourceLimitRelationV1::Removed,
        (OptionalLimit::Limited(before), OptionalLimit::Limited(after)) => match before.cmp(&after)
        {
            core::cmp::Ordering::Equal => ResourceLimitRelationV1::Unchanged,
            core::cmp::Ordering::Less => ResourceLimitRelationV1::Increased,
            core::cmp::Ordering::Greater => ResourceLimitRelationV1::Decreased,
        },
    }
}

fn difference<T: Copy + PartialEq>(after: &[T], before: &[T]) -> Vec<T> {
    after
        .iter()
        .copied()
        .filter(|value| !before.contains(value))
        .collect()
}
