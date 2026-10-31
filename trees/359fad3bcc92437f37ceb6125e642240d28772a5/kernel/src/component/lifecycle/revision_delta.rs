//! CM-6B borrowed revision-delta and fact projection model.
//!
//! This module compares two canonical V3 declaration models. It reports
//! structural facts only: it does not decide whether an update may occur,
//! execute an update, grant authority, or interact with lifecycle state.

use super::ComponentRevisionV1;
use crate::component::canonical::{
    CanonicalCapabilityRequests, CanonicalManifestV3, CanonicalServiceDependencies,
};
use crate::component::types::{
    CapabilityRequest, ComponentId, ComponentVersion, DependencyId, OptionalLimit, ServiceId,
};
use core::cmp::Ordering;

/// Ordering relation of two component versions.
///
/// This is SemVer ordering only. It is not an operational update decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComponentVersionRelationV1 {
    /// The versions compare equal.
    Equal,
    /// The after version sorts later than the before version.
    Forward,
    /// The after version sorts earlier than the before version.
    Backward,
}

/// Declaration direction of one resource limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceLimitRelationV1 {
    /// Both declarations have the same presence and value.
    Unchanged,
    /// The after declaration introduces a finite limit.
    Introduced,
    /// The after declaration removes a finite limit.
    Removed,
    /// The after finite limit is numerically greater.
    Increased,
    /// The after finite limit is numerically smaller.
    Decreased,
}

/// One canonical dimension that differs between two same-component manifests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevisionChangeKindV1 {
    /// Component version differs.
    ComponentVersion,
    /// Display-name presence or value differs.
    DisplayName,
    /// Architecture differs.
    Architecture,
    /// Execution backend differs.
    ExecutionBackend,
    /// Memory declaration differs.
    MemoryLimit,
    /// CPU declaration differs.
    CpuLimit,
    /// Storage declaration differs.
    StorageLimit,
    /// Entrypoint kind or target differs.
    Entrypoint,
    /// Provided service set differs.
    ProvidedServices,
    /// Required dependency set differs.
    RequiredDependencies,
    /// Capability request set differs.
    CapabilityRequests,
}

/// Error returned when the manifests are not revisions of the same component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevisionDeltaErrorV1 {
    /// The before and after component identities differ.
    ComponentIdentityMismatch {
        /// Identity in the before manifest.
        before: ComponentId,
        /// Identity in the after manifest.
        after: ComponentId,
    },
}

/// Borrowed facts about changes to the provided service set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProvidedServiceDeltaV1<'a> {
    before: &'a CanonicalServiceDependencies,
    after: &'a CanonicalServiceDependencies,
    added_len: u8,
    removed_len: u8,
}

impl<'a> ProvidedServiceDeltaV1<'a> {
    const fn new(
        before: &'a CanonicalServiceDependencies,
        after: &'a CanonicalServiceDependencies,
        added_len: u8,
        removed_len: u8,
    ) -> Self {
        Self {
            before,
            after,
            added_len,
            removed_len,
        }
    }

    /// Number of services present only in the after manifest.
    pub const fn added_len(&self) -> u8 {
        self.added_len
    }

    /// Number of services present only in the before manifest.
    pub const fn removed_len(&self) -> u8 {
        self.removed_len
    }

    /// Whether no service was added or removed.
    pub const fn is_empty(&self) -> bool {
        self.added_len == 0 && self.removed_len == 0
    }

    /// Return the indexed service from the canonical after-order added view.
    pub fn added_at(&self, index: u8) -> Option<ServiceId> {
        nth_added_service(self.before, self.after, index)
    }

    /// Return the indexed service from the canonical before-order removed view.
    pub fn removed_at(&self, index: u8) -> Option<ServiceId> {
        nth_removed_service(self.before, self.after, index)
    }

    /// Iterate added services in canonical after order.
    pub fn added_iter(&self) -> impl Iterator<Item = ServiceId> + '_ {
        (0..self.added_len).filter_map(|index| self.added_at(index))
    }

    /// Iterate removed services in canonical before order.
    pub fn removed_iter(&self) -> impl Iterator<Item = ServiceId> + '_ {
        (0..self.removed_len).filter_map(|index| self.removed_at(index))
    }
}

