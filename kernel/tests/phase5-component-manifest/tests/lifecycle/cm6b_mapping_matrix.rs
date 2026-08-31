#![allow(missing_docs)]
mod common;

use common::cm6b_max::{
    capability_set_a_32, capability_set_b_32, provided_set_a_16, provided_set_b_16,
    required_set_a_32, required_set_b_32, required_union_32,
};
use common::{
    base_parts, canonical, component_dependency, compute_request, device_request,
    filesystem_request, network_request, service, service_dependency, service_request,
    ManifestParts,
};
use crate::component_manifest_lifecycle_model::{
    revision_delta_v1, update_compatibility_facts_v1, ComponentVersionRelationV1,
    ResourceLimitRelationV1, RevisionChangeKindV1,
};
use crate::component_manifest_types::{
    AcceleratorClass, Architecture, CapabilityRequest, ComputeAccess, DeviceAccess, DeviceClass,
    ExecutionBackend, FilesystemAccess, FilesystemScope, LinuxGuestExecutable, MilliCores,
    NetworkOperation, NetworkProtocol, NetworkScope, OptionalLimit, ServiceOperation,
    SourceEntrypoint,
};

const EMPTY: &[RevisionChangeKindV1] = &[];
const VERSION: &[RevisionChangeKindV1] = &[RevisionChangeKindV1::ComponentVersion];
const DISPLAY: &[RevisionChangeKindV1] = &[RevisionChangeKindV1::DisplayName];
const ARCHITECTURE: &[RevisionChangeKindV1] = &[RevisionChangeKindV1::Architecture];
const MEMORY: &[RevisionChangeKindV1] = &[RevisionChangeKindV1::MemoryLimit];
const CPU: &[RevisionChangeKindV1] = &[RevisionChangeKindV1::CpuLimit];
const STORAGE: &[RevisionChangeKindV1] = &[RevisionChangeKindV1::StorageLimit];
const ENTRYPOINT: &[RevisionChangeKindV1] = &[RevisionChangeKindV1::Entrypoint];
const PROVIDED: &[RevisionChangeKindV1] = &[RevisionChangeKindV1::ProvidedServices];
const REQUIRED: &[RevisionChangeKindV1] = &[RevisionChangeKindV1::RequiredDependencies];
const CAPABILITY: &[RevisionChangeKindV1] = &[RevisionChangeKindV1::CapabilityRequests];
const BACKEND_ENTRYPOINT: &[RevisionChangeKindV1] = &[
    RevisionChangeKindV1::ExecutionBackend,
    RevisionChangeKindV1::Entrypoint,
];
const REQUIRED_CAPABILITY: &[RevisionChangeKindV1] = &[
    RevisionChangeKindV1::RequiredDependencies,
    RevisionChangeKindV1::CapabilityRequests,
];
const VERSION_DISPLAY_MEMORY: &[RevisionChangeKindV1] = &[
    RevisionChangeKindV1::ComponentVersion,
    RevisionChangeKindV1::DisplayName,
    RevisionChangeKindV1::MemoryLimit,
];
const EXECUTION_RESOURCE: &[RevisionChangeKindV1] = &[
    RevisionChangeKindV1::ComponentVersion,
    RevisionChangeKindV1::DisplayName,
    RevisionChangeKindV1::Architecture,
    RevisionChangeKindV1::ExecutionBackend,
    RevisionChangeKindV1::CpuLimit,
    RevisionChangeKindV1::Entrypoint,
];
const ALL_DIMENSIONS: &[RevisionChangeKindV1] = &[
    RevisionChangeKindV1::ComponentVersion,
    RevisionChangeKindV1::DisplayName,
    RevisionChangeKindV1::Architecture,
    RevisionChangeKindV1::ExecutionBackend,
    RevisionChangeKindV1::MemoryLimit,
    RevisionChangeKindV1::CpuLimit,
    RevisionChangeKindV1::StorageLimit,
    RevisionChangeKindV1::Entrypoint,
    RevisionChangeKindV1::ProvidedServices,
    RevisionChangeKindV1::RequiredDependencies,
    RevisionChangeKindV1::CapabilityRequests,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DeltaFocus {
    Identical,
    Version,
    Display,
    Architecture,
    Execution,
    Memory,
    Cpu,
    Storage,
    Entrypoint,
    Provided,
    Required,
    Capabilities,
    Mixed,
    MaximumAllDimensions,
}

#[derive(Clone, Copy)]
struct ExpectedDelta {
    changed: &'static [RevisionChangeKindV1],
    version: ComponentVersionRelationV1,
    memory: ResourceLimitRelationV1,
    cpu: ResourceLimitRelationV1,
    storage: ResourceLimitRelationV1,
    provided_added: u8,
    provided_removed: u8,
    required_added: u8,
    required_removed: u8,
    capability_added: u8,
    capability_removed: u8,
}

const fn expected(changed: &'static [RevisionChangeKindV1]) -> ExpectedDelta {
    ExpectedDelta {
        changed,
        version: ComponentVersionRelationV1::Equal,
        memory: ResourceLimitRelationV1::Unchanged,
        cpu: ResourceLimitRelationV1::Unchanged,
        storage: ResourceLimitRelationV1::Unchanged,
        provided_added: 0,
        provided_removed: 0,
        required_added: 0,
        required_removed: 0,
        capability_added: 0,
        capability_removed: 0,
    }
}

struct DeltaCase {
    name: &'static str,
    focus: DeltaFocus,
    before: crate::component_manifest_canonical::CanonicalManifestV3,
    after: crate::component_manifest_canonical::CanonicalManifestV3,
    expected: ExpectedDelta,
}

fn case<'a>(
    name: &'static str,
    focus: DeltaFocus,
    before: ManifestParts<'a>,
    after: ManifestParts<'a>,
    expected: ExpectedDelta,
) -> DeltaCase {
    DeltaCase {
        name,
        focus,
        before: canonical(before),
        after: canonical(after),
        expected,
    }
}

