#![allow(missing_docs)]
mod common;

use common::{
    base_parts, canonical, compute_request, device_request, filesystem_request, network_request,
    service, service_dependency, service_request, ManifestParts,
};
use crate::component_manifest_lifecycle_model::{
    revision_delta_v1, ComponentVersionRelationV1, RevisionChangeKindV1,
};
use crate::component_manifest_types::{
    AcceleratorClass, Architecture, ComputeAccess, DeviceAccess, DeviceClass, FilesystemAccess,
    FilesystemScope, LinuxGuestExecutable, MilliCores, NativeSymbol, NetworkOperation,
    NetworkProtocol, NetworkScope, OptionalLimit, ServiceOperation, SourceEntrypoint,
};
use std::collections::BTreeSet;

struct OneCase {
    name: &'static str,
    focus: RevisionChangeKindV1,
    before: crate::component_manifest_canonical::CanonicalManifestV3,
    after: crate::component_manifest_canonical::CanonicalManifestV3,
    expected_version_relation: ComponentVersionRelationV1,
    expected_provided_added: u8,
    expected_provided_removed: u8,
    expected_required_added: u8,
    expected_required_removed: u8,
    expected_capability_added: u8,
    expected_capability_removed: u8,
}

#[allow(clippy::too_many_arguments)]
fn one_case<'a>(
    name: &'static str,
    focus: RevisionChangeKindV1,
    before: ManifestParts<'a>,
    after: ManifestParts<'a>,
    expected_version_relation: ComponentVersionRelationV1,
    expected_provided_added: u8,
    expected_provided_removed: u8,
    expected_required_added: u8,
    expected_required_removed: u8,
    expected_capability_added: u8,
    expected_capability_removed: u8,
) -> OneCase {
    OneCase {
        name,
        focus,
        before: canonical(before),
        after: canonical(after),
        expected_version_relation,
        expected_provided_added,
        expected_provided_removed,
        expected_required_added,
        expected_required_removed,
        expected_capability_added,
        expected_capability_removed,
    }
}

fn no_sets() -> [u8; 6] {
    [0, 0, 0, 0, 0, 0]
}