/// Borrowed facts about changes to required dependency declarations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequiredDependencyDeltaV1<'a> {
    before: &'a CanonicalServiceDependencies,
    after: &'a CanonicalServiceDependencies,
    added_len: u8,
    removed_len: u8,
}

impl<'a> RequiredDependencyDeltaV1<'a> {
    const fn new(
        before: &'a CanonicalServiceDependencies,
        after: &'a CanonicalServiceDependencies,
        added_len: u8,
        removed_len: u8,
    ) -> Self {
        Self {
            before,
            after,
            added_len,
            removed_len,
        }
    }

    /// Number of dependencies present only in the after manifest.
    pub const fn added_len(&self) -> u8 {
        self.added_len
    }

    /// Number of dependencies present only in the before manifest.
    pub const fn removed_len(&self) -> u8 {
        self.removed_len
    }

    /// Whether no dependency was added or removed.
    pub const fn is_empty(&self) -> bool {
        self.added_len == 0 && self.removed_len == 0
    }

    /// Return the indexed dependency from canonical after order.
    pub fn added_at(&self, index: u8) -> Option<DependencyId> {
        nth_added_dependency(self.before, self.after, index)
    }

    /// Return the indexed dependency from canonical before order.
    pub fn removed_at(&self, index: u8) -> Option<DependencyId> {
        nth_removed_dependency(self.before, self.after, index)
    }

    /// Iterate added dependencies in canonical after order.
    pub fn added_iter(&self) -> impl Iterator<Item = DependencyId> + '_ {
        (0..self.added_len).filter_map(|index| self.added_at(index))
    }

    /// Iterate removed dependencies in canonical before order.
    pub fn removed_iter(&self) -> impl Iterator<Item = DependencyId> + '_ {
        (0..self.removed_len).filter_map(|index| self.removed_at(index))
    }
}

/// Borrowed facts about changes to capability request declarations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapabilityRequestDeltaV1<'a> {
    before: &'a CanonicalCapabilityRequests,
    after: &'a CanonicalCapabilityRequests,
    added_len: u8,
    removed_len: u8,
}

impl<'a> CapabilityRequestDeltaV1<'a> {
    const fn new(
        before: &'a CanonicalCapabilityRequests,
        after: &'a CanonicalCapabilityRequests,
        added_len: u8,
        removed_len: u8,
    ) -> Self {
        Self {
            before,
            after,
            added_len,
            removed_len,
        }
    }

    /// Number of requests present only in the after manifest.
    pub const fn added_len(&self) -> u8 {
        self.added_len
    }

    /// Number of requests present only in the before manifest.
    pub const fn removed_len(&self) -> u8 {
        self.removed_len
    }

    /// Whether no request was added or removed.
    pub const fn is_empty(&self) -> bool {
        self.added_len == 0 && self.removed_len == 0
    }

    /// Return the indexed request from canonical after order.
    pub fn added_at(&self, index: u8) -> Option<CapabilityRequest> {
        nth_added_capability(self.before, self.after, index)
    }

    /// Return the indexed request from canonical before order.
    pub fn removed_at(&self, index: u8) -> Option<CapabilityRequest> {
        nth_removed_capability(self.before, self.after, index)
    }

    /// Iterate added requests in canonical after order.
    pub fn added_iter(&self) -> impl Iterator<Item = CapabilityRequest> + '_ {
        (0..self.added_len).filter_map(|index| self.added_at(index))
    }

    /// Iterate removed requests in canonical before order.
    pub fn removed_iter(&self) -> impl Iterator<Item = CapabilityRequest> + '_ {
        (0..self.removed_len).filter_map(|index| self.removed_at(index))
    }
}