fn cases() -> Vec<DeltaCase> {
    let mut out = Vec::with_capacity(80);
    let base = base_parts();
    let mut p = base_parts();
    p.version = (1, 0, 0, Some("alpha.2"));
    let mut q = base_parts();
    q.version = (1, 0, 0, None);
    let mut e = expected(VERSION);
    e.version = ComponentVersionRelationV1::Forward;
    out.push(case(
        "version-prerelease-to-release",
        DeltaFocus::Version,
        p,
        q,
        e,
    ));

    let mut p = base_parts();
    p.version = (1, 0, 1, None);
    let mut e = expected(VERSION);
    e.version = ComponentVersionRelationV1::Forward;
    out.push(case(
        "version-patch-forward",
        DeltaFocus::Version,
        base,
        p,
        e,
    ));
    let mut p = base_parts();
    p.version = (2, 0, 0, None);
    let mut e = expected(VERSION);
    e.version = ComponentVersionRelationV1::Forward;
    out.push(case(
        "version-major-forward",
        DeltaFocus::Version,
        base,
        p,
        e,
    ));
    let mut p = base_parts();
    p.version = (1, 1, 0, None);
    let mut e = expected(VERSION);
    e.version = ComponentVersionRelationV1::Forward;
    out.push(case(
        "version-minor-forward",
        DeltaFocus::Version,
        base,
        p,
        e,
    ));
    let mut p = base_parts();
    p.version = (0, 9, 0, None);
    let mut e = expected(VERSION);
    e.version = ComponentVersionRelationV1::Backward;
    out.push(case("version-backward", DeltaFocus::Version, base, p, e));
    let mut p = base_parts();
    p.version = (1, 0, 0, Some("alpha"));
    let mut e = expected(VERSION);
    e.version = ComponentVersionRelationV1::Backward;
    out.push(case(
        "version-release-to-prerelease",
        DeltaFocus::Version,
        base,
        p,
        e,
    ));
    let mut p = base_parts();
    p.version = (1, 0, 0, Some("alpha.1"));
    let mut q = p;
    q.version = (1, 0, 0, Some("alpha.2"));
    let mut e = expected(VERSION);
    e.version = ComponentVersionRelationV1::Forward;
    out.push(case(
        "version-prerelease-order",
        DeltaFocus::Version,
        p,
        q,
        e,
    ));

    let mut p = base_parts();
    p.display = Some("display");
    out.push(case(
        "display-introduced",
        DeltaFocus::Display,
        base,
        p,
        expected(DISPLAY),
    ));
    let mut p = base_parts();
    p.display = Some("first");
    let mut q = p;
    q.display = Some("second");
    out.push(case(
        "display-value-changed",
        DeltaFocus::Display,
        p,
        q,
        expected(DISPLAY),
    ));
    let mut p = base_parts();
    p.display = Some("removed");
    out.push(case(
        "display-removed",
        DeltaFocus::Display,
        p,
        base,
        expected(DISPLAY),
    ));
    let mut p = base_parts();
    p.display = Some("Café • 中文");
    out.push(case(
        "display-unicode-boundary",
        DeltaFocus::Display,
        base,
        p,
        expected(DISPLAY),
    ));

    let mut p = base_parts();
    p.architecture = Architecture::ArchitectureIndependent;
    out.push(case(
        "architecture-independent",
        DeltaFocus::Architecture,
        base,
        p,
        expected(ARCHITECTURE),
    ));
    let mut p = base_parts();
    p.architecture = Architecture::Aarch64;
    out.push(case(
        "architecture-aarch64",
        DeltaFocus::Architecture,
        base,
        p,
        expected(ARCHITECTURE),
    ));
    let mut p = base_parts();
    p.architecture = Architecture::X86_64;
    let mut q = p;
    q.architecture = Architecture::Aarch64;
    out.push(case(
        "architecture-x86-to-aarch64",
        DeltaFocus::Architecture,
        p,
        q,
        expected(ARCHITECTURE),
    ));
    let mut p = base_parts();
    p.architecture = Architecture::ArchitectureIndependent;
    let mut q = p;
    q.architecture = Architecture::X86_64;
    out.push(case(
        "architecture-independent-to-x86",
        DeltaFocus::Architecture,
        p,
        q,
        expected(ARCHITECTURE),
    ));

    let mut p = base_parts();
    p.backend = ExecutionBackend::LinuxGuest;
    p.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/app").unwrap());
    out.push(case(
        "execution-native-to-linux",
        DeltaFocus::Execution,
        base,
        p,
        expected(BACKEND_ENTRYPOINT),
    ));
    let mut p = base_parts();
    p.backend = ExecutionBackend::LinuxGuest;
    p.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/usr/bin/app").unwrap());
    let mut q = p;
    q.backend = ExecutionBackend::Native;
    q.entrypoint =
        SourceEntrypoint::Native(crate::component_manifest_types::NativeSymbol::new("main").unwrap());
    out.push(case(
        "execution-linux-to-native",
        DeltaFocus::Execution,
        p,
        q,
        expected(BACKEND_ENTRYPOINT),
    ));
    let mut p = base_parts();
    p.backend = ExecutionBackend::LinuxGuest;
    p.entrypoint =
        SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/native-target").unwrap());
    out.push(case(
        "execution-linux-target",
        DeltaFocus::Execution,
        base,
        p,
        expected(BACKEND_ENTRYPOINT),
    ));
    let compute_access_before = [compute_request(
        AcceleratorClass::Gpu,
        ComputeAccess::Shared,
    )];
    let compute_access_after = [compute_request(
        AcceleratorClass::Gpu,
        ComputeAccess::Exclusive,
    )];
    let mut compute_access_p = base_parts();
    compute_access_p.capabilities = &compute_access_before;
    let mut compute_access_q = base_parts();
    compute_access_q.capabilities = &compute_access_after;
    out.push(case(
        "compute-access-substitution",
        DeltaFocus::Capabilities,
        compute_access_p,
        compute_access_q,
        {
            let mut e = expected(CAPABILITY);
            e.capability_added = 1;
            e.capability_removed = 1;
            e
        },
    ));

    let mut p = base_parts();
    p.memory = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(10).unwrap());
    let mut e = expected(MEMORY);
    e.memory = ResourceLimitRelationV1::Introduced;
    out.push(case("memory-introduced", DeltaFocus::Memory, base, p, e));
    out.push(case("memory-removed", DeltaFocus::Memory, p, base, {
        let mut e = expected(MEMORY);
        e.memory = ResourceLimitRelationV1::Removed;
        e
    }));
    let mut q = p;
    q.memory = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(20).unwrap());
    out.push(case("memory-increased", DeltaFocus::Memory, p, q, {
        let mut e = expected(MEMORY);
        e.memory = ResourceLimitRelationV1::Increased;
        e
    }));
    let mut q = p;
    q.memory = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(5).unwrap());
    out.push(case("memory-decreased", DeltaFocus::Memory, p, q, {
        let mut e = expected(MEMORY);
        e.memory = ResourceLimitRelationV1::Decreased;
        e
    }));
    let fs_scope_before = [filesystem_request(
        FilesystemScope::ComponentData,
        FilesystemAccess::ReadOnly,
    )];
    let fs_scope_after = [filesystem_request(
        FilesystemScope::ComponentCache,
        FilesystemAccess::ReadOnly,
    )];
    let mut fs_scope_p = base_parts();
    fs_scope_p.capabilities = &fs_scope_before;
    let mut fs_scope_q = base_parts();
    fs_scope_q.capabilities = &fs_scope_after;
    out.push(case(
        "filesystem-scope-substitution",
        DeltaFocus::Capabilities,
        fs_scope_p,
        fs_scope_q,
        {
            let mut e = expected(CAPABILITY);
            e.capability_added = 1;
            e.capability_removed = 1;
            e
        },
    ));

    let mut p = base_parts();
    p.cpu = OptionalLimit::Limited(MilliCores::new(100).unwrap());
    out.push(case("cpu-introduced", DeltaFocus::Cpu, base, p, {
        let mut e = expected(CPU);
        e.cpu = ResourceLimitRelationV1::Introduced;
        e
    }));
    out.push(case("cpu-removed", DeltaFocus::Cpu, p, base, {
        let mut e = expected(CPU);
        e.cpu = ResourceLimitRelationV1::Removed;
        e
    }));
    let mut q = p;
    q.cpu = OptionalLimit::Limited(MilliCores::new(200).unwrap());
    out.push(case("cpu-increased", DeltaFocus::Cpu, p, q, {
        let mut e = expected(CPU);
        e.cpu = ResourceLimitRelationV1::Increased;
        e
    }));
    let mut q = p;
    q.cpu = OptionalLimit::Limited(MilliCores::new(50).unwrap());
    out.push(case("cpu-decreased", DeltaFocus::Cpu, p, q, {
        let mut e = expected(CPU);
        e.cpu = ResourceLimitRelationV1::Decreased;
        e
    }));
    let fs_access_before = [filesystem_request(
        FilesystemScope::ComponentData,
        FilesystemAccess::ReadOnly,
    )];
    let fs_access_after = [filesystem_request(
        FilesystemScope::ComponentData,
        FilesystemAccess::ReadWrite,
    )];
    let mut fs_access_p = base_parts();
    fs_access_p.capabilities = &fs_access_before;
    let mut fs_access_q = base_parts();
    fs_access_q.capabilities = &fs_access_after;
    out.push(case(
        "filesystem-access-substitution",
        DeltaFocus::Capabilities,
        fs_access_p,
        fs_access_q,
        {
            let mut e = expected(CAPABILITY);
            e.capability_added = 1;
            e.capability_removed = 1;
            e
        },
    ));

    let mut p = base_parts();
    p.storage = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(10).unwrap());
    out.push(case("storage-introduced", DeltaFocus::Storage, base, p, {
        let mut e = expected(STORAGE);
        e.storage = ResourceLimitRelationV1::Introduced;
        e
    }));
    out.push(case("storage-removed", DeltaFocus::Storage, p, base, {
        let mut e = expected(STORAGE);
        e.storage = ResourceLimitRelationV1::Removed;
        e
    }));
    let mut q = p;
    q.storage = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(20).unwrap());
    out.push(case("storage-increased", DeltaFocus::Storage, p, q, {
        let mut e = expected(STORAGE);
        e.storage = ResourceLimitRelationV1::Increased;
        e
    }));
    let mut q = p;
    q.storage = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(5).unwrap());
    out.push(case("storage-decreased", DeltaFocus::Storage, p, q, {
        let mut e = expected(STORAGE);
        e.storage = ResourceLimitRelationV1::Decreased;
        e
    }));
    let network_scope_before = [network_request(
        NetworkScope::Loopback,
        NetworkProtocol::Tcp,
        NetworkOperation::Connect,
    )];
    let network_scope_after = [network_request(
        NetworkScope::Internet,
        NetworkProtocol::Tcp,
        NetworkOperation::Connect,
    )];
    let mut network_scope_p = base_parts();
    network_scope_p.capabilities = &network_scope_before;
    let mut network_scope_q = base_parts();
    network_scope_q.capabilities = &network_scope_after;
    out.push(case(
        "network-scope-substitution",
        DeltaFocus::Capabilities,
        network_scope_p,
        network_scope_q,
        {
            let mut e = expected(CAPABILITY);
            e.capability_added = 1;
            e.capability_removed = 1;
            e
        },
    ));

    let one_service = [service("org.example.service.one")];
    let two_services = [
        service("org.example.service.one"),
        service("org.example.service.two"),
    ];
    let mut p = base_parts();
    p.provided = &one_service;
    out.push(case("provided-add-one", DeltaFocus::Provided, base, p, {
        let mut e = expected(PROVIDED);
        e.provided_added = 1;
        e
    }));
    out.push(case(
        "provided-remove-one",
        DeltaFocus::Provided,
        p,
        base,
        {
            let mut e = expected(PROVIDED);
            e.provided_removed = 1;
            e
        },
    ));
    let identical_canonical = canonical(base);
    out.push(DeltaCase {
        name: "identical-canonical-manifest",
        focus: DeltaFocus::Identical,
        before: identical_canonical.clone(),
        after: identical_canonical,
        expected: expected(EMPTY),
    });
    let mut p = base_parts();
    p.provided = &one_service;
    let mut q = base_parts();
    q.provided = &two_services;
    out.push(case(
        "provided-overlap-add-one",
        DeltaFocus::Provided,
        p,
        q,
        {
            let mut e = expected(PROVIDED);
            e.provided_added = 1;
            e
        },
    ));
    let network_operation_before = [network_request(
        NetworkScope::Internet,
        NetworkProtocol::Tcp,
        NetworkOperation::Connect,
    )];
    let network_operation_after = [network_request(
        NetworkScope::Internet,
        NetworkProtocol::Tcp,
        NetworkOperation::Listen,
    )];
    let mut network_operation_p = base_parts();
    network_operation_p.capabilities = &network_operation_before;
    let mut network_operation_q = base_parts();
    network_operation_q.capabilities = &network_operation_after;
    out.push(case(
        "network-operation-substitution",
        DeltaFocus::Capabilities,
        network_operation_p,
        network_operation_q,
        {
            let mut e = expected(CAPABILITY);
            e.capability_added = 1;
            e.capability_removed = 1;
            e
        },
    ));
    let one_service_b = [service("org.example.service.two")];
    let mut q = base_parts();
    q.provided = &one_service_b;
    out.push(case(
        "provided-disjoint-replacement",
        DeltaFocus::Provided,
        p,
        q,
        {
            let mut e = expected(PROVIDED);
            e.provided_added = 1;
            e.provided_removed = 1;
            e
        },
    ));

    let one_required = [service_dependency("org.example.service.required")];
    let component_required = [component_dependency("org.example.component.required")];
    let both_required = [
        service_dependency("org.example.service.required"),
        component_dependency("org.example.component.required"),
    ];
    let mut p = base_parts();
    p.required = &one_required;
    out.push(case(
        "required-service-add",
        DeltaFocus::Required,
        base,
        p,
        {
            let mut e = expected(REQUIRED);
            e.required_added = 1;
            e
        },
    ));
    out.push(case(
        "required-service-remove",
        DeltaFocus::Required,
        p,
        base,
        {
            let mut e = expected(REQUIRED);
            e.required_removed = 1;
            e
        },
    ));
    let mut p = base_parts();
    p.required = &component_required;
    out.push(case(
        "required-component-add",
        DeltaFocus::Required,
        base,
        p,
        {
            let mut e = expected(REQUIRED);
            e.required_added = 1;
            e
        },
    ));
    let mut q = base_parts();
    q.required = &[];
    out.push(case(
        "required-component-remove",
        DeltaFocus::Required,
        p,
        q,
        {
            let mut e = expected(REQUIRED);
            e.required_removed = 1;
            e
        },
    ));
    let device_class_before = [device_request(DeviceClass::Display, DeviceAccess::Shared)];
    let device_class_after = [device_request(DeviceClass::Camera, DeviceAccess::Shared)];
    let mut device_class_p = base_parts();
    device_class_p.capabilities = &device_class_before;
    let mut device_class_q = base_parts();
    device_class_q.capabilities = &device_class_after;
    out.push(case(
        "device-class-substitution",
        DeltaFocus::Capabilities,
        device_class_p,
        device_class_q,
        {
            let mut e = expected(CAPABILITY);
            e.capability_added = 1;
            e.capability_removed = 1;
            e
        },
    ));
    let mut q = base_parts();
    q.required = &one_required;
    let mut r = base_parts();
    r.required = &both_required;
    out.push(case(
        "required-mixed-kind-add",
        DeltaFocus::Required,
        q,
        r,
        {
            let mut e = expected(REQUIRED);
            e.required_added = 1;
            e
        },
    ));
    let shared_required = service_dependency("org.example.required.shared");
    let before_component_required = component_dependency("org.example.component.before");
    let after_component_required = component_dependency("org.example.component.after");
    let overlap_before = [shared_required, before_component_required];
    let overlap_after = [shared_required, after_component_required];
    let mut s = base_parts();
    s.required = &overlap_after;
    let mut p = base_parts();
    p.required = &overlap_before;
    out.push(case(
        "required-overlap-component-replacement",
        DeltaFocus::Required,
        p,
        s,
        {
            let mut e = expected(REQUIRED);
            e.required_added = 1;
            e.required_removed = 1;
            e
        },
    ));

    let fs = [filesystem_request(
        FilesystemScope::ComponentData,
        FilesystemAccess::ReadOnly,
    )];
    let net = [network_request(
        NetworkScope::Loopback,
        NetworkProtocol::Tcp,
        NetworkOperation::Connect,
    )];
    let dev = [device_request(DeviceClass::Display, DeviceAccess::Shared)];
    let accelerator = [compute_request(
        AcceleratorClass::Gpu,
        ComputeAccess::Shared,
    )];
    let mut p = base_parts();
    p.capabilities = &fs;
    out.push(case(
        "capability-filesystem",
        DeltaFocus::Capabilities,
        base,
        p,
        {
            let mut e = expected(CAPABILITY);
            e.capability_added = 1;
            e
        },
    ));
    let mut p = base_parts();
    p.capabilities = &net;
    out.push(case(
        "capability-network-qualifiers",
        DeltaFocus::Capabilities,
        base,
        p,
        {
            let mut e = expected(CAPABILITY);
            e.capability_added = 1;
            e
        },
    ));
    let mut p = base_parts();
    p.capabilities = &dev;
    out.push(case(
        "capability-device",
        DeltaFocus::Capabilities,
        base,
        p,
        {
            let mut e = expected(CAPABILITY);
            e.capability_added = 1;
            e
        },
    ));
    let mut p = base_parts();
    p.capabilities = &accelerator;
    out.push(case(
        "capability-compute",
        DeltaFocus::Capabilities,
        base,
        p,
        {
            let mut e = expected(CAPABILITY);
            e.capability_added = 1;
            e
        },
    ));
    let service_cap = [service_request(
        service("org.example.service.required"),
        ServiceOperation::Invoke,
    )];
    let mut p = base_parts();
    p.required = &one_required;
    p.capabilities = &service_cap;
    out.push(case(
        "capability-service",
        DeltaFocus::Capabilities,
        base,
        p,
        {
            let mut e = expected(REQUIRED_CAPABILITY);
            e.required_added = 1;
            e.capability_added = 1;
            e
        },
    ));
    let mut q = base_parts();
    q.required = &one_required;
    out.push(case("capability-remove", DeltaFocus::Capabilities, p, q, {
        let mut e = expected(CAPABILITY);
        e.capability_removed = 1;
        e
    }));
    let mut q = base_parts();
    q.required = &one_required;
    q.capabilities = &net;
    out.push(case(
        "capability-class-service-to-network",
        DeltaFocus::Capabilities,
        p,
        q,
        {
            let mut e = expected(CAPABILITY);
            e.capability_added = 1;
            e.capability_removed = 1;
            e
        },
    ));
    let device_access_before = [device_request(DeviceClass::Display, DeviceAccess::Shared)];
    let device_access_after = [device_request(
        DeviceClass::Display,
        DeviceAccess::Exclusive,
    )];
    let mut device_access_p = base_parts();
    device_access_p.capabilities = &device_access_before;
    let mut device_access_q = base_parts();
    device_access_q.capabilities = &device_access_after;
    out.push(case(
        "device-access-substitution",
        DeltaFocus::Capabilities,
        device_access_p,
        device_access_q,
        {
            let mut e = expected(CAPABILITY);
            e.capability_added = 1;
            e.capability_removed = 1;
            e
        },
    ));

    let mut p = base_parts();
    p.version = (2, 0, 0, None);
    p.display = Some("mixed");
    p.memory = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(10).unwrap());
    out.push(case(
        "mixed-version-display-memory",
        DeltaFocus::Mixed,
        base,
        p,
        {
            let mut e = expected(VERSION_DISPLAY_MEMORY);
            e.version = ComponentVersionRelationV1::Forward;
            e.memory = ResourceLimitRelationV1::Introduced;
            e
        },
    ));
    let mut p = base_parts();
    p.version = (2, 0, 0, None);
    p.display = Some("execution");
    p.architecture = Architecture::Aarch64;
    p.backend = ExecutionBackend::LinuxGuest;
    p.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/mixed").unwrap());
    p.cpu = OptionalLimit::Limited(MilliCores::new(10).unwrap());
    out.push(case(
        "mixed-execution-resource",
        DeltaFocus::Mixed,
        base,
        p,
        {
            let mut e = expected(EXECUTION_RESOURCE);
            e.version = ComponentVersionRelationV1::Forward;
            e.cpu = ResourceLimitRelationV1::Introduced;
            e
        },
    ));
    let mut p = base_parts();
    p.required = &one_required;
    p.capabilities = &service_cap;
    out.push(case(
        "mixed-required-capability",
        DeltaFocus::Mixed,
        base,
        p,
        {
            let mut e = expected(REQUIRED_CAPABILITY);
            e.required_added = 1;
            e.capability_added = 1;
            e
        },
    ));
    let mut p = base_parts();
    p.provided = &one_service;
    p.required = &one_required;
    out.push(case(
        "mixed-provided-required",
        DeltaFocus::Mixed,
        base,
        p,
        {
            let mut e = expected(&[
                RevisionChangeKindV1::ProvidedServices,
                RevisionChangeKindV1::RequiredDependencies,
            ]);
            e.provided_added = 1;
            e.required_added = 1;
            e
        },
    ));
    let mut p = base_parts();
    p.storage = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(10).unwrap());
    p.capabilities = &fs;
    out.push(case(
        "mixed-storage-capability",
        DeltaFocus::Mixed,
        base,
        p,
        {
            let mut e = expected(&[
                RevisionChangeKindV1::StorageLimit,
                RevisionChangeKindV1::CapabilityRequests,
            ]);
            e.storage = ResourceLimitRelationV1::Introduced;
            e.capability_added = 1;
            e
        },
    ));

    let provided_a = provided_set_a_16();
    let provided_b = provided_set_b_16();
    let required_a = required_set_a_32();
    let required_b = required_set_b_32();
    let required_union = required_union_32();
    let caps_a = capability_set_a_32();
    let caps_b = capability_set_b_32();
    let mut max_before = base_parts();
    max_before.provided = &provided_a;
    max_before.required = &required_a;
    max_before.capabilities = &caps_a;
    let mut p = base_parts();
    p.version = (2, 0, 0, None);
    p.display = Some("maximum");
    p.architecture = Architecture::Aarch64;
    p.backend = ExecutionBackend::LinuxGuest;
    p.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/maximum").unwrap());
    p.memory = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(10).unwrap());
    p.cpu = OptionalLimit::Limited(MilliCores::new(10).unwrap());
    p.storage = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(10).unwrap());
    p.provided = &provided_b;
    p.required = &required_b;
    p.capabilities = &caps_b;
    let mut e = expected(ALL_DIMENSIONS);
    e.version = ComponentVersionRelationV1::Forward;
    e.memory = ResourceLimitRelationV1::Introduced;
    e.cpu = ResourceLimitRelationV1::Introduced;
    e.storage = ResourceLimitRelationV1::Introduced;
    e.provided_added = 16;
    e.provided_removed = 16;
    e.required_added = 32;
    e.required_removed = 32;
    e.capability_added = 32;
    e.capability_removed = 32;
    out.push(case(
        "maximum-all-dimensions-16-32-32",
        DeltaFocus::MaximumAllDimensions,
        max_before,
        p,
        e,
    ));
    let mut p = base_parts();
    p.provided = &provided_a;
    let mut q = base_parts();
    q.provided = &provided_b;
    out.push(case(
        "provided-maximum-disjoint-replacement",
        DeltaFocus::Provided,
        p,
        q,
        {
            let mut e = expected(PROVIDED);
            e.provided_added = 16;
            e.provided_removed = 16;
            e
        },
    ));
    out.push(case(
        "provided-maximum-remove",
        DeltaFocus::Provided,
        p,
        base,
        {
            let mut e = expected(PROVIDED);
            e.provided_removed = 16;
            e
        },
    ));
    let mut p = base_parts();
    p.required = &required_a;
    let mut q = base_parts();
    q.required = &required_b;
    out.push(case(
        "required-maximum-disjoint-replacement",
        DeltaFocus::Required,
        p,
        q,
        {
            let mut e = expected(REQUIRED);
            e.required_added = 32;
            e.required_removed = 32;
            e
        },
    ));
    out.push(case(
        "required-maximum-remove",
        DeltaFocus::Required,
        p,
        base,
        {
            let mut e = expected(REQUIRED);
            e.required_removed = 32;
            e
        },
    ));
    let mut p = base_parts();
    p.required = &required_union;
    p.capabilities = &caps_a;
    let mut q = base_parts();
    q.required = &required_union;
    q.capabilities = &caps_b;
    out.push(case(
        "capability-maximum-disjoint-replacement",
        DeltaFocus::Capabilities,
        p,
        q,
        {
            let mut e = expected(CAPABILITY);
            e.capability_added = 32;
            e.capability_removed = 32;
            e
        },
    ));
    out.push(case(
        "capability-maximum-remove",
        DeltaFocus::Capabilities,
        p,
        {
            let mut q = base_parts();
            q.required = &required_union;
            q
        },
        {
            let mut e = expected(CAPABILITY);
            e.capability_removed = 32;
            e
        },
    ));
    let mut q = base_parts();
    q.required = &required_union;
    q.capabilities = &caps_b;
    out.push(case(
        "capability-maximum-add",
        DeltaFocus::Capabilities,
        {
            let mut p = base_parts();
            p.required = &required_union;
            p
        },
        q,
        {
            let mut e = expected(CAPABILITY);
            e.capability_added = 32;
            e
        },
    ));

    let provided_overlap = [provided_a[0], provided_a[1], provided_b[0]];
    let mut p = base_parts();
    p.provided = &provided_a[..3];
    let mut q = base_parts();
    q.provided = &provided_overlap;
    out.push(case(
        "provided-three-item-overlap",
        DeltaFocus::Provided,
        p,
        q,
        {
            let mut e = expected(PROVIDED);
            e.provided_added = 1;
            e.provided_removed = 1;
            e
        },
    ));
    let same_text_service = [service_dependency("org.example.same.text")];
    let same_text_component = [component_dependency("org.example.same.text")];
    let mut p = base_parts();
    p.required = &same_text_service;
    let mut q = base_parts();
    q.required = &same_text_component;
    out.push(case(
        "required-same-text-kind-substitution",
        DeltaFocus::Required,
        p,
        q,
        {
            let mut e = expected(REQUIRED);
            e.required_added = 1;
            e.required_removed = 1;
            e
        },
    ));
    let qualifier_a = [network_request(
        NetworkScope::Internet,
        NetworkProtocol::Tcp,
        NetworkOperation::Connect,
    )];
    let qualifier_b = [network_request(
        NetworkScope::Internet,
        NetworkProtocol::Udp,
        NetworkOperation::Connect,
    )];
    let mut p = base_parts();
    p.capabilities = &qualifier_a;
    let mut q = base_parts();
    q.capabilities = &qualifier_b;
    out.push(case(
        "capability-qualifier-protocol-substitution",
        DeltaFocus::Capabilities,
        p,
        q,
        {
            let mut e = expected(CAPABILITY);
            e.capability_added = 1;
            e.capability_removed = 1;
            e
        },
    ));
    let mut p = base_parts();
    p.required = &required_union;
    p.capabilities = &caps_a;
    let mut q = p;
    q.required = &required_b;
    q.capabilities = &caps_b;
    out.push(case(
        "mixed-required-maximum-capability",
        DeltaFocus::Mixed,
        p,
        q,
        {
            let mut e = expected(&[
                RevisionChangeKindV1::RequiredDependencies,
                RevisionChangeKindV1::CapabilityRequests,
            ]);
            e.required_added = 19;
            e.required_removed = 19;
            e.capability_added = 32;
            e.capability_removed = 32;
            e
        },
    ));
    let mut p = base_parts();
    p.architecture = Architecture::ArchitectureIndependent;
    p.backend = ExecutionBackend::LinuxGuest;
    p.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/independent").unwrap());
    let mut q = p;
    q.architecture = Architecture::Aarch64;
    q.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/bin/aarch").unwrap());
    out.push(case(
        "mixed-architecture-entrypoint",
        DeltaFocus::Mixed,
        p,
        q,
        expected(&[
            RevisionChangeKindV1::Architecture,
            RevisionChangeKindV1::Entrypoint,
        ]),
    ));
    let mut p = base_parts();
    p.memory = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(10).unwrap());
    p.cpu = OptionalLimit::Limited(MilliCores::new(10).unwrap());
    p.storage = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(10).unwrap());
    out.push(case(
        "mixed-three-resource-limits",
        DeltaFocus::Mixed,
        base,
        p,
        {
            let mut e = expected(&[
                RevisionChangeKindV1::MemoryLimit,
                RevisionChangeKindV1::CpuLimit,
                RevisionChangeKindV1::StorageLimit,
            ]);
            e.memory = ResourceLimitRelationV1::Introduced;
            e.cpu = ResourceLimitRelationV1::Introduced;
            e.storage = ResourceLimitRelationV1::Introduced;
            e
        },
    ));
    let mut p = base_parts();
    p.entrypoint = SourceEntrypoint::Native(
        crate::component_manifest_types::NativeSymbol::new("entrypoint_only").unwrap(),
    );
    out.push(case(
        "entrypoint-native-symbol-only",
        DeltaFocus::Entrypoint,
        base,
        p,
        expected(ENTRYPOINT),
    ));
    let service_id_a = service("org.example.mapping.service.a");
    let service_id_b = service("org.example.mapping.service.b");
    let service_id_required = [
        service_dependency("org.example.mapping.service.a"),
        service_dependency("org.example.mapping.service.b"),
    ];
    let service_id_before = [service_request(service_id_a, ServiceOperation::Invoke)];
    let service_id_after = [service_request(service_id_b, ServiceOperation::Invoke)];
    let mut service_id_p = base_parts();
    service_id_p.required = &service_id_required;
    service_id_p.capabilities = &service_id_before;
    let mut service_id_q = service_id_p;
    service_id_q.capabilities = &service_id_after;
    out.push(case(
        "service-id-substitution",
        DeltaFocus::Capabilities,
        service_id_p,
        service_id_q,
        {
            let mut e = expected(CAPABILITY);
            e.capability_added = 1;
            e.capability_removed = 1;
            e
        },
    ));
    let required_overlap = &required_a[..16];
    let mut p = base_parts();
    p.required = required_overlap;
    let mut q = base_parts();
    q.required = &required_a;
    out.push(case(
        "required-maximum-prefix-extension",
        DeltaFocus::Required,
        p,
        q,
        {
            let mut e = expected(REQUIRED);
            e.required_added = 16;
            e
        },
    ));
    let mut p = base_parts();
    p.required = &required_union;
    let mut q = base_parts();
    q.required = &required_union;
    q.capabilities = &caps_a;
    out.push(case(
        "capability-maximum-all-five-classes",
        DeltaFocus::Capabilities,
        p,
        q,
        {
            let mut e = expected(CAPABILITY);
            e.capability_added = 32;
            e
        },
    ));
    let compute_class_before = [compute_request(
        AcceleratorClass::Gpu,
        ComputeAccess::Shared,
    )];
    let compute_class_after = [compute_request(
        AcceleratorClass::Npu,
        ComputeAccess::Shared,
    )];
    let mut compute_class_p = base_parts();
    compute_class_p.capabilities = &compute_class_before;
    let mut compute_class_q = base_parts();
    compute_class_q.capabilities = &compute_class_after;
    out.push(case(
        "compute-class-substitution",
        DeltaFocus::Capabilities,
        compute_class_p,
        compute_class_q,
        {
            let mut e = expected(CAPABILITY);
            e.capability_added = 1;
            e.capability_removed = 1;
            e
        },
    ));
    let service_operation_id = service("org.example.mapping.service.operation");
    let service_operation_required = [service_dependency("org.example.mapping.service.operation")];
    let service_operation_before = [service_request(
        service_operation_id,
        ServiceOperation::Invoke,
    )];
    let service_operation_after = [service_request(
        service_operation_id,
        ServiceOperation::Subscribe,
    )];
    let mut service_operation_p = base_parts();
    service_operation_p.required = &service_operation_required;
    service_operation_p.capabilities = &service_operation_before;
    let mut service_operation_q = service_operation_p;
    service_operation_q.capabilities = &service_operation_after;
    out.push(case(
        "service-operation-substitution",
        DeltaFocus::Capabilities,
        service_operation_p,
        service_operation_q,
        {
            let mut e = expected(CAPABILITY);
            e.capability_added = 1;
            e.capability_removed = 1;
            e
        },
    ));
    out
}