fn direct_cases() -> Vec<OneCase> {
    let mut out = Vec::with_capacity(64);
    let base = base_parts();
    let equal = ComponentVersionRelationV1::Equal;
    let forward = ComponentVersionRelationV1::Forward;
    let backward = ComponentVersionRelationV1::Backward;

    // ComponentVersion: 6
    let mut p = base_parts();
    p.version = (1, 0, 1, None);
    out.push(one_case(
        "version-patch-forward",
        RevisionChangeKindV1::ComponentVersion,
        base,
        p,
        forward,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.version = (1, 1, 0, None);
    out.push(one_case(
        "version-minor-forward",
        RevisionChangeKindV1::ComponentVersion,
        base,
        p,
        forward,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.version = (2, 0, 0, None);
    out.push(one_case(
        "version-major-forward",
        RevisionChangeKindV1::ComponentVersion,
        base,
        p,
        forward,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.version = (0, 9, 0, None);
    out.push(one_case(
        "version-backward",
        RevisionChangeKindV1::ComponentVersion,
        base,
        p,
        backward,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.version = (1, 0, 0, Some("alpha.1"));
    out.push(one_case(
        "version-release-to-prerelease",
        RevisionChangeKindV1::ComponentVersion,
        base,
        p,
        backward,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.version = (1, 0, 0, Some("alpha.1"));
    let mut q = p;
    q.version = (1, 0, 0, Some("alpha.2"));
    out.push(one_case(
        "version-prerelease-order-forward",
        RevisionChangeKindV1::ComponentVersion,
        p,
        q,
        forward,
        0,
        0,
        0,
        0,
        0,
        0,
    ));

    // DisplayName: 6
    let mut p = base_parts();
    p.display = Some("display");
    out.push(one_case(
        "display-introduced",
        RevisionChangeKindV1::DisplayName,
        base,
        p,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.display = Some("first");
    let mut q = p;
    q.display = Some("second");
    out.push(one_case(
        "display-substitution",
        RevisionChangeKindV1::DisplayName,
        p,
        q,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.display = Some("removed");
    out.push(one_case(
        "display-removed",
        RevisionChangeKindV1::DisplayName,
        p,
        base,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.display = Some("Café • 中文");
    out.push(one_case(
        "display-unicode",
        RevisionChangeKindV1::DisplayName,
        base,
        p,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.display = Some("short");
    let mut q = p;
    q.display = Some("a much longer display name");
    out.push(one_case(
        "display-length-substitution",
        RevisionChangeKindV1::DisplayName,
        p,
        q,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.display = Some("one");
    let mut q = p;
    q.display = Some("two");
    out.push(one_case(
        "display-single-word-substitution",
        RevisionChangeKindV1::DisplayName,
        p,
        q,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));

    // Architecture: 5
    let mut p = base_parts();
    p.architecture = Architecture::Aarch64;
    out.push(one_case(
        "architecture-aarch64",
        RevisionChangeKindV1::Architecture,
        base,
        p,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.architecture = Architecture::ArchitectureIndependent;
    out.push(one_case(
        "architecture-independent",
        RevisionChangeKindV1::Architecture,
        base,
        p,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.architecture = Architecture::X86_64;
    p.display = Some("architecture-context");
    let mut q = p;
    q.architecture = Architecture::Aarch64;
    out.push(one_case(
        "architecture-x86-to-aarch64",
        RevisionChangeKindV1::Architecture,
        p,
        q,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.architecture = Architecture::Aarch64;
    let mut q = p;
    q.architecture = Architecture::ArchitectureIndependent;
    out.push(one_case(
        "architecture-aarch64-to-independent",
        RevisionChangeKindV1::Architecture,
        p,
        q,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.architecture = Architecture::ArchitectureIndependent;
    let mut q = p;
    q.architecture = Architecture::X86_64;
    out.push(one_case(
        "architecture-independent-to-x86",
        RevisionChangeKindV1::Architecture,
        p,
        q,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));

    // MemoryLimit: 5
    let mut p = base_parts();
    p.memory = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(10).unwrap());
    out.push(one_case(
        "memory-introduced",
        RevisionChangeKindV1::MemoryLimit,
        base,
        p,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    out.push(one_case(
        "memory-removed",
        RevisionChangeKindV1::MemoryLimit,
        p,
        base,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut q = p;
    q.memory = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(20).unwrap());
    out.push(one_case(
        "memory-increased",
        RevisionChangeKindV1::MemoryLimit,
        p,
        q,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut q = p;
    q.memory = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(5).unwrap());
    out.push(one_case(
        "memory-decreased",
        RevisionChangeKindV1::MemoryLimit,
        p,
        q,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.memory = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(1_000).unwrap());
    out.push(one_case(
        "memory-large-limit",
        RevisionChangeKindV1::MemoryLimit,
        base,
        p,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));

    // CpuLimit: 5
    let mut p = base_parts();
    p.cpu = OptionalLimit::Limited(MilliCores::new(100).unwrap());
    out.push(one_case(
        "cpu-introduced",
        RevisionChangeKindV1::CpuLimit,
        base,
        p,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    out.push(one_case(
        "cpu-removed",
        RevisionChangeKindV1::CpuLimit,
        p,
        base,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut q = p;
    q.cpu = OptionalLimit::Limited(MilliCores::new(200).unwrap());
    out.push(one_case(
        "cpu-increased",
        RevisionChangeKindV1::CpuLimit,
        p,
        q,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut q = p;
    q.cpu = OptionalLimit::Limited(MilliCores::new(50).unwrap());
    out.push(one_case(
        "cpu-decreased",
        RevisionChangeKindV1::CpuLimit,
        p,
        q,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.cpu = OptionalLimit::Limited(MilliCores::new(500).unwrap());
    out.push(one_case(
        "cpu-large-limit",
        RevisionChangeKindV1::CpuLimit,
        base,
        p,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));

    // StorageLimit: 5
    let mut p = base_parts();
    p.storage = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(10).unwrap());
    out.push(one_case(
        "storage-introduced",
        RevisionChangeKindV1::StorageLimit,
        base,
        p,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    out.push(one_case(
        "storage-removed",
        RevisionChangeKindV1::StorageLimit,
        p,
        base,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut q = p;
    q.storage = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(20).unwrap());
    out.push(one_case(
        "storage-increased",
        RevisionChangeKindV1::StorageLimit,
        p,
        q,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut q = p;
    q.storage = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(5).unwrap());
    out.push(one_case(
        "storage-decreased",
        RevisionChangeKindV1::StorageLimit,
        p,
        q,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.storage = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(1_000).unwrap());
    out.push(one_case(
        "storage-large-limit",
        RevisionChangeKindV1::StorageLimit,
        base,
        p,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));

    // Entrypoint: 4, with backend held fixed in the Linux pairs.
    let mut p = base_parts();
    p.entrypoint = SourceEntrypoint::Native(NativeSymbol::new("entry_one").unwrap());
    out.push(one_case(
        "entrypoint-native-substitution",
        RevisionChangeKindV1::Entrypoint,
        base,
        p,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.entrypoint = SourceEntrypoint::Native(NativeSymbol::new("entry_one").unwrap());
    let mut q = p;
    q.entrypoint = SourceEntrypoint::Native(NativeSymbol::new("entry_two").unwrap());
    out.push(one_case(
        "entrypoint-native-second-substitution",
        RevisionChangeKindV1::Entrypoint,
        p,
        q,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.backend = crate::component_manifest_types::ExecutionBackend::LinuxGuest;
    p.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/base").unwrap());
    let mut q = p;
    q.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/one").unwrap());
    out.push(one_case(
        "entrypoint-linux-substitution",
        RevisionChangeKindV1::Entrypoint,
        p,
        q,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));
    let mut p = base_parts();
    p.backend = crate::component_manifest_types::ExecutionBackend::LinuxGuest;
    p.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/one").unwrap());
    let mut q = p;
    q.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/two").unwrap());
    out.push(one_case(
        "entrypoint-linux-second-substitution",
        RevisionChangeKindV1::Entrypoint,
        p,
        q,
        equal,
        0,
        0,
        0,
        0,
        0,
        0,
    ));

    // ProvidedServices: 5
    let provided_one = [service("org.example.exact.provided.one")];
    let provided_two = [service("org.example.exact.provided.two")];
    let provided_pair = [provided_one[0], provided_two[0]];
    let mut p = base_parts();
    p.provided = &provided_one;
    out.push(one_case(
        "provided-add",
        RevisionChangeKindV1::ProvidedServices,
        base,
        p,
        equal,
        1,
        0,
        0,
        0,
        0,
        0,
    ));
    out.push(one_case(
        "provided-remove",
        RevisionChangeKindV1::ProvidedServices,
        p,
        base,
        equal,
        0,
        1,
        0,
        0,
        0,
        0,
    ));
    let mut q = base_parts();
    q.provided = &provided_two;
    out.push(one_case(
        "provided-substitution",
        RevisionChangeKindV1::ProvidedServices,
        p,
        q,
        equal,
        1,
        1,
        0,
        0,
        0,
        0,
    ));
    let mut q = base_parts();
    q.provided = &provided_pair;
    out.push(one_case(
        "provided-overlap-extension",
        RevisionChangeKindV1::ProvidedServices,
        p,
        q,
        equal,
        1,
        0,
        0,
        0,
        0,
        0,
    ));
    out.push(one_case(
        "provided-count-reduction",
        RevisionChangeKindV1::ProvidedServices,
        q,
        p,
        equal,
        0,
        1,
        0,
        0,
        0,
        0,
    ));

    // RequiredDependencies: 6
    let required_service = [service_dependency("org.example.exact.required.service")];
    let required_component = [common::component_dependency(
        "org.example.exact.required.component",
    )];
    let required_same_service = [service_dependency("org.example.exact.same.text")];
    let required_same_component = [common::component_dependency("org.example.exact.same.text")];
    let required_overlap = [required_service[0], required_component[0]];
    let mut p = base_parts();
    p.required = &required_service;
    out.push(one_case(
        "required-service-add",
        RevisionChangeKindV1::RequiredDependencies,
        base,
        p,
        equal,
        0,
        0,
        1,
        0,
        0,
        0,
    ));
    out.push(one_case(
        "required-service-remove",
        RevisionChangeKindV1::RequiredDependencies,
        p,
        base,
        equal,
        0,
        0,
        0,
        1,
        0,
        0,
    ));
    let mut p = base_parts();
    p.required = &required_component;
    out.push(one_case(
        "required-component-add",
        RevisionChangeKindV1::RequiredDependencies,
        base,
        p,
        equal,
        0,
        0,
        1,
        0,
        0,
        0,
    ));
    out.push(one_case(
        "required-component-remove",
        RevisionChangeKindV1::RequiredDependencies,
        p,
        base,
        equal,
        0,
        0,
        0,
        1,
        0,
        0,
    ));
    let mut p = base_parts();
    p.required = &required_same_service;
    let mut q = base_parts();
    q.required = &required_same_component;
    out.push(one_case(
        "required-same-text-service-to-component",
        RevisionChangeKindV1::RequiredDependencies,
        p,
        q,
        equal,
        0,
        0,
        1,
        1,
        0,
        0,
    ));
    let mut q = base_parts();
    q.required = &required_overlap;
    out.push(one_case(
        "required-overlap-count-extension",
        RevisionChangeKindV1::RequiredDependencies,
        p,
        q,
        equal,
        0,
        0,
        2,
        1,
        0,
        0,
    ));

    // CapabilityRequests: 17, including every class and qualifier family.
    let fs_scope_a = [filesystem_request(
        FilesystemScope::ComponentData,
        FilesystemAccess::ReadOnly,
    )];
    let fs_scope_b = [filesystem_request(
        FilesystemScope::ComponentCache,
        FilesystemAccess::ReadOnly,
    )];
    let fs_access_a = [filesystem_request(
        FilesystemScope::ComponentData,
        FilesystemAccess::ReadOnly,
    )];
    let fs_access_b = [filesystem_request(
        FilesystemScope::ComponentData,
        FilesystemAccess::ReadWrite,
    )];
    let net_scope_a = [network_request(
        NetworkScope::Loopback,
        NetworkProtocol::Tcp,
        NetworkOperation::Connect,
    )];
    let net_scope_b = [network_request(
        NetworkScope::Internet,
        NetworkProtocol::Tcp,
        NetworkOperation::Connect,
    )];
    let net_protocol_a = [network_request(
        NetworkScope::Internet,
        NetworkProtocol::Tcp,
        NetworkOperation::Connect,
    )];
    let net_protocol_b = [network_request(
        NetworkScope::Internet,
        NetworkProtocol::Udp,
        NetworkOperation::Connect,
    )];
    let net_operation_a = [network_request(
        NetworkScope::Internet,
        NetworkProtocol::Tcp,
        NetworkOperation::Connect,
    )];
    let net_operation_b = [network_request(
        NetworkScope::Internet,
        NetworkProtocol::Tcp,
        NetworkOperation::Listen,
    )];
    let device_class_a = [device_request(DeviceClass::Display, DeviceAccess::Shared)];
    let device_class_b = [device_request(DeviceClass::Camera, DeviceAccess::Shared)];
    let device_access_a = [device_request(DeviceClass::Display, DeviceAccess::Shared)];
    let device_access_b = [device_request(
        DeviceClass::Display,
        DeviceAccess::Exclusive,
    )];
    let service_a = service("org.example.exact.capability.service.a");
    let service_b = service("org.example.exact.capability.service.b");
    let service_required = [
        service_dependency("org.example.exact.capability.service.a"),
        service_dependency("org.example.exact.capability.service.b"),
    ];
    let service_id_a = [service_request(service_a, ServiceOperation::Invoke)];
    let service_id_b = [service_request(service_b, ServiceOperation::Invoke)];
    let service_operation_a = [service_request(service_a, ServiceOperation::Invoke)];
    let service_operation_b = [service_request(service_a, ServiceOperation::Subscribe)];
    let compute_class_a = [compute_request(
        AcceleratorClass::Gpu,
        ComputeAccess::Shared,
    )];
    let compute_class_b = [compute_request(
        AcceleratorClass::Npu,
        ComputeAccess::Shared,
    )];
    let compute_access_a = [compute_request(
        AcceleratorClass::Gpu,
        ComputeAccess::Shared,
    )];
    let compute_access_b = [compute_request(
        AcceleratorClass::Gpu,
        ComputeAccess::Exclusive,
    )];
    let two_capabilities = [fs_scope_a[0], net_scope_a[0]];

    let capability_cases = [
        (
            "filesystem-class-added",
            &[][..],
            &fs_scope_a[..],
            base_parts(),
            base_parts(),
        ),
        (
            "network-class-added",
            &[][..],
            &net_scope_a[..],
            base_parts(),
            base_parts(),
        ),
        (
            "device-class-added",
            &[][..],
            &device_class_a[..],
            base_parts(),
            base_parts(),
        ),
        (
            "compute-class-added",
            &[][..],
            &compute_class_a[..],
            base_parts(),
            base_parts(),
        ),
    ];
    for (name, before_caps, after_caps, mut before, mut after) in capability_cases {
        before.capabilities = before_caps;
        after.capabilities = after_caps;
        out.push(one_case(
            name,
            RevisionChangeKindV1::CapabilityRequests,
            before,
            after,
            equal,
            0,
            0,
            0,
            0,
            1,
            0,
        ));
    }
    let mut before = base_parts();
    before.required = &service_required;
    let mut after = before;
    after.capabilities = &service_id_a;
    out.push(one_case(
        "service-class-added",
        RevisionChangeKindV1::CapabilityRequests,
        before,
        after,
        equal,
        0,
        0,
        0,
        0,
        1,
        0,
    ));

    let qualifier_cases = [
        (
            "filesystem-scope-substitution",
            &fs_scope_a[..],
            &fs_scope_b[..],
            base_parts(),
        ),
        (
            "filesystem-access-substitution",
            &fs_access_a[..],
            &fs_access_b[..],
            base_parts(),
        ),
        (
            "network-scope-substitution",
            &net_scope_a[..],
            &net_scope_b[..],
            base_parts(),
        ),
        (
            "network-protocol-substitution",
            &net_protocol_a[..],
            &net_protocol_b[..],
            base_parts(),
        ),
        (
            "network-operation-substitution",
            &net_operation_a[..],
            &net_operation_b[..],
            base_parts(),
        ),
        (
            "device-class-substitution",
            &device_class_a[..],
            &device_class_b[..],
            base_parts(),
        ),
        (
            "device-access-substitution",
            &device_access_a[..],
            &device_access_b[..],
            base_parts(),
        ),
        (
            "compute-class-substitution",
            &compute_class_a[..],
            &compute_class_b[..],
            base_parts(),
        ),
        (
            "compute-access-substitution",
            &compute_access_a[..],
            &compute_access_b[..],
            base_parts(),
        ),
    ];
    for (name, before_caps, after_caps, mut before) in qualifier_cases {
        before.capabilities = before_caps;
        let mut after = before;
        after.capabilities = after_caps;
        out.push(one_case(
            name,
            RevisionChangeKindV1::CapabilityRequests,
            before,
            after,
            equal,
            0,
            0,
            0,
            0,
            1,
            1,
        ));
    }
    let mut before = base_parts();
    before.required = &service_required;
    before.capabilities = &service_id_a;
    let mut after = before;
    after.capabilities = &service_id_b;
    out.push(one_case(
        "service-id-substitution",
        RevisionChangeKindV1::CapabilityRequests,
        before,
        after,
        equal,
        0,
        0,
        0,
        0,
        1,
        1,
    ));
    let mut before = base_parts();
    before.required = &service_required;
    before.capabilities = &service_operation_a;
    let mut after = before;
    after.capabilities = &service_operation_b;
    out.push(one_case(
        "service-operation-substitution",
        RevisionChangeKindV1::CapabilityRequests,
        before,
        after,
        equal,
        0,
        0,
        0,
        0,
        1,
        1,
    ));
    let mut before = base_parts();
    before.capabilities = &fs_scope_a;
    let mut after = before;
    after.capabilities = &two_capabilities;
    out.push(one_case(
        "capability-count-extension",
        RevisionChangeKindV1::CapabilityRequests,
        before,
        after,
        equal,
        0,
        0,
        0,
        0,
        1,
        0,
    ));

    out
}

#[test]
fn exactly_64_direct_named_cases_cover_the_required_distribution_and_expectations() {
    let cases = std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(direct_cases)
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(cases.len(), 64);
    let mut names = BTreeSet::new();
    let mut semantic_pairs = Vec::new();
    let mut focus_counts = [0usize; 10];
    let mut expectation_mismatches = 0usize;
    let no_sets = no_sets();
    for case in cases {
        assert!(names.insert(case.name), "duplicate case name {}", case.name);
        let pair = (case.before.clone(), case.after.clone());
        if semantic_pairs.iter().any(|existing| existing == &pair) {
            panic!("duplicate semantic pair {}", case.name);
        }
        semantic_pairs.push(pair);

        let focus_index = match case.focus {
            RevisionChangeKindV1::ComponentVersion => 0,
            RevisionChangeKindV1::DisplayName => 1,
            RevisionChangeKindV1::Architecture => 2,
            RevisionChangeKindV1::MemoryLimit => 3,
            RevisionChangeKindV1::CpuLimit => 4,
            RevisionChangeKindV1::StorageLimit => 5,
            RevisionChangeKindV1::Entrypoint => 6,
            RevisionChangeKindV1::ProvidedServices => 7,
            RevisionChangeKindV1::RequiredDependencies => 8,
            RevisionChangeKindV1::CapabilityRequests => 9,
            RevisionChangeKindV1::ExecutionBackend => panic!("backend is outside this matrix"),
        };
        focus_counts[focus_index] += 1;
        let delta = revision_delta_v1(&case.before, &case.after).unwrap();
        let actual_kinds = delta.changed_iter().collect::<Vec<_>>();
        if delta.changed_len() != 1
            || actual_kinds != vec![case.focus]
            || delta.version_relation() != case.expected_version_relation
            || delta.provided_services().added_len() != case.expected_provided_added
            || delta.provided_services().removed_len() != case.expected_provided_removed
            || delta.required_dependencies().added_len() != case.expected_required_added
            || delta.required_dependencies().removed_len() != case.expected_required_removed
            || delta.capability_requests().added_len() != case.expected_capability_added
            || delta.capability_requests().removed_len() != case.expected_capability_removed
        {
            expectation_mismatches += 1;
        }
        assert_eq!(delta.changed_len(), 1, "{}", case.name);
        assert_eq!(actual_kinds, vec![case.focus], "{}", case.name);
        let restored = revision_delta_v1(&case.before, &case.before).unwrap();
        assert_eq!(restored.changed_len(), 0, "{}", case.name);
        assert_eq!(
            [
                delta.provided_services().added_len(),
                delta.provided_services().removed_len(),
                delta.required_dependencies().added_len(),
                delta.required_dependencies().removed_len(),
                delta.capability_requests().added_len(),
                delta.capability_requests().removed_len(),
            ],
            [
                case.expected_provided_added,
                case.expected_provided_removed,
                case.expected_required_added,
                case.expected_required_removed,
                case.expected_capability_added,
                case.expected_capability_removed,
            ],
            "{}",
            case.name
        );
        if case.focus != RevisionChangeKindV1::ProvidedServices
            && case.focus != RevisionChangeKindV1::RequiredDependencies
            && case.focus != RevisionChangeKindV1::CapabilityRequests
        {
            assert_eq!(
                [
                    case.expected_provided_added,
                    case.expected_provided_removed,
                    case.expected_required_added,
                    case.expected_required_removed,
                    case.expected_capability_added,
                    case.expected_capability_removed,
                ],
                no_sets,
                "{}",
                case.name
            );
        }
    }
    assert_eq!(names.len(), 64);
    assert_eq!(semantic_pairs.len(), 64);
    assert_eq!(focus_counts, [6, 6, 5, 5, 5, 5, 4, 5, 6, 17]);
    assert_eq!(expectation_mismatches, 0);
    eprintln!(
        "CM6B_R2_EXACT_ONE cases=64 semantic_pair_keys=64 distribution=6/6/5/5/5/5/4/5/6/17 device_capability=true qualifier_families=11 expectation_mismatches=0 duplicate_pairs=0"
    );
}

#[test]
fn backend_pair_is_separate_from_the_exact_one_dimension_matrix() {
    let mut before = base_parts();
    before.backend = crate::component_manifest_types::ExecutionBackend::LinuxGuest;
    before.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/before").unwrap());
    let mut after = before;
    after.backend = crate::component_manifest_types::ExecutionBackend::Native;
    after.entrypoint = SourceEntrypoint::Native(NativeSymbol::new("after").unwrap());
    let before = canonical(before);
    let after = canonical(after);
    let delta = revision_delta_v1(&before, &after).unwrap();
    assert_eq!(delta.changed_len(), 2);
    assert_eq!(
        delta.changed_iter().collect::<Vec<_>>(),
        vec![
            RevisionChangeKindV1::ExecutionBackend,
            RevisionChangeKindV1::Entrypoint
        ]
    );
}