/// Borrowed, bounded structural delta between two canonical V3 manifests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevisionDeltaV1<'a> {
    before: &'a CanonicalManifestV3,
    after: &'a CanonicalManifestV3,
    before_revision: ComponentRevisionV1,
    after_revision: ComponentRevisionV1,
    version_relation: ComponentVersionRelationV1,
    memory_relation: ResourceLimitRelationV1,
    cpu_relation: ResourceLimitRelationV1,
    storage_relation: ResourceLimitRelationV1,
    changed_kinds: [Option<RevisionChangeKindV1>; 11],
    changed_len: u8,
    provided_added: u8,
    provided_removed: u8,
    required_added: u8,
    required_removed: u8,
    capability_added: u8,
    capability_removed: u8,
}

impl<'a> RevisionDeltaV1<'a> {
    /// Return the borrowed before manifest.
    pub const fn before_manifest(&self) -> &'a CanonicalManifestV3 {
        self.before
    }

    /// Return the borrowed after manifest.
    pub const fn after_manifest(&self) -> &'a CanonicalManifestV3 {
        self.after
    }

    /// Return the revision derived from the before manifest.
    pub const fn before_revision(&self) -> &ComponentRevisionV1 {
        &self.before_revision
    }

    /// Return the revision derived from the after manifest.
    pub const fn after_revision(&self) -> &ComponentRevisionV1 {
        &self.after_revision
    }

    /// Return the SemVer ordering relation.
    pub const fn version_relation(&self) -> ComponentVersionRelationV1 {
        self.version_relation
    }

    /// Return the memory declaration relation.
    pub const fn memory_limit_relation(&self) -> ResourceLimitRelationV1 {
        self.memory_relation
    }

    /// Return the CPU declaration relation.
    pub const fn cpu_limit_relation(&self) -> ResourceLimitRelationV1 {
        self.cpu_relation
    }

    /// Return the storage declaration relation.
    pub const fn storage_limit_relation(&self) -> ResourceLimitRelationV1 {
        self.storage_relation
    }

    /// Return the number of changed canonical dimensions.
    pub const fn changed_len(&self) -> u8 {
        self.changed_len
    }

    /// Return a changed dimension in normative order.
    pub const fn changed_at(&self, index: u8) -> Option<RevisionChangeKindV1> {
        if (index as usize) < self.changed_len as usize {
            self.changed_kinds[index as usize]
        } else {
            None
        }
    }

    /// Iterate changed dimensions in normative order.
    pub fn changed_iter(&self) -> impl Iterator<Item = RevisionChangeKindV1> + '_ {
        self.changed_kinds[..self.changed_len as usize]
            .iter()
            .filter_map(|kind| *kind)
    }

    /// Whether all canonical declaration dimensions compare equal.
    pub const fn is_empty(&self) -> bool {
        self.changed_len == 0
    }

    /// Whether both derived revision identities compare equal.
    pub fn same_revision_identity(&self) -> bool {
        self.before_revision == self.after_revision
    }

    /// Whether the derived canonical fingerprints differ.
    pub fn fingerprint_changed(&self) -> bool {
        self.before_revision.fingerprint() != self.after_revision.fingerprint()
    }

    /// Return the borrowed provided-service delta view.
    pub fn provided_services(&self) -> ProvidedServiceDeltaV1<'a> {
        ProvidedServiceDeltaV1::new(
            self.before.service_dependencies(),
            self.after.service_dependencies(),
            self.provided_added,
            self.provided_removed,
        )
    }

    /// Return the borrowed required-dependency delta view.
    pub fn required_dependencies(&self) -> RequiredDependencyDeltaV1<'a> {
        RequiredDependencyDeltaV1::new(
            self.before.service_dependencies(),
            self.after.service_dependencies(),
            self.required_added,
            self.required_removed,
        )
    }

    /// Return the borrowed capability-request delta view.
    pub fn capability_requests(&self) -> CapabilityRequestDeltaV1<'a> {
        CapabilityRequestDeltaV1::new(
            self.before.capability_requests(),
            self.after.capability_requests(),
            self.capability_added,
            self.capability_removed,
        )
    }

    fn has_kind(&self, kind: RevisionChangeKindV1) -> bool {
        self.changed_iter().any(|candidate| candidate == kind)
    }
}

