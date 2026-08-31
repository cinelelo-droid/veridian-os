//! Private shared Canonical Update Assessment Binary V1 writer.
//!
//! The caller-buffer encoder and the streaming fingerprint both drive the
//! single normative [`write_update_assessment_v1`] field writer. There is
//! therefore exactly one V1 layout and no second serialization, no
//! field-by-field hashing path, and no full-frame stack buffer for hashing.

use crate::component::canonical::CanonicalEntrypoint;
use crate::component::lifecycle::{
    ComponentVersionRelationV1, ResourceLimitRelationV1, RevisionChangeKindV1,
};
use crate::component::types::{
    AcceleratorClass, Architecture, CapabilityRequest, ComputeAccess, DependencyId, DeviceAccess,
    DeviceClass, ExecutionBackend, FilesystemAccess, FilesystemScope, NetworkOperation,
    NetworkProtocol, NetworkScope, OptionalLimit, ServiceOperation,
};

use super::assessment::UpdateAssessmentV1;

/// Byte sink used by the single normative assessment writer.
pub(crate) trait UpdateAssessmentV1Sink {
    fn put(&mut self, bytes: &[u8]);
}

/// Sink that writes into a caller-owned slice (encoder path).
pub(crate) struct SliceSink<'a> {
    output: &'a mut [u8],
    position: usize,
}

impl<'a> SliceSink<'a> {
    pub(crate) fn new(output: &'a mut [u8]) -> Self {
        Self {
            output,
            position: 0,
        }
    }

    pub(crate) fn position(&self) -> usize {
        self.position
    }

    pub(crate) fn written(self) -> &'a [u8] {
        &self.output[..self.position]
    }
}

impl UpdateAssessmentV1Sink for SliceSink<'_> {
    fn put(&mut self, bytes: &[u8]) {
        let end = self.position + bytes.len();
        self.output[self.position..end].copy_from_slice(bytes);
        self.position = end;
    }
}

/// Sink that only counts bytes (exact-length path).
pub(crate) struct CountingSink {
    len: u16,
}

impl CountingSink {
    pub(crate) fn new() -> Self {
        Self { len: 0 }
    }

    pub(crate) fn len(&self) -> u16 {
        self.len
    }
}

impl UpdateAssessmentV1Sink for CountingSink {
    fn put(&mut self, bytes: &[u8]) {
        self.len += bytes.len() as u16;
    }
}

/// Exact length of the payload (everything after the 8-byte header).
pub(crate) fn payload_len(assessment: &UpdateAssessmentV1<'_>) -> u16 {
    let mut counter = CountingSink::new();
    write_payload(assessment, &mut counter);
    counter.len()
}

/// Write the full assessment frame, returning the total length written.
///
/// The total length is derived by counting the payload with the same writer,
/// so the header length field, [`super::encoded_len_update_assessment_v1`],
/// the encoder, and the fingerprint are consistent by construction.
pub(crate) fn write_update_assessment_v1<S: UpdateAssessmentV1Sink>(
    assessment: &UpdateAssessmentV1<'_>,
    sink: &mut S,
) -> u16 {
    let required = super::HEADER_LEN + payload_len(assessment);

    sink.put(&super::UPDATE_ASSESSMENT_BINARY_V1_MAGIC);
    put_u8(sink, super::UPDATE_ASSESSMENT_BINARY_V1_MAJOR);
    put_u8(sink, super::UPDATE_ASSESSMENT_BINARY_V1_MINOR);
    put_u16_le(sink, required);

    write_payload(assessment, sink);

    required
}