fn focus_is_truthful(focus: DeltaFocus, changed: &[RevisionChangeKindV1]) -> bool {
    match focus {
        DeltaFocus::Identical => changed == EMPTY,
        DeltaFocus::Version => changed == VERSION,
        DeltaFocus::Display => changed == DISPLAY,
        DeltaFocus::Architecture => changed == ARCHITECTURE,
        DeltaFocus::Execution => changed == ENTRYPOINT || changed == BACKEND_ENTRYPOINT,
        DeltaFocus::Memory => changed == MEMORY,
        DeltaFocus::Cpu => changed == CPU,
        DeltaFocus::Storage => changed == STORAGE,
        DeltaFocus::Entrypoint => changed == ENTRYPOINT,
        DeltaFocus::Provided => changed == PROVIDED,
        DeltaFocus::Required => changed == REQUIRED,
        DeltaFocus::Capabilities => changed == CAPABILITY || changed == REQUIRED_CAPABILITY,
        DeltaFocus::Mixed => changed.len() > 1,
        DeltaFocus::MaximumAllDimensions => changed == ALL_DIMENSIONS,
    }
}

fn capability_qualifier_pair(name: &str) -> Option<(CapabilityRequest, CapabilityRequest)> {
    match name {
        "filesystem-scope-substitution" => Some((
            filesystem_request(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
            filesystem_request(FilesystemScope::ComponentCache, FilesystemAccess::ReadOnly),
        )),
        "filesystem-access-substitution" => Some((
            filesystem_request(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
            filesystem_request(FilesystemScope::ComponentData, FilesystemAccess::ReadWrite),
        )),
        "network-scope-substitution" => Some((
            network_request(
                NetworkScope::Loopback,
                NetworkProtocol::Tcp,
                NetworkOperation::Connect,
            ),
            network_request(
                NetworkScope::Internet,
                NetworkProtocol::Tcp,
                NetworkOperation::Connect,
            ),
        )),
        "network-protocol-substitution" => Some((
            network_request(
                NetworkScope::Internet,
                NetworkProtocol::Tcp,
                NetworkOperation::Connect,
            ),
            network_request(
                NetworkScope::Internet,
                NetworkProtocol::Udp,
                NetworkOperation::Connect,
            ),
        )),
        "network-operation-substitution" => Some((
            network_request(
                NetworkScope::Internet,
                NetworkProtocol::Tcp,
                NetworkOperation::Connect,
            ),
            network_request(
                NetworkScope::Internet,
                NetworkProtocol::Tcp,
                NetworkOperation::Listen,
            ),
        )),
        "device-class-substitution" => Some((
            device_request(DeviceClass::Display, DeviceAccess::Shared),
            device_request(DeviceClass::Camera, DeviceAccess::Shared),
        )),
        "device-access-substitution" => Some((
            device_request(DeviceClass::Display, DeviceAccess::Shared),
            device_request(DeviceClass::Display, DeviceAccess::Exclusive),
        )),
        "service-id-substitution" => Some((
            service_request(
                service("org.example.mapping.service.a"),
                ServiceOperation::Invoke,
            ),
            service_request(
                service("org.example.mapping.service.b"),
                ServiceOperation::Invoke,
            ),
        )),
        "service-operation-substitution" => Some((
            service_request(
                service("org.example.mapping.service.operation"),
                ServiceOperation::Invoke,
            ),
            service_request(
                service("org.example.mapping.service.operation"),
                ServiceOperation::Subscribe,
            ),
        )),
        "compute-class-substitution" => Some((
            compute_request(AcceleratorClass::Gpu, ComputeAccess::Shared),
            compute_request(AcceleratorClass::Npu, ComputeAccess::Shared),
        )),
        "compute-access-substitution" => Some((
            compute_request(AcceleratorClass::Gpu, ComputeAccess::Shared),
            compute_request(AcceleratorClass::Gpu, ComputeAccess::Exclusive),
        )),
        _ => None,
    }
}

#[test]
fn eighty_direct_named_cases_have_explicit_focus_and_structural_expectations() {
    let cases = std::thread::Builder::new()
        .name("cm6b-mapping-cases".into())
        .stack_size(64 * 1024 * 1024)
        .spawn(cases)
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(cases.len(), 80);
    let mut names = std::collections::BTreeSet::new();
    let mut focused = 0;
    let mut expectation_mismatches = 0;
    for case in cases {
        assert!(names.insert(case.name));
        let result = revision_delta_v1(&case.before, &case.after).unwrap();
        let actual: Vec<_> = result.changed_iter().collect();
        assert!(
            focus_is_truthful(case.focus, &actual),
            "focus {:?}: {}",
            case.focus,
            case.name
        );
        focused += 1;
        if actual != case.expected.changed
            || result.version_relation() != case.expected.version
            || result.memory_limit_relation() != case.expected.memory
            || result.cpu_limit_relation() != case.expected.cpu
            || result.storage_limit_relation() != case.expected.storage
        {
            expectation_mismatches += 1;
        }
        assert_eq!(
            result.changed_len() as usize,
            case.expected.changed.len(),
            "{}",
            case.name
        );
        assert_eq!(
            result.provided_services().added_len(),
            case.expected.provided_added,
            "{}",
            case.name
        );
        assert_eq!(
            result.provided_services().removed_len(),
            case.expected.provided_removed,
            "{}",
            case.name
        );
        assert_eq!(
            result.required_dependencies().added_len(),
            case.expected.required_added,
            "{}",
            case.name
        );
        assert_eq!(
            result.required_dependencies().removed_len(),
            case.expected.required_removed,
            "{}",
            case.name
        );
        assert_eq!(
            result.capability_requests().added_len(),
            case.expected.capability_added,
            "{}",
            case.name
        );
        assert_eq!(
            result.capability_requests().removed_len(),
            case.expected.capability_removed,
            "{}",
            case.name
        );
        if let Some((expected_before, expected_after)) = capability_qualifier_pair(case.name) {
            assert_eq!(
                case.before.capability_requests().iter().collect::<Vec<_>>(),
                vec![expected_before],
                "{} before qualifier",
                case.name
            );
            assert_eq!(
                case.after.capability_requests().iter().collect::<Vec<_>>(),
                vec![expected_after],
                "{} after qualifier",
                case.name
            );
            assert_eq!(actual, CAPABILITY, "{} changed kinds", case.name);
            assert_eq!(result.capability_requests().added_len(), 1, "{}", case.name);
            assert_eq!(
                result.capability_requests().removed_len(),
                1,
                "{}",
                case.name
            );
            assert_eq!(
                result
                    .capability_requests()
                    .added_iter()
                    .collect::<Vec<_>>(),
                vec![expected_after],
                "{} added item",
                case.name
            );
            assert_eq!(
                result
                    .capability_requests()
                    .removed_iter()
                    .collect::<Vec<_>>(),
                vec![expected_before],
                "{} removed item",
                case.name
            );
        }
        let facts = update_compatibility_facts_v1(&result);
        assert_eq!(
            facts.same_canonical_content(),
            case.expected.changed.is_empty(),
            "{}",
            case.name
        );
        assert_eq!(
            facts.version_relation(),
            case.expected.version,
            "{}",
            case.name
        );
        assert_eq!(
            facts.version_only_change(),
            case.expected.changed == VERSION,
            "{}",
            case.name
        );
        assert_eq!(
            facts.display_only_change(),
            case.expected.changed == DISPLAY,
            "{}",
            case.name
        );
        if case.name == "identical-canonical-manifest" {
            assert_eq!(case.before, case.after);
            assert_eq!(actual, EMPTY);
            assert_eq!(result.changed_len(), 0);
            assert_eq!(result.version_relation(), ComponentVersionRelationV1::Equal);
            assert_eq!(
                result.memory_limit_relation(),
                ResourceLimitRelationV1::Unchanged
            );
            assert_eq!(
                result.cpu_limit_relation(),
                ResourceLimitRelationV1::Unchanged
            );
            assert_eq!(
                result.storage_limit_relation(),
                ResourceLimitRelationV1::Unchanged
            );
            assert!(result.provided_services().added_iter().next().is_none());
            assert!(result.provided_services().removed_iter().next().is_none());
            assert!(result.required_dependencies().added_iter().next().is_none());
            assert!(result
                .required_dependencies()
                .removed_iter()
                .next()
                .is_none());
            assert!(result.capability_requests().added_iter().next().is_none());
            assert!(result.capability_requests().removed_iter().next().is_none());
            assert_eq!(result.provided_services().added_at(0), None);
            assert_eq!(result.provided_services().removed_at(0), None);
            assert_eq!(result.required_dependencies().added_at(0), None);
            assert_eq!(result.required_dependencies().removed_at(0), None);
            assert_eq!(result.capability_requests().added_at(0), None);
            assert_eq!(result.capability_requests().removed_at(0), None);
            assert!(facts.same_canonical_content());
            assert!(facts.same_revision_identity());
            assert!(!facts.fingerprint_changed());
            assert!(!facts.version_changed());
            assert!(!facts.content_changed_without_version_change());
            assert!(!facts.version_only_change());
            assert!(!facts.display_only_change());
            assert!(!facts.execution_declaration_changed());
            assert!(!facts.resource_declaration_changed());
        }
        match case.name {
            "required-component-remove" => {
                let expected_removed = component_dependency("org.example.component.required");
                assert_eq!(
                    case.before
                        .service_dependencies()
                        .required_iter()
                        .collect::<Vec<_>>(),
                    vec![expected_removed]
                );
                assert!(case
                    .after
                    .service_dependencies()
                    .required_iter()
                    .next()
                    .is_none());
                assert_eq!(actual, REQUIRED);
                assert!(result.required_dependencies().added_iter().next().is_none());
                assert_eq!(
                    result
                        .required_dependencies()
                        .removed_iter()
                        .collect::<Vec<_>>(),
                    vec![expected_removed]
                );
                assert_eq!(result.required_dependencies().added_at(0), None);
                assert_eq!(
                    result.required_dependencies().removed_at(0),
                    Some(expected_removed)
                );
                assert_eq!(result.required_dependencies().removed_at(1), None);
            }
            "required-same-text-kind-substitution" => {
                let expected_service = service_dependency("org.example.same.text");
                let expected_component = component_dependency("org.example.same.text");
                assert_eq!(
                    case.before
                        .service_dependencies()
                        .required_iter()
                        .collect::<Vec<_>>(),
                    vec![expected_service]
                );
                assert_eq!(
                    case.after
                        .service_dependencies()
                        .required_iter()
                        .collect::<Vec<_>>(),
                    vec![expected_component]
                );
                assert_eq!(
                    result
                        .required_dependencies()
                        .added_iter()
                        .collect::<Vec<_>>(),
                    vec![expected_component]
                );
                assert_eq!(
                    result
                        .required_dependencies()
                        .removed_iter()
                        .collect::<Vec<_>>(),
                    vec![expected_service]
                );
                assert_eq!(
                    result.required_dependencies().added_at(0),
                    Some(expected_component)
                );
                assert_eq!(
                    result.required_dependencies().removed_at(0),
                    Some(expected_service)
                );
                assert_eq!(result.required_dependencies().added_at(1), None);
                assert_eq!(result.required_dependencies().removed_at(1), None);
            }
            "required-overlap-component-replacement" => {
                let shared = service_dependency("org.example.required.shared");
                let removed = component_dependency("org.example.component.before");
                let added = component_dependency("org.example.component.after");
                let before_items: Vec<_> =
                    case.before.service_dependencies().required_iter().collect();
                let after_items: Vec<_> =
                    case.after.service_dependencies().required_iter().collect();
                assert_eq!(before_items.len(), 2);
                assert_eq!(after_items.len(), 2);
                assert!(before_items.contains(&shared));
                assert!(after_items.contains(&shared));
                let intersection_size = before_items
                    .iter()
                    .filter(|item| after_items.contains(item))
                    .count();
                assert_eq!(intersection_size, 1);
                assert_eq!(
                    result
                        .required_dependencies()
                        .added_iter()
                        .collect::<Vec<_>>(),
                    vec![added]
                );
                assert_eq!(
                    result
                        .required_dependencies()
                        .removed_iter()
                        .collect::<Vec<_>>(),
                    vec![removed]
                );
                assert_eq!(result.required_dependencies().added_at(0), Some(added));
                assert_eq!(result.required_dependencies().removed_at(0), Some(removed));
                assert_eq!(result.required_dependencies().added_at(1), None);
                assert_eq!(result.required_dependencies().removed_at(1), None);
            }
            _ => {}
        }
    }
    assert_eq!(names.len(), 80);
    assert_eq!(focused, 80);
    assert_eq!(expectation_mismatches, 0);
    eprintln!("CM6B_R3_MAPPING_MATRIX named_cases=80 truthful_names=80 explicit_expectations=80 identical_cases=1 expectation_mismatches=0 decorative_names=0");
}