/// Fact-only projection of a revision delta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpdateCompatibilityFactsV1 {
    same_canonical_content: bool,
    same_revision_identity: bool,
    fingerprint_changed: bool,
    version_relation: ComponentVersionRelationV1,
    content_changed_without_version_change: bool,
    version_only_change: bool,
    display_only_change: bool,
    execution_declaration_changed: bool,
    resource_declaration_changed: bool,
    provided_services_added: u8,
    provided_services_removed: u8,
    required_dependencies_added: u8,
    required_dependencies_removed: u8,
    capability_requests_added: u8,
    capability_requests_removed: u8,
}

impl UpdateCompatibilityFactsV1 {
    /// Whether all canonical declaration dimensions are equal.
    pub const fn same_canonical_content(&self) -> bool {
        self.same_canonical_content
    }

    /// Whether the before and after revisions compare equal.
    pub const fn same_revision_identity(&self) -> bool {
        self.same_revision_identity
    }

    /// Whether the before and after fingerprints differ.
    pub const fn fingerprint_changed(&self) -> bool {
        self.fingerprint_changed
    }

    /// Return the SemVer ordering relation.
    pub const fn version_relation(&self) -> ComponentVersionRelationV1 {
        self.version_relation
    }

    /// Whether the version relation is not equal.
    pub const fn version_changed(&self) -> bool {
        !matches!(self.version_relation, ComponentVersionRelationV1::Equal)
    }

    /// Whether content changed while the version remained equal.
    pub const fn content_changed_without_version_change(&self) -> bool {
        self.content_changed_without_version_change
    }

    /// Whether exactly the component version dimension changed.
    pub const fn version_only_change(&self) -> bool {
        self.version_only_change
    }

    /// Whether exactly the display-name dimension changed.
    pub const fn display_only_change(&self) -> bool {
        self.display_only_change
    }

    /// Whether architecture, backend, or entrypoint changed.
    pub const fn execution_declaration_changed(&self) -> bool {
        self.execution_declaration_changed
    }

    /// Whether one of the three resource declarations changed.
    pub const fn resource_declaration_changed(&self) -> bool {
        self.resource_declaration_changed
    }

    /// Number of added provided services.
    pub const fn provided_services_added(&self) -> u8 {
        self.provided_services_added
    }

    /// Number of removed provided services.
    pub const fn provided_services_removed(&self) -> u8 {
        self.provided_services_removed
    }

    /// Number of added required dependencies.
    pub const fn required_dependencies_added(&self) -> u8 {
        self.required_dependencies_added
    }

    /// Number of removed required dependencies.
    pub const fn required_dependencies_removed(&self) -> u8 {
        self.required_dependencies_removed
    }

    /// Number of added capability requests.
    pub const fn capability_requests_added(&self) -> u8 {
        self.capability_requests_added
    }

    /// Number of removed capability requests.
    pub const fn capability_requests_removed(&self) -> u8 {
        self.capability_requests_removed
    }
}