/// Write fields 2..34 in normative order (everything after the header).
fn write_payload<S: UpdateAssessmentV1Sink>(assessment: &UpdateAssessmentV1<'_>, sink: &mut S) {
    let before = assessment.before_manifest();
    let after = assessment.after_manifest();
    let delta = assessment.delta();
    let facts = assessment.facts();

    // 2. Before manifest schema version.
    put_manifest_version(sink, before.manifest_version());
    // 3. After manifest schema version.
    put_manifest_version(sink, after.manifest_version());

    // 4. Shared component ID (written once; revision_delta_v1 rejected mismatch).
    put_id(sink, before.component_id().as_bytes());

    // 5. Before component version.
    put_component_version(sink, &before.component_version());
    // 6. Before canonical manifest fingerprint V3.
    sink.put(assessment.before_revision().fingerprint().as_bytes());
    // 7. After component version.
    put_component_version(sink, &after.component_version());
    // 8. After canonical manifest fingerprint V3.
    sink.put(assessment.after_revision().fingerprint().as_bytes());

    // 9. Before display declaration.
    put_display(sink, before.display_name());
    // 10. After display declaration.
    put_display(sink, after.display_name());

    // 11. Before architecture.
    put_architecture(sink, before.architecture());
    // 12. After architecture.
    put_architecture(sink, after.architecture());

    // 13. Before execution backend.
    put_backend(sink, before.execution_backend());
    // 14. After execution backend.
    put_backend(sink, after.execution_backend());

    // 15/16. Memory declarations.
    put_byte_limit(sink, before.resource_limits().memory());
    put_byte_limit(sink, after.resource_limits().memory());
    // 17/18. CPU declarations.
    put_cpu_limit(sink, before.resource_limits().cpu());
    put_cpu_limit(sink, after.resource_limits().cpu());
    // 19/20. Storage declarations.
    put_byte_limit(sink, before.resource_limits().storage());
    put_byte_limit(sink, after.resource_limits().storage());

    // 21. Before entrypoint.
    put_entrypoint(sink, before.entrypoint());
    // 22. After entrypoint.
    put_entrypoint(sink, after.entrypoint());

    // 23. Component version relation.
    put_u8(
        sink,
        match delta.version_relation() {
            ComponentVersionRelationV1::Equal => 1,
            ComponentVersionRelationV1::Forward => 2,
            ComponentVersionRelationV1::Backward => 3,
        },
    );
    // 24. Memory relation.
    put_resource_relation(sink, delta.memory_limit_relation());
    // 25. CPU relation.
    put_resource_relation(sink, delta.cpu_limit_relation());
    // 26. Storage relation.
    put_resource_relation(sink, delta.storage_limit_relation());

    // 27. Changed-kind count and tags (normative order, no duplicates).
    put_u8(sink, delta.changed_len());
    for kind in delta.changed_iter() {
        put_u8(sink, changed_kind_tag(kind));
    }

    // 28/29. Provided services added/removed.
    let provided = delta.provided_services();
    put_u8(sink, provided.added_len());
    for service in provided.added_iter() {
        put_id(sink, service.as_bytes());
    }
    put_u8(sink, provided.removed_len());
    for service in provided.removed_iter() {
        put_id(sink, service.as_bytes());
    }

    // 30/31. Required dependencies added/removed.
    let required = delta.required_dependencies();
    put_u8(sink, required.added_len());
    for dependency in required.added_iter() {
        put_dependency(sink, dependency);
    }
    put_u8(sink, required.removed_len());
    for dependency in required.removed_iter() {
        put_dependency(sink, dependency);
    }

    // 32/33. Capability requests added/removed.
    let capabilities = delta.capability_requests();
    put_u8(sink, capabilities.added_len());
    for request in capabilities.added_iter() {
        put_capability_request(sink, request);
    }
    put_u8(sink, capabilities.removed_len());
    for request in capabilities.removed_iter() {
        put_capability_request(sink, request);
    }

    // 34. Compatibility fact flags.
    put_u16_le(sink, fact_flags(facts));
}

