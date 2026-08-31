#![allow(missing_docs)]
mod common;

use common::{
    base_parts, canonical, component_dependency, compute_request, device_request,
    filesystem_request, network_request, service, service_dependency, service_request,
};
use crate::component_manifest_canonical::CanonicalManifestV3;
use crate::component_manifest_lifecycle_model::component_revision_v1;
use crate::component_manifest_parse::parse_manifest_document_default;
use crate::component_manifest_policy_model::project_validated_component_request_v1;
use crate::component_manifest_types::{
    Architecture, ComputeAccess, DeviceAccess, DeviceClass, ExecutionBackend, FilesystemAccess,
    FilesystemScope, LinuxGuestExecutable, MilliCores, NativeSymbol, NetworkOperation,
    NetworkProtocol, NetworkScope, OptionalLimit, SourceEntrypoint,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RevisionDimension {
    ComponentId,
    ComponentVersion,
    Prerelease,
    Display,
    Architecture,
    ExecutionBackendEntrypoint,
    Memory,
    Cpu,
    Storage,
    ProvidedService,
    RequiredService,
    RequiredComponent,
    FilesystemCapability,
    NetworkCapability,
    DeviceCapability,
    ServiceCapability,
    ComputeCapability,
    CapabilityQualifier,
    SourceOrder,
    SourceSpelling,
}

struct RevisionPair {
    name: &'static str,
    dimension: RevisionDimension,
    left: CanonicalManifestV3,
    right: CanonicalManifestV3,
    expected_equal: bool,
}

fn diff_count(left: &CanonicalManifestV3, right: &CanonicalManifestV3) -> u8 {
    let mut count = 0;
    if left.manifest_version() != right.manifest_version() {
        count += 1;
    }
    if left.component_id() != right.component_id() {
        count += 1;
    }
    if left.component_version() != right.component_version() {
        count += 1;
    }
    if left.display_name() != right.display_name() {
        count += 1;
    }
    if left.architecture() != right.architecture() {
        count += 1;
    }
    if left.execution_backend() != right.execution_backend()
        || left.entrypoint() != right.entrypoint()
    {
        count += 1;
    }
    if left.resource_limits() != right.resource_limits() {
        count += 1;
    }
    if left.service_dependencies() != right.service_dependencies() {
        count += 1;
    }
    if left.capability_requests() != right.capability_requests() {
        count += 1;
    }
    count
}

fn pair(
    name: &'static str,
    dimension: RevisionDimension,
    left: CanonicalManifestV3,
    right: CanonicalManifestV3,
    expected_equal: bool,
) -> RevisionPair {
    RevisionPair {
        name,
        dimension,
        left,
        right,
        expected_equal,
    }
}

fn cases() -> Vec<RevisionPair> {
    let mut out = Vec::new();
    let mut p = base_parts();
    p.id = "org.example.cm6a.id-left";
    let left = canonical(p);
    let mut p = base_parts();
    p.id = "org.example.cm6a.id-right";
    let right = canonical(p);
    out.push(pair(
        "component-id-alpha",
        RevisionDimension::ComponentId,
        left,
        right,
        false,
    ));
    let mut p = base_parts();
    p.id = "org.example.cm6a.id-third";
    let left = canonical(p);
    let mut p = base_parts();
    p.id = "org.example.cm6a.id-fourth";
    let right = canonical(p);
    out.push(pair(
        "component-id-beta",
        RevisionDimension::ComponentId,
        left,
        right,
        false,
    ));

    let mut p = base_parts();
    p.version = (1, 0, 0, None);
    let left = canonical(p);
    let mut p = base_parts();
    p.version = (2, 0, 0, None);
    let right = canonical(p);
    out.push(pair(
        "version-major",
        RevisionDimension::ComponentVersion,
        left,
        right,
        false,
    ));
    let mut p = base_parts();
    p.version = (1, 1, 0, None);
    let left = canonical(p);
    let mut p = base_parts();
    p.version = (1, 2, 0, None);
    let right = canonical(p);
    out.push(pair(
        "version-minor",
        RevisionDimension::ComponentVersion,
        left,
        right,
        false,
    ));
    let mut p = base_parts();
    p.version = (1, 0, 1, None);
    let left = canonical(p);
    let mut p = base_parts();
    p.version = (1, 0, 2, None);
    let right = canonical(p);
    out.push(pair(
        "version-patch",
        RevisionDimension::ComponentVersion,
        left,
        right,
        false,
    ));
    let mut p = base_parts();
    p.version = (1, 0, 0, Some("alpha"));
    let left = canonical(p);
    let mut p = base_parts();
    p.version = (1, 0, 0, Some("beta"));
    let right = canonical(p);
    out.push(pair(
        "version-prerelease",
        RevisionDimension::Prerelease,
        left,
        right,
        false,
    ));

    let mut p = base_parts();
    p.display = None;
    let left = canonical(p);
    let mut p = base_parts();
    p.display = Some("CM6A");
    let right = canonical(p);
    out.push(pair(
        "display-presence",
        RevisionDimension::Display,
        left,
        right,
        false,
    ));
    let mut p = base_parts();
    p.display = Some("Alpha");
    let left = canonical(p);
    let mut p = base_parts();
    p.display = Some("Beta");
    let right = canonical(p);
    out.push(pair(
        "display-value",
        RevisionDimension::Display,
        left,
        right,
        false,
    ));
    let mut p = base_parts();
    p.architecture = Architecture::X86_64;
    let left = canonical(p);
    let mut p = base_parts();
    p.architecture = Architecture::Aarch64;
    let right = canonical(p);
    out.push(pair(
        "architecture",
        RevisionDimension::Architecture,
        left,
        right,
        false,
    ));
    let mut p = base_parts();
    p.backend = ExecutionBackend::Native;
    p.entrypoint = SourceEntrypoint::Native(NativeSymbol::new("left").unwrap());
    let left = canonical(p);
    let mut p = base_parts();
    p.backend = ExecutionBackend::LinuxGuest;
    p.entrypoint = SourceEntrypoint::Linux(LinuxGuestExecutable::new("/usr/bin/right").unwrap());
    let right = canonical(p);
    out.push(pair(
        "backend-and-entrypoint",
        RevisionDimension::ExecutionBackendEntrypoint,
        left,
        right,
        false,
    ));
    let mut p = base_parts();
    p.entrypoint = SourceEntrypoint::Native(NativeSymbol::new("left_symbol").unwrap());
    let left = canonical(p);
    let mut p = base_parts();
    p.entrypoint = SourceEntrypoint::Native(NativeSymbol::new("right_symbol").unwrap());
    let right = canonical(p);
    out.push(pair(
        "entrypoint-target",
        RevisionDimension::ExecutionBackendEntrypoint,
        left,
        right,
        false,
    ));

    let mut p = base_parts();
    p.memory = OptionalLimit::Unspecified;
    let left = canonical(p);
    let mut p = base_parts();
    p.memory = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(1).unwrap());
    let right = canonical(p);
    out.push(pair(
        "memory-presence",
        RevisionDimension::Memory,
        left,
        right,
        false,
    ));
    let mut p = base_parts();
    p.memory = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(2).unwrap());
    let left = canonical(p);
    let mut p = base_parts();
    p.memory = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(3).unwrap());
    let right = canonical(p);
    out.push(pair(
        "memory-value",
        RevisionDimension::Memory,
        left,
        right,
        false,
    ));
    let mut p = base_parts();
    p.cpu = OptionalLimit::Unspecified;
    let left = canonical(p);
    let mut p = base_parts();
    p.cpu = OptionalLimit::Limited(MilliCores::new(100).unwrap());
    let right = canonical(p);
    out.push(pair(
        "cpu-presence",
        RevisionDimension::Cpu,
        left,
        right,
        false,
    ));
    let mut p = base_parts();
    p.cpu = OptionalLimit::Limited(MilliCores::new(100).unwrap());
    let left = canonical(p);
    let mut p = base_parts();
    p.cpu = OptionalLimit::Limited(MilliCores::new(200).unwrap());
    let right = canonical(p);
    out.push(pair(
        "cpu-value",
        RevisionDimension::Cpu,
        left,
        right,
        false,
    ));
    let mut p = base_parts();
    p.storage = OptionalLimit::Unspecified;
    let left = canonical(p);
    let mut p = base_parts();
    p.storage = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(4).unwrap());
    let right = canonical(p);
    out.push(pair(
        "storage-presence",
        RevisionDimension::Storage,
        left,
        right,
        false,
    ));
    let mut p = base_parts();
    p.storage = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(4).unwrap());
    let left = canonical(p);
    let mut p = base_parts();
    p.storage = OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(5).unwrap());
    let right = canonical(p);
    out.push(pair(
        "storage-value",
        RevisionDimension::Storage,
        left,
        right,
        false,
    ));

    let provided_left = [service("org.example.provided.a")];
    let provided_right = [service("org.example.provided.b")];
    let mut p = base_parts();
    p.provided = &provided_left;
    let left = canonical(p);
    let mut p = base_parts();
    p.provided = &provided_right;
    let right = canonical(p);
    out.push(pair(
        "provided-service",
        RevisionDimension::ProvidedService,
        left,
        right,
        false,
    ));
    let mut p = base_parts();
    p.provided = &provided_left;
    let left = canonical(p);
    let provided_two = [provided_left[0], service("org.example.provided.c")];
    let mut p = base_parts();
    p.provided = &provided_two;
    let right = canonical(p);
    out.push(pair(
        "provided-service-count",
        RevisionDimension::ProvidedService,
        left,
        right,
        false,
    ));
    let required_service_left = [service_dependency("org.example.required.a")];
    let required_service_right = [service_dependency("org.example.required.b")];
    let mut p = base_parts();
    p.required = &required_service_left;
    let left = canonical(p);
    let mut p = base_parts();
    p.required = &required_service_right;
    let right = canonical(p);
    out.push(pair(
        "required-service",
        RevisionDimension::RequiredService,
        left,
        right,
        false,
    ));
    let required_kind_left = [service_dependency("org.example.required.kind")];
    let required_kind_right = [component_dependency("org.example.required.kind")];
    let mut p = base_parts();
    p.required = &required_kind_left;
    let left = canonical(p);
    let mut p = base_parts();
    p.required = &required_kind_right;
    let right = canonical(p);
    out.push(pair(
        "required-dependency-kind",
        RevisionDimension::RequiredService,
        left,
        right,
        false,
    ));
    let required_component_left = [component_dependency("org.example.required.left")];
    let required_component_right = [component_dependency("org.example.required.right")];
    let mut p = base_parts();
    p.required = &required_component_left;
    let left = canonical(p);
    let mut p = base_parts();
    p.required = &required_component_right;
    let right = canonical(p);
    out.push(pair(
        "required-component",
        RevisionDimension::RequiredComponent,
        left,
        right,
        false,
    ));

    let fs_left = [filesystem_request(
        FilesystemScope::ComponentData,
        FilesystemAccess::ReadOnly,
    )];
    let fs_right = [filesystem_request(
        FilesystemScope::Temporary,
        FilesystemAccess::ReadOnly,
    )];
    let mut p = base_parts();
    p.capabilities = &fs_left;
    let left = canonical(p);
    let mut p = base_parts();
    p.capabilities = &fs_right;
    let right = canonical(p);
    out.push(pair(
        "filesystem-scope",
        RevisionDimension::FilesystemCapability,
        left,
        right,
        false,
    ));
    let fs_left = [filesystem_request(
        FilesystemScope::ComponentData,
        FilesystemAccess::ReadOnly,
    )];
    let fs_right = [filesystem_request(
        FilesystemScope::ComponentData,
        FilesystemAccess::ReadWrite,
    )];
    let mut p = base_parts();
    p.capabilities = &fs_left;
    let left = canonical(p);
    let mut p = base_parts();
    p.capabilities = &fs_right;
    let right = canonical(p);
    out.push(pair(
        "filesystem-access",
        RevisionDimension::FilesystemCapability,
        left,
        right,
        false,
    ));
    let net_left = [network_request(
        NetworkScope::Loopback,
        NetworkProtocol::Tcp,
        NetworkOperation::Connect,
    )];
    let net_right = [network_request(
        NetworkScope::Internet,
        NetworkProtocol::Tcp,
        NetworkOperation::Connect,
    )];
    let mut p = base_parts();
    p.capabilities = &net_left;
    let left = canonical(p);
    let mut p = base_parts();
    p.capabilities = &net_right;
    let right = canonical(p);
    out.push(pair(
        "network-scope",
        RevisionDimension::NetworkCapability,
        left,
        right,
        false,
    ));
    let net_left = [network_request(
        NetworkScope::Internet,
        NetworkProtocol::Tcp,
        NetworkOperation::Connect,
    )];
    let net_right = [network_request(
        NetworkScope::Internet,
        NetworkProtocol::Udp,
        NetworkOperation::Connect,
    )];
    let mut p = base_parts();
    p.capabilities = &net_left;
    let left = canonical(p);
    let mut p = base_parts();
    p.capabilities = &net_right;
    let right = canonical(p);
    out.push(pair(
        "network-protocol",
        RevisionDimension::NetworkCapability,
        left,
        right,
        false,
    ));
    let net_left = [network_request(
        NetworkScope::Internet,
        NetworkProtocol::Tcp,
        NetworkOperation::Connect,
    )];
    let net_right = [network_request(
        NetworkScope::Internet,
        NetworkProtocol::Tcp,
        NetworkOperation::Listen,
    )];
    let mut p = base_parts();
    p.capabilities = &net_left;
    let left = canonical(p);
    let mut p = base_parts();
    p.capabilities = &net_right;
    let right = canonical(p);
    out.push(pair(
        "network-operation",
        RevisionDimension::NetworkCapability,
        left,
        right,
        false,
    ));
    let dev_left = [device_request(DeviceClass::Display, DeviceAccess::Shared)];
    let dev_right = [device_request(DeviceClass::Camera, DeviceAccess::Shared)];
    let mut p = base_parts();
    p.capabilities = &dev_left;
    let left = canonical(p);
    let mut p = base_parts();
    p.capabilities = &dev_right;
    let right = canonical(p);
    out.push(pair(
        "device-class",
        RevisionDimension::DeviceCapability,
        left,
        right,
        false,
    ));
    let dev_left = [device_request(DeviceClass::Display, DeviceAccess::Shared)];
    let dev_right = [device_request(
        DeviceClass::Display,
        DeviceAccess::Exclusive,
    )];
    let mut p = base_parts();
    p.capabilities = &dev_left;
    let left = canonical(p);
    let mut p = base_parts();
    p.capabilities = &dev_right;
    let right = canonical(p);
    out.push(pair(
        "device-access",
        RevisionDimension::DeviceCapability,
        left,
        right,
        false,
    ));
    let service_id = service("org.example.capability.service");
    let required = [service_dependency("org.example.capability.service")];
    let service_left = [service_request(
        service_id,
        crate::component_manifest_types::ServiceOperation::Invoke,
    )];
    let service_right = [service_request(
        service_id,
        crate::component_manifest_types::ServiceOperation::Subscribe,
    )];
    let mut p = base_parts();
    p.required = &required;
    p.capabilities = &service_left;
    let left = canonical(p);
    let mut p = base_parts();
    p.required = &required;
    p.capabilities = &service_right;
    let right = canonical(p);
    out.push(pair(
        "service-capability-operation",
        RevisionDimension::ServiceCapability,
        left,
        right,
        false,
    ));
    let compute_left = [compute_request(
        crate::component_manifest_types::AcceleratorClass::Gpu,
        ComputeAccess::Shared,
    )];
    let compute_right = [compute_request(
        crate::component_manifest_types::AcceleratorClass::Npu,
        ComputeAccess::Shared,
    )];
    let mut p = base_parts();
    p.capabilities = &compute_left;
    let left = canonical(p);
    let mut p = base_parts();
    p.capabilities = &compute_right;
    let right = canonical(p);
    out.push(pair(
        "compute-class",
        RevisionDimension::ComputeCapability,
        left,
        right,
        false,
    ));
    let compute_left = [compute_request(
        crate::component_manifest_types::AcceleratorClass::Gpu,
        ComputeAccess::Shared,
    )];
    let compute_right = [compute_request(
        crate::component_manifest_types::AcceleratorClass::Gpu,
        ComputeAccess::Exclusive,
    )];
    let mut p = base_parts();
    p.capabilities = &compute_left;
    let left = canonical(p);
    let mut p = base_parts();
    p.capabilities = &compute_right;
    let right = canonical(p);
    out.push(pair(
        "compute-access",
        RevisionDimension::ComputeCapability,
        left,
        right,
        false,
    ));
    let p = base_parts();
    let left = canonical(p);
    let mut p = base_parts();
    p.capabilities = &fs_left;
    let right = canonical(p);
    out.push(pair(
        "capability-count",
        RevisionDimension::CapabilityQualifier,
        left,
        right,
        false,
    ));

    let mut p = base_parts();
    p.architecture = Architecture::ArchitectureIndependent;
    let left = canonical(p);
    let mut p = base_parts();
    p.architecture = Architecture::X86_64;
    let right = canonical(p);
    out.push(pair(
        "architecture-independent",
        RevisionDimension::Architecture,
        left,
        right,
        false,
    ));
    let mut p = base_parts();
    p.display = Some("Café");
    let left = canonical(p);
    let mut p = base_parts();
    p.display = Some("Cafe");
    let right = canonical(p);
    out.push(pair(
        "display-unicode-value",
        RevisionDimension::Display,
        left,
        right,
        false,
    ));
    let required_component_one = [component_dependency("org.example.required.count")];
    let p = base_parts();
    let left = canonical(p);
    let mut p = base_parts();
    p.required = &required_component_one;
    let right = canonical(p);
    out.push(pair(
        "required-component-count",
        RevisionDimension::RequiredComponent,
        left,
        right,
        false,
    ));
    let fs_left_cache = [filesystem_request(
        FilesystemScope::ComponentCache,
        FilesystemAccess::ReadOnly,
    )];
    let mut p = base_parts();
    p.capabilities = &fs_left_cache;
    let left = canonical(p);
    let mut p = base_parts();
    p.capabilities = &fs_left;
    let right = canonical(p);
    out.push(pair(
        "filesystem-cache-scope",
        RevisionDimension::FilesystemCapability,
        left,
        right,
        false,
    ));
    let compute_dsp = [compute_request(
        crate::component_manifest_types::AcceleratorClass::Dsp,
        ComputeAccess::Shared,
    )];
    let mut p = base_parts();
    p.capabilities = &compute_dsp;
    let left = canonical(p);
    let mut p = base_parts();
    p.capabilities = &compute_left;
    let right = canonical(p);
    out.push(pair(
        "compute-dsp-class",
        RevisionDimension::ComputeCapability,
        left,
        right,
        false,
    ));

    let provided_a = [
        service("org.example.order.a"),
        service("org.example.order.b"),
    ];
    let provided_b = [provided_a[1], provided_a[0]];
    let required_a = [
        service_dependency("org.example.order.required.a"),
        service_dependency("org.example.order.required.b"),
    ];
    let required_b = [required_a[1], required_a[0]];
    let caps_a = [
        fs_left[0],
        network_request(
            NetworkScope::Internet,
            NetworkProtocol::Tcp,
            NetworkOperation::Connect,
        ),
    ];
    let caps_b = [caps_a[1], caps_a[0]];
    let mut p = base_parts();
    p.provided = &provided_a;
    p.required = &required_a;
    p.capabilities = &caps_a;
    let left = canonical(p);
    let mut p = base_parts();
    p.provided = &provided_b;
    p.required = &required_b;
    p.capabilities = &caps_b;
    let right = canonical(p);
    out.push(pair(
        "source-order-only",
        RevisionDimension::SourceOrder,
        left,
        right,
        true,
    ));

    let source_a = b"manifest_version = \"3.0\"\ncomponent_id = \"org.example.spelling\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\ncapability_requests = []\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    let source_b = b"manifest_version=\"3.0\"\r\n# presentation only\r\ncomponent_version=\"1.0.0\"\r\nexecution_backend=\"native\"\r\ncomponent_id=\"org.example.spelling\"\r\narchitecture=\"x86_64\"\r\ncapability_requests=[]\r\n[entrypoint]\r\ntarget=\"main\"\r\nkind=\"native_symbol\"\r\n";
    let parsed_a = parse_manifest_document_default(source_a)
        .unwrap()
        .into_v3()
        .unwrap();
    let parsed_b = parse_manifest_document_default(source_b)
        .unwrap()
        .into_v3()
        .unwrap();
    let left = crate::component_manifest_canonical::canonicalize_v3(
        &crate::component_manifest_validate::validate_manifest_v3(&parsed_a).unwrap(),
    );
    let right = crate::component_manifest_canonical::canonicalize_v3(
        &crate::component_manifest_validate::validate_manifest_v3(&parsed_b).unwrap(),
    );
    out.push(pair(
        "source-spelling-only",
        RevisionDimension::SourceSpelling,
        left,
        right,
        true,
    ));
    out
}