/// Compare two canonical V3 manifests as same-component structural facts.
#[allow(clippy::result_large_err)]
pub fn revision_delta_v1<'a>(
    before: &'a CanonicalManifestV3,
    after: &'a CanonicalManifestV3,
) -> Result<RevisionDeltaV1<'a>, RevisionDeltaErrorV1> {
    let before_id = before.component_id();
    let after_id = after.component_id();
    if before_id != after_id {
        return Err(RevisionDeltaErrorV1::ComponentIdentityMismatch {
            before: before_id,
            after: after_id,
        });
    }

    let before_revision = super::component_revision_v1(before);
    let after_revision = super::component_revision_v1(after);
    let before_version = before.component_version();
    let after_version = after.component_version();
    let version_relation = version_relation(&before_version, &after_version);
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
    let provided_before = before.service_dependencies();
    let provided_after = after.service_dependencies();
    let capability_before = before.capability_requests();
    let capability_after = after.capability_requests();
    let provided_added = count_added_services(provided_before, provided_after);
    let provided_removed = count_removed_services(provided_before, provided_after);
    let required_added = count_added_dependencies(provided_before, provided_after);
    let required_removed = count_removed_dependencies(provided_before, provided_after);
    let capability_added = count_added_capabilities(capability_before, capability_after);
    let capability_removed = count_removed_capabilities(capability_before, capability_after);

    let mut changed_kinds = [None; 11];
    let mut changed_len = 0u8;
    push_kind(
        &mut changed_kinds,
        &mut changed_len,
        version_relation != ComponentVersionRelationV1::Equal,
        RevisionChangeKindV1::ComponentVersion,
    );
    push_kind(
        &mut changed_kinds,
        &mut changed_len,
        before.display_name() != after.display_name(),
        RevisionChangeKindV1::DisplayName,
    );
    push_kind(
        &mut changed_kinds,
        &mut changed_len,
        before.architecture() != after.architecture(),
        RevisionChangeKindV1::Architecture,
    );
    push_kind(
        &mut changed_kinds,
        &mut changed_len,
        before.execution_backend() != after.execution_backend(),
        RevisionChangeKindV1::ExecutionBackend,
    );
    push_kind(
        &mut changed_kinds,
        &mut changed_len,
        memory_relation != ResourceLimitRelationV1::Unchanged,
        RevisionChangeKindV1::MemoryLimit,
    );
    push_kind(
        &mut changed_kinds,
        &mut changed_len,
        cpu_relation != ResourceLimitRelationV1::Unchanged,
        RevisionChangeKindV1::CpuLimit,
    );
    push_kind(
        &mut changed_kinds,
        &mut changed_len,
        storage_relation != ResourceLimitRelationV1::Unchanged,
        RevisionChangeKindV1::StorageLimit,
    );
    push_kind(
        &mut changed_kinds,
        &mut changed_len,
        before.entrypoint() != after.entrypoint(),
        RevisionChangeKindV1::Entrypoint,
    );
    push_kind(
        &mut changed_kinds,
        &mut changed_len,
        !provided_equal(provided_before, provided_after),
        RevisionChangeKindV1::ProvidedServices,
    );
    push_kind(
        &mut changed_kinds,
        &mut changed_len,
        !required_equal(provided_before, provided_after),
        RevisionChangeKindV1::RequiredDependencies,
    );
    push_kind(
        &mut changed_kinds,
        &mut changed_len,
        capability_before != capability_after,
        RevisionChangeKindV1::CapabilityRequests,
    );

    Ok(RevisionDeltaV1 {
        before,
        after,
        before_revision,
        after_revision,
        version_relation,
        memory_relation,
        cpu_relation,
        storage_relation,
        changed_kinds,
        changed_len,
        provided_added,
        provided_removed,
        required_added,
        required_removed,
        capability_added,
        capability_removed,
    })
}

/// Project a revision delta into bounded fact flags and exact set counts.
pub fn update_compatibility_facts_v1(delta: &RevisionDeltaV1<'_>) -> UpdateCompatibilityFactsV1 {
    let version_only_change = delta.changed_len() == 1
        && delta.changed_at(0) == Some(RevisionChangeKindV1::ComponentVersion);
    let display_only_change =
        delta.changed_len() == 1 && delta.changed_at(0) == Some(RevisionChangeKindV1::DisplayName);
    let execution_declaration_changed = delta.has_kind(RevisionChangeKindV1::Architecture)
        || delta.has_kind(RevisionChangeKindV1::ExecutionBackend)
        || delta.has_kind(RevisionChangeKindV1::Entrypoint);
    let resource_declaration_changed = delta.has_kind(RevisionChangeKindV1::MemoryLimit)
        || delta.has_kind(RevisionChangeKindV1::CpuLimit)
        || delta.has_kind(RevisionChangeKindV1::StorageLimit);

    UpdateCompatibilityFactsV1 {
        same_canonical_content: delta.is_empty(),
        same_revision_identity: delta.same_revision_identity(),
        fingerprint_changed: delta.fingerprint_changed(),
        version_relation: delta.version_relation(),
        content_changed_without_version_change: delta.version_relation()
            == ComponentVersionRelationV1::Equal
            && !delta.is_empty(),
        version_only_change,
        display_only_change,
        execution_declaration_changed,
        resource_declaration_changed,
        provided_services_added: delta.provided_added,
        provided_services_removed: delta.provided_removed,
        required_dependencies_added: delta.required_added,
        required_dependencies_removed: delta.required_removed,
        capability_requests_added: delta.capability_added,
        capability_requests_removed: delta.capability_removed,
    }
}