/// Build the compatibility fact flags as a `u16` via explicit shifts.
///
/// Bits 9..15 are always zero. The six set counters are intentionally not
/// re-encoded: they equal the counts of the six set sections above.
fn fact_flags(facts: &crate::component::lifecycle::UpdateCompatibilityFactsV1) -> u16 {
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

fn changed_kind_tag(kind: RevisionChangeKindV1) -> u8 {
    match kind {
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

fn put_manifest_version<S: UpdateAssessmentV1Sink>(
    sink: &mut S,
    version: crate::component::types::ManifestVersion,
) {
    put_u16_le(sink, version.major());
    put_u16_le(sink, version.minor());
}

fn put_component_version<S: UpdateAssessmentV1Sink>(
    sink: &mut S,
    version: &crate::component::types::ComponentVersion,
) {
    put_u32_le(sink, version.major());
    put_u32_le(sink, version.minor());
    put_u32_le(sink, version.patch());
    put_u8(sink, version.prerelease_bytes().len() as u8);
    sink.put(version.prerelease_bytes());
}

fn put_display<S: UpdateAssessmentV1Sink>(
    sink: &mut S,
    display: Option<crate::component::types::DisplayName>,
) {
    match display {
        None => put_u8(sink, 0),
        Some(value) => {
            put_u8(sink, 1);
            put_id(sink, value.as_bytes());
        }
    }
}

fn put_architecture<S: UpdateAssessmentV1Sink>(sink: &mut S, architecture: Architecture) {
    put_u8(
        sink,
        match architecture {
            Architecture::X86_64 => 1,
            Architecture::Aarch64 => 2,
            Architecture::ArchitectureIndependent => 3,
        },
    );
}

fn put_backend<S: UpdateAssessmentV1Sink>(sink: &mut S, backend: ExecutionBackend) {
    put_u8(
        sink,
        match backend {
            ExecutionBackend::Native => 1,
            ExecutionBackend::LinuxGuest => 2,
        },
    );
}

fn put_entrypoint<S: UpdateAssessmentV1Sink>(sink: &mut S, entrypoint: CanonicalEntrypoint) {
    match entrypoint {
        CanonicalEntrypoint::Native(symbol) => {
            put_u8(sink, 1);
            put_id(sink, symbol.as_bytes());
        }
        CanonicalEntrypoint::LinuxGuest(path) => {
            put_u8(sink, 2);
            put_id(sink, path.as_bytes());
        }
    }
}

fn put_resource_relation<S: UpdateAssessmentV1Sink>(
    sink: &mut S,
    relation: ResourceLimitRelationV1,
) {
    put_u8(
        sink,
        match relation {
            ResourceLimitRelationV1::Unchanged => 1,
            ResourceLimitRelationV1::Introduced => 2,
            ResourceLimitRelationV1::Removed => 3,
            ResourceLimitRelationV1::Increased => 4,
            ResourceLimitRelationV1::Decreased => 5,
        },
    );
}

fn put_dependency<S: UpdateAssessmentV1Sink>(sink: &mut S, dependency: DependencyId) {
    match dependency {
        DependencyId::Service(service) => {
            put_u8(sink, 1);
            put_id(sink, service.as_bytes());
        }
        DependencyId::Component(component) => {
            put_u8(sink, 2);
            put_id(sink, component.as_bytes());
        }
    }
}

fn put_capability_request<S: UpdateAssessmentV1Sink>(sink: &mut S, request: CapabilityRequest) {
    match request {
        CapabilityRequest::Filesystem(value) => {
            put_u8(sink, 1);
            put_u8(
                sink,
                match value.scope() {
                    FilesystemScope::ComponentData => 1,
                    FilesystemScope::ComponentCache => 2,
                    FilesystemScope::Temporary => 3,
                    FilesystemScope::SharedData => 4,
                },
            );
            put_u8(
                sink,
                match value.access() {
                    FilesystemAccess::ReadOnly => 1,
                    FilesystemAccess::ReadWrite => 2,
                },
            );
        }
        CapabilityRequest::Network(value) => {
            put_u8(sink, 2);
            put_u8(
                sink,
                match value.scope() {
                    NetworkScope::Loopback => 1,
                    NetworkScope::LocalNetwork => 2,
                    NetworkScope::Internet => 3,
                },
            );
            put_u8(
                sink,
                match value.protocol() {
                    NetworkProtocol::Tcp => 1,
                    NetworkProtocol::Udp => 2,
                },
            );
            put_u8(
                sink,
                match value.operation() {
                    NetworkOperation::Connect => 1,
                    NetworkOperation::Listen => 2,
                },
            );
        }
        CapabilityRequest::Device(value) => {
            put_u8(sink, 3);
            put_u8(
                sink,
                match value.device_class() {
                    DeviceClass::Display => 1,
                    DeviceClass::HumanInput => 2,
                    DeviceClass::AudioInput => 3,
                    DeviceClass::AudioOutput => 4,
                    DeviceClass::Camera => 5,
                    DeviceClass::RemovableStorage => 6,
                },
            );
            put_u8(
                sink,
                match value.access() {
                    DeviceAccess::Shared => 1,
                    DeviceAccess::Exclusive => 2,
                },
            );
        }
        CapabilityRequest::Service(value) => {
            put_u8(sink, 4);
            put_id(sink, value.service_id().as_bytes());
            put_u8(
                sink,
                match value.operation() {
                    ServiceOperation::Invoke => 1,
                    ServiceOperation::Subscribe => 2,
                },
            );
        }
        CapabilityRequest::Compute(value) => {
            put_u8(sink, 5);
            put_u8(
                sink,
                match value.accelerator_class() {
                    AcceleratorClass::Gpu => 1,
                    AcceleratorClass::Npu => 2,
                    AcceleratorClass::Dsp => 3,
                },
            );
            put_u8(
                sink,
                match value.access() {
                    ComputeAccess::Shared => 1,
                    ComputeAccess::Exclusive => 2,
                },
            );
        }
    }
}

fn put_byte_limit<S: UpdateAssessmentV1Sink>(
    sink: &mut S,
    limit: OptionalLimit<crate::component::types::ByteCount>,
) {
    match limit {
        OptionalLimit::Unspecified => put_u8(sink, 0),
        OptionalLimit::Limited(value) => {
            put_u8(sink, 1);
            put_u64_le(sink, value.get());
        }
    }
}

fn put_cpu_limit<S: UpdateAssessmentV1Sink>(
    sink: &mut S,
    limit: OptionalLimit<crate::component::types::MilliCores>,
) {
    match limit {
        OptionalLimit::Unspecified => put_u8(sink, 0),
        OptionalLimit::Limited(value) => {
            put_u8(sink, 1);
            put_u32_le(sink, value.get());
        }
    }
}

fn put_u8<S: UpdateAssessmentV1Sink>(sink: &mut S, value: u8) {
    sink.put(&[value]);
}

fn put_u16_le<S: UpdateAssessmentV1Sink>(sink: &mut S, value: u16) {
    sink.put(&value.to_le_bytes());
}

fn put_u32_le<S: UpdateAssessmentV1Sink>(sink: &mut S, value: u32) {
    sink.put(&value.to_le_bytes());
}

fn put_u64_le<S: UpdateAssessmentV1Sink>(sink: &mut S, value: u64) {
    sink.put(&value.to_le_bytes());
}

fn put_id<S: UpdateAssessmentV1Sink>(sink: &mut S, bytes: &[u8]) {
    put_u16_le(sink, bytes.len() as u16);
    sink.put(bytes);
}