#[test]
fn forty_named_exact_one_dimension_pairs_have_factual_revision_results() {
    std::thread::Builder::new()
        .name("cm6a-r1-revision-identity".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(revision_identity_campaign)
        .expect("spawn revision identity campaign")
        .join()
        .expect("revision identity campaign must not panic");
}

fn revision_identity_campaign() {
    let pairs = cases();
    assert_eq!(pairs.len(), 40);
    let mut names = std::collections::BTreeSet::new();
    let mut equal = 0;
    let mut different = 0;
    for pair in pairs {
        assert!(names.insert(pair.name));
        let left_revision = component_revision_v1(&pair.left);
        let right_revision = component_revision_v1(&pair.right);
        if pair.expected_equal {
            equal += 1;
            assert_eq!(pair.left, pair.right, "{} {:?}", pair.name, pair.dimension);
            assert_eq!(left_revision, right_revision, "{}", pair.name);
        } else {
            different += 1;
            assert_eq!(diff_count(&pair.left, &pair.right), 1, "{}", pair.name);
            assert_ne!(pair.left, pair.right, "{}", pair.name);
            assert_ne!(left_revision, right_revision, "{}", pair.name);
            assert_ne!(
                left_revision.fingerprint(),
                right_revision.fingerprint(),
                "{}",
                pair.name
            );
        }
    }
    assert_eq!(names.len(), 40);
    assert_eq!((equal, different), (2, 38));
    eprintln!("CM6A_R1_REVISION named_cases=40 unique_pairs=40 equal_pairs=2 different_pairs=38");
}

#[test]
fn real_policy_projection_equality_does_not_imply_revision_equality() {
    let mut left = base_parts();
    left.display = None;
    let mut right = base_parts();
    right.display = Some("presentation-only");
    let source_left = common::source(left);
    let source_right = common::source(right);
    let validated_left = crate::component_manifest_validate::validate_manifest_v3(&source_left).unwrap();
    let validated_right = crate::component_manifest_validate::validate_manifest_v3(&source_right).unwrap();
    assert_eq!(
        project_validated_component_request_v1(&validated_left),
        project_validated_component_request_v1(&validated_right)
    );
    let left_canonical = crate::component_manifest_canonical::canonicalize_v3(&validated_left);
    let right_canonical = crate::component_manifest_canonical::canonicalize_v3(&validated_right);
    assert_ne!(
        component_revision_v1(&left_canonical),
        component_revision_v1(&right_canonical)
    );
}