fn version_relation(
    before: &ComponentVersion,
    after: &ComponentVersion,
) -> ComponentVersionRelationV1 {
    match before.cmp(after) {
        Ordering::Equal => ComponentVersionRelationV1::Equal,
        Ordering::Less => ComponentVersionRelationV1::Forward,
        Ordering::Greater => ComponentVersionRelationV1::Backward,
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
            Ordering::Equal => ResourceLimitRelationV1::Unchanged,
            Ordering::Less => ResourceLimitRelationV1::Increased,
            Ordering::Greater => ResourceLimitRelationV1::Decreased,
        },
    }
}

fn push_kind(
    kinds: &mut [Option<RevisionChangeKindV1>; 11],
    len: &mut u8,
    changed: bool,
    kind: RevisionChangeKindV1,
) {
    if changed {
        kinds[*len as usize] = Some(kind);
        *len += 1;
    }
}

fn provided_equal(
    before: &CanonicalServiceDependencies,
    after: &CanonicalServiceDependencies,
) -> bool {
    if before.provided_len() != after.provided_len() {
        return false;
    }
    let mut index = 0u8;
    while index < before.provided_len() {
        if before.provided_at(index) != after.provided_at(index) {
            return false;
        }
        index += 1;
    }
    true
}

fn required_equal(
    before: &CanonicalServiceDependencies,
    after: &CanonicalServiceDependencies,
) -> bool {
    if before.required_len() != after.required_len() {
        return false;
    }
    let mut index = 0u8;
    while index < before.required_len() {
        if before.required_at(index) != after.required_at(index) {
            return false;
        }
        index += 1;
    }
    true
}

fn contains_service(set: &CanonicalServiceDependencies, value: ServiceId) -> bool {
    let mut index = 0u8;
    while index < set.provided_len() {
        if set.provided_at(index) == Some(value) {
            return true;
        }
        index += 1;
    }
    false
}

fn contains_dependency(set: &CanonicalServiceDependencies, value: DependencyId) -> bool {
    let mut index = 0u8;
    while index < set.required_len() {
        if set.required_at(index) == Some(value) {
            return true;
        }
        index += 1;
    }
    false
}

fn contains_capability(set: &CanonicalCapabilityRequests, value: CapabilityRequest) -> bool {
    let mut index = 0u8;
    while index < set.len() {
        if set.get(index) == Some(value) {
            return true;
        }
        index += 1;
    }
    false
}

fn count_added_services(
    before: &CanonicalServiceDependencies,
    after: &CanonicalServiceDependencies,
) -> u8 {
    let mut count = 0u8;
    let mut index = 0u8;
    while index < after.provided_len() {
        if let Some(value) = after.provided_at(index) {
            if !contains_service(before, value) {
                count += 1;
            }
        }
        index += 1;
    }
    count
}

fn count_removed_services(
    before: &CanonicalServiceDependencies,
    after: &CanonicalServiceDependencies,
) -> u8 {
    let mut count = 0u8;
    let mut index = 0u8;
    while index < before.provided_len() {
        if let Some(value) = before.provided_at(index) {
            if !contains_service(after, value) {
                count += 1;
            }
        }
        index += 1;
    }
    count
}

fn count_added_dependencies(
    before: &CanonicalServiceDependencies,
    after: &CanonicalServiceDependencies,
) -> u8 {
    let mut count = 0u8;
    let mut index = 0u8;
    while index < after.required_len() {
        if let Some(value) = after.required_at(index) {
            if !contains_dependency(before, value) {
                count += 1;
            }
        }
        index += 1;
    }
    count
}

fn count_removed_dependencies(
    before: &CanonicalServiceDependencies,
    after: &CanonicalServiceDependencies,
) -> u8 {
    let mut count = 0u8;
    let mut index = 0u8;
    while index < before.required_len() {
        if let Some(value) = before.required_at(index) {
            if !contains_dependency(after, value) {
                count += 1;
            }
        }
        index += 1;
    }
    count
}

fn count_added_capabilities(
    before: &CanonicalCapabilityRequests,
    after: &CanonicalCapabilityRequests,
) -> u8 {
    let mut count = 0u8;
    let mut index = 0u8;
    while index < after.len() {
        if let Some(value) = after.get(index) {
            if !contains_capability(before, value) {
                count += 1;
            }
        }
        index += 1;
    }
    count
}

fn count_removed_capabilities(
    before: &CanonicalCapabilityRequests,
    after: &CanonicalCapabilityRequests,
) -> u8 {
    let mut count = 0u8;
    let mut index = 0u8;
    while index < before.len() {
        if let Some(value) = before.get(index) {
            if !contains_capability(after, value) {
                count += 1;
            }
        }
        index += 1;
    }
    count
}

fn nth_added_service(
    before: &CanonicalServiceDependencies,
    after: &CanonicalServiceDependencies,
    wanted: u8,
) -> Option<ServiceId> {
    let mut found = 0u8;
    let mut index = 0u8;
    while index < after.provided_len() {
        if let Some(value) = after.provided_at(index) {
            if !contains_service(before, value) {
                if found == wanted {
                    return Some(value);
                }
                found += 1;
            }
        }
        index += 1;
    }
    None
}

fn nth_removed_service(
    before: &CanonicalServiceDependencies,
    after: &CanonicalServiceDependencies,
    wanted: u8,
) -> Option<ServiceId> {
    let mut found = 0u8;
    let mut index = 0u8;
    while index < before.provided_len() {
        if let Some(value) = before.provided_at(index) {
            if !contains_service(after, value) {
                if found == wanted {
                    return Some(value);
                }
                found += 1;
            }
        }
        index += 1;
    }
    None
}

fn nth_added_dependency(
    before: &CanonicalServiceDependencies,
    after: &CanonicalServiceDependencies,
    wanted: u8,
) -> Option<DependencyId> {
    let mut found = 0u8;
    let mut index = 0u8;
    while index < after.required_len() {
        if let Some(value) = after.required_at(index) {
            if !contains_dependency(before, value) {
                if found == wanted {
                    return Some(value);
                }
                found += 1;
            }
        }
        index += 1;
    }
    None
}

fn nth_removed_dependency(
    before: &CanonicalServiceDependencies,
    after: &CanonicalServiceDependencies,
    wanted: u8,
) -> Option<DependencyId> {
    let mut found = 0u8;
    let mut index = 0u8;
    while index < before.required_len() {
        if let Some(value) = before.required_at(index) {
            if !contains_dependency(after, value) {
                if found == wanted {
                    return Some(value);
                }
                found += 1;
            }
        }
        index += 1;
    }
    None
}

fn nth_added_capability(
    before: &CanonicalCapabilityRequests,
    after: &CanonicalCapabilityRequests,
    wanted: u8,
) -> Option<CapabilityRequest> {
    let mut found = 0u8;
    let mut index = 0u8;
    while index < after.len() {
        if let Some(value) = after.get(index) {
            if !contains_capability(before, value) {
                if found == wanted {
                    return Some(value);
                }
                found += 1;
            }
        }
        index += 1;
    }
    None
}

fn nth_removed_capability(
    before: &CanonicalCapabilityRequests,
    after: &CanonicalCapabilityRequests,
    wanted: u8,
) -> Option<CapabilityRequest> {
    let mut found = 0u8;
    let mut index = 0u8;
    while index < before.len() {
        if let Some(value) = before.get(index) {
            if !contains_capability(after, value) {
                if found == wanted {
                    return Some(value);
                }
                found += 1;
            }
        }
        index += 1;
    }
    None
}
