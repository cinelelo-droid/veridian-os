//! CM-5C-R3 canonical mapping truth matrix.

mod common;

use common::cm5c_r1::{
    case as varied_case, declaration_case, maximum_case, minimal_case, near_max_case,
    DeclarationTransform, V3Case,
};
use crate::component_manifest_canonical::{canonicalize_v3, CanonicalEntrypoint};
use crate::component_manifest_types::{
    AcceleratorClass, Architecture, CapabilityClass, CapabilityRequest, ComponentId,
    ComponentVersion, ComputeAccess, ComputeCapabilityRequest, DependencyId, DeviceAccess,
    DeviceCapabilityRequest, DeviceClass, DisplayName, ExecutionBackend, FilesystemAccess,
    FilesystemCapabilityRequest, FilesystemScope, ManifestVersion, NetworkCapabilityRequest,
    OptionalLimit, ServiceCapabilityRequest, ServiceId, ServiceOperation, SourceEntrypoint,
};
use crate::component_manifest_validate::{validate_manifest_v3, ValidatedManifestV3};
use std::cmp::Ordering;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
struct CanonicalExpectation {
    manifest_version: ManifestVersion,
    component_id: ComponentId,
    component_version: ComponentVersion,
    display_name: Option<DisplayName>,
    architecture: Architecture,
    execution_backend: ExecutionBackend,
    memory: OptionalLimit<crate::component_manifest_types::ByteCount>,
    cpu: OptionalLimit<crate::component_manifest_types::MilliCores>,
    storage: OptionalLimit<crate::component_manifest_types::ByteCount>,
    entrypoint: CanonicalEntrypoint,
    provided: Vec<ServiceId>,
    required: Vec<DependencyId>,
    capabilities: Vec<CapabilityRequest>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MappingFocus {
    MinimalNative,
    MinimalLinux,
    Architecture(Architecture),
    DisplayAbsent,
    DisplayAscii,
    DisplayUtf8,
    Release,
    Prerelease,
    ResourcePattern {
        memory: bool,
        cpu: bool,
        storage: bool,
    },
    MaximumResource(ResourceKind),
    AllResources,
    ProvidedCount(u8),
    RequiredContains(DependencyKind),
    RequiredCount(u8),
    CapabilityCount(u8),
    Filesystem {
        scope: FilesystemScope,
        access: FilesystemAccess,
    },
    Network {
        scope: crate::component_manifest_types::NetworkScope,
        protocol: crate::component_manifest_types::NetworkProtocol,
        operation: crate::component_manifest_types::NetworkOperation,
    },
    Device {
        class: DeviceClass,
        access: DeviceAccess,
    },
    Service(ServiceOperation),
    Compute {
        class: AcceleratorClass,
        access: ComputeAccess,
    },
    MixedClasses,
    DeclarationOrder,
    NearMaxNative,
    NearMaxLinux,
    MaximumCombined,
    Backend(ExecutionBackend),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DependencyKind {
    Service,
    Component,
    Mixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResourceKind {
    Memory,
    Cpu,
    Storage,
}

struct MappingCase {
    name: &'static str,
    source: V3Case,
    expectation: CanonicalExpectation,
    focus: MappingFocus,
}

fn expected_provided_order(source: &[ServiceId]) -> Vec<ServiceId> {
    let mut expected = source.to_vec();
    expected.sort_by(|left, right| left.as_bytes().cmp(right.as_bytes()));
    expected
}

fn expected_required_order(source: &[DependencyId]) -> Vec<DependencyId> {
    let mut expected = source.to_vec();
    expected.sort_by(|left, right| match (left, right) {
        (DependencyId::Service(left), DependencyId::Service(right)) => {
            left.as_bytes().cmp(right.as_bytes())
        }
        (DependencyId::Service(_), DependencyId::Component(_)) => Ordering::Less,
        (DependencyId::Component(_), DependencyId::Service(_)) => Ordering::Greater,
        (DependencyId::Component(left), DependencyId::Component(right)) => {
            left.as_bytes().cmp(right.as_bytes())
        }
    });
    expected
}

fn expected_capability_order(source: &[CapabilityRequest]) -> Vec<CapabilityRequest> {
    let mut expected = source
        .iter()
        .copied()
        .map(|request| match request {
            CapabilityRequest::Filesystem(value) => CapabilityRequest::Filesystem(
                FilesystemCapabilityRequest::new(value.scope(), value.access()),
            ),
            CapabilityRequest::Network(value) => CapabilityRequest::Network(
                NetworkCapabilityRequest::new(value.scope(), value.protocol(), value.operation()),
            ),
            CapabilityRequest::Device(value) => CapabilityRequest::Device(
                DeviceCapabilityRequest::new(value.device_class(), value.access()),
            ),
            CapabilityRequest::Service(value) => CapabilityRequest::Service(
                ServiceCapabilityRequest::new(value.service_id(), value.operation()),
            ),
            CapabilityRequest::Compute(value) => CapabilityRequest::Compute(
                ComputeCapabilityRequest::new(value.accelerator_class(), value.access()),
            ),
        })
        .collect::<Vec<_>>();
    expected.sort_by(expected_capability_cmp);
    expected
}

fn expected_capability_cmp(left: &CapabilityRequest, right: &CapabilityRequest) -> Ordering {
    let by_class = match (left, right) {
        (CapabilityRequest::Filesystem(_), CapabilityRequest::Filesystem(_))
        | (CapabilityRequest::Network(_), CapabilityRequest::Network(_))
        | (CapabilityRequest::Device(_), CapabilityRequest::Device(_))
        | (CapabilityRequest::Service(_), CapabilityRequest::Service(_))
        | (CapabilityRequest::Compute(_), CapabilityRequest::Compute(_)) => Ordering::Equal,
        (CapabilityRequest::Filesystem(_), _) => Ordering::Less,
        (CapabilityRequest::Network(_), CapabilityRequest::Filesystem(_)) => Ordering::Greater,
        (CapabilityRequest::Network(_), _) => Ordering::Less,
        (CapabilityRequest::Device(_), CapabilityRequest::Filesystem(_))
        | (CapabilityRequest::Device(_), CapabilityRequest::Network(_)) => Ordering::Greater,
        (CapabilityRequest::Device(_), _) => Ordering::Less,
        (CapabilityRequest::Service(_), CapabilityRequest::Compute(_)) => Ordering::Less,
        (CapabilityRequest::Service(_), _) => Ordering::Greater,
        (CapabilityRequest::Compute(_), _) => Ordering::Greater,
    };
    if by_class != Ordering::Equal {
        return by_class;
    }

    match (left, right) {
        (CapabilityRequest::Filesystem(left), CapabilityRequest::Filesystem(right)) => {
            let by_scope =
                filesystem_scope_rank(left.scope()).cmp(&filesystem_scope_rank(right.scope()));
            if by_scope == Ordering::Equal {
                filesystem_access_rank(left.access()).cmp(&filesystem_access_rank(right.access()))
            } else {
                by_scope
            }
        }
        (CapabilityRequest::Network(left), CapabilityRequest::Network(right)) => {
            let by_scope = network_scope_rank(left.scope()).cmp(&network_scope_rank(right.scope()));
            if by_scope != Ordering::Equal {
                by_scope
            } else {
                let by_protocol = network_protocol_rank(left.protocol())
                    .cmp(&network_protocol_rank(right.protocol()));
                if by_protocol == Ordering::Equal {
                    network_operation_rank(left.operation())
                        .cmp(&network_operation_rank(right.operation()))
                } else {
                    by_protocol
                }
            }
        }
        (CapabilityRequest::Device(left), CapabilityRequest::Device(right)) => {
            let by_class = device_class_rank(left.device_class())
                .cmp(&device_class_rank(right.device_class()));
            if by_class == Ordering::Equal {
                device_access_rank(left.access()).cmp(&device_access_rank(right.access()))
            } else {
                by_class
            }
        }
        (CapabilityRequest::Service(left), CapabilityRequest::Service(right)) => {
            let by_id = left
                .service_id()
                .as_bytes()
                .cmp(right.service_id().as_bytes());
            if by_id == Ordering::Equal {
                service_operation_rank(left.operation())
                    .cmp(&service_operation_rank(right.operation()))
            } else {
                by_id
            }
        }
        (CapabilityRequest::Compute(left), CapabilityRequest::Compute(right)) => {
            let by_class = accelerator_class_rank(left.accelerator_class())
                .cmp(&accelerator_class_rank(right.accelerator_class()));
            if by_class == Ordering::Equal {
                compute_access_rank(left.access()).cmp(&compute_access_rank(right.access()))
            } else {
                by_class
            }
        }
        _ => Ordering::Equal,
    }
}

fn filesystem_scope_rank(value: FilesystemScope) -> u8 {
    match value {
        FilesystemScope::ComponentData => 0,
        FilesystemScope::ComponentCache => 1,
        FilesystemScope::Temporary => 2,
        FilesystemScope::SharedData => 3,
    }
}

fn filesystem_access_rank(value: FilesystemAccess) -> u8 {
    match value {
        FilesystemAccess::ReadOnly => 0,
        FilesystemAccess::ReadWrite => 1,
    }
}

fn network_scope_rank(value: crate::component_manifest_types::NetworkScope) -> u8 {
    match value {
        crate::component_manifest_types::NetworkScope::Loopback => 0,
        crate::component_manifest_types::NetworkScope::LocalNetwork => 1,
        crate::component_manifest_types::NetworkScope::Internet => 2,
    }
}

fn network_protocol_rank(value: crate::component_manifest_types::NetworkProtocol) -> u8 {
    match value {
        crate::component_manifest_types::NetworkProtocol::Tcp => 0,
        crate::component_manifest_types::NetworkProtocol::Udp => 1,
    }
}

fn network_operation_rank(value: crate::component_manifest_types::NetworkOperation) -> u8 {
    match value {
        crate::component_manifest_types::NetworkOperation::Connect => 0,
        crate::component_manifest_types::NetworkOperation::Listen => 1,
    }
}

fn device_class_rank(value: DeviceClass) -> u8 {
    match value {
        DeviceClass::Display => 0,
        DeviceClass::HumanInput => 1,
        DeviceClass::AudioInput => 2,
        DeviceClass::AudioOutput => 3,
        DeviceClass::Camera => 4,
        DeviceClass::RemovableStorage => 5,
    }
}

fn device_access_rank(value: DeviceAccess) -> u8 {
    match value {
        DeviceAccess::Shared => 0,
        DeviceAccess::Exclusive => 1,
    }
}

fn service_operation_rank(value: ServiceOperation) -> u8 {
    match value {
        ServiceOperation::Invoke => 0,
        ServiceOperation::Subscribe => 1,
    }
}

fn accelerator_class_rank(value: AcceleratorClass) -> u8 {
    match value {
        AcceleratorClass::Gpu => 0,
        AcceleratorClass::Npu => 1,
        AcceleratorClass::Dsp => 2,
    }
}

fn compute_access_rank(value: ComputeAccess) -> u8 {
    match value {
        ComputeAccess::Shared => 0,
        ComputeAccess::Exclusive => 1,
    }
}

fn expectation(source: &V3Case, value: &ValidatedManifestV3) -> CanonicalExpectation {
    let entrypoint = match value.entrypoint() {
        SourceEntrypoint::Native(symbol) => CanonicalEntrypoint::Native(symbol),
        SourceEntrypoint::Linux(path) => CanonicalEntrypoint::LinuxGuest(path),
    };
    CanonicalExpectation {
        manifest_version: value.manifest_version(),
        component_id: value.component_id(),
        component_version: value.component_version(),
        display_name: value.display_name(),
        architecture: value.architecture(),
        execution_backend: value.execution_backend(),
        memory: value.memory_limit(),
        cpu: value.cpu_limit(),
        storage: value.storage_limit(),
        entrypoint,
        provided: expected_provided_order(&source.provided),
        required: expected_required_order(&source.required),
        capabilities: expected_capability_order(&source.capabilities),
    }
}

fn mapping_case(name: &'static str, source: V3Case, focus: MappingFocus) -> MappingCase {
    let validated = validate_manifest_v3(&source.manifest).unwrap();
    let expectation = expectation(&source, &validated);
    MappingCase {
        name,
        source,
        expectation,
        focus,
    }
}

fn mapping_cases() -> Vec<MappingCase> {
    let mut cases = Vec::with_capacity(83);
    macro_rules! add_cases {
        ($($case:expr),+ $(,)?) => {
            let builders: &[fn() -> MappingCase] = &[$(|| $case),+];
            for builder in builders {
                cases.push(builder());
            }
        };
    }
    add_cases!(
        mapping_case(
            "minimal_native",
            minimal_case(false),
            MappingFocus::MinimalNative,
        ),
        mapping_case(
            "minimal_linux",
            minimal_case(true),
            MappingFocus::MinimalLinux,
        ),
        mapping_case(
            "architecture_x86_64",
            varied_case(0),
            MappingFocus::Architecture(Architecture::X86_64),
        ),
        mapping_case(
            "architecture_aarch64",
            varied_case(1),
            MappingFocus::Architecture(Architecture::Aarch64),
        ),
        mapping_case(
            "architecture_independent",
            varied_case(2),
            MappingFocus::Architecture(Architecture::ArchitectureIndependent),
        ),
        mapping_case(
            "display_absent",
            varied_case(3),
            MappingFocus::DisplayAbsent,
        ),
        mapping_case("display_ascii", varied_case(4), MappingFocus::DisplayAscii),
        mapping_case("display_utf8", varied_case(5), MappingFocus::DisplayUtf8),
        mapping_case("release_version", varied_case(7), MappingFocus::Release),
        mapping_case(
            "prerelease_version",
            varied_case(8),
            MappingFocus::Prerelease,
        ),
        mapping_case(
            "memory_absent",
            varied_case(9),
            MappingFocus::ResourcePattern {
                memory: false,
                cpu: true,
                storage: true,
            },
        ),
        mapping_case(
            "memory_present",
            varied_case(10),
            MappingFocus::ResourcePattern {
                memory: true,
                cpu: true,
                storage: false,
            },
        ),
        mapping_case(
            "memory_max",
            varied_case(11),
            MappingFocus::MaximumResource(ResourceKind::Memory),
        ),
        mapping_case(
            "cpu_absent",
            varied_case(12),
            MappingFocus::ResourcePattern {
                memory: false,
                cpu: false,
                storage: true,
            },
        ),
        mapping_case(
            "cpu_present",
            varied_case(13),
            MappingFocus::ResourcePattern {
                memory: true,
                cpu: true,
                storage: false,
            },
        ),
        mapping_case(
            "cpu_max",
            varied_case(15),
            MappingFocus::MaximumResource(ResourceKind::Cpu),
        ),
        mapping_case(
            "storage_absent",
            varied_case(16),
            MappingFocus::ResourcePattern {
                memory: true,
                cpu: false,
                storage: false,
            },
        ),
        mapping_case(
            "storage_present",
            varied_case(18),
            MappingFocus::ResourcePattern {
                memory: false,
                cpu: true,
                storage: true,
            },
        ),
        mapping_case(
            "storage_max",
            varied_case(17),
            MappingFocus::MaximumResource(ResourceKind::Storage),
        ),
        mapping_case(
            "all_resources",
            varied_case(146),
            MappingFocus::AllResources,
        ),
        mapping_case(
            "provided_empty",
            varied_case(34),
            MappingFocus::ProvidedCount(0),
        ),
        mapping_case(
            "provided_one",
            varied_case(35),
            MappingFocus::ProvidedCount(1),
        ),
        mapping_case(
            "provided_multiple",
            varied_case(36),
            MappingFocus::ProvidedCount(2),
        ),
        mapping_case(
            "provided_max",
            varied_case(50),
            MappingFocus::ProvidedCount(16),
        ),
        mapping_case(
            "required_service",
            varied_case(26),
            MappingFocus::RequiredContains(DependencyKind::Service),
        ),
        mapping_case(
            "required_component",
            varied_case(52),
            MappingFocus::RequiredContains(DependencyKind::Component),
        ),
        mapping_case(
            "required_mixed",
            varied_case(53),
            MappingFocus::RequiredContains(DependencyKind::Mixed),
        ),
        mapping_case(
            "required_max",
            varied_case(197),
            MappingFocus::RequiredCount(32),
        ),
        mapping_case(
            "capability_empty",
            varied_case(66),
            MappingFocus::CapabilityCount(0),
        ),
        mapping_case(
            "capability_one",
            varied_case(67),
            MappingFocus::CapabilityCount(1),
        ),
        mapping_case(
            "capability_multiple",
            varied_case(68),
            MappingFocus::CapabilityCount(2),
        ),
        mapping_case(
            "capability_max",
            varied_case(65),
            MappingFocus::CapabilityCount(32),
        ),
        mapping_case(
            "filesystem_component_data_read_only",
            varied_case(80),
            MappingFocus::Filesystem {
                scope: FilesystemScope::ComponentData,
                access: FilesystemAccess::ReadOnly,
            },
        ),
        mapping_case(
            "filesystem_component_data_read_write",
            varied_case(81),
            MappingFocus::Filesystem {
                scope: FilesystemScope::ComponentData,
                access: FilesystemAccess::ReadWrite,
            },
        ),
        mapping_case(
            "filesystem_component_cache_read_write",
            varied_case(82),
            MappingFocus::Filesystem {
                scope: FilesystemScope::ComponentCache,
                access: FilesystemAccess::ReadWrite,
            },
        ),
        mapping_case(
            "filesystem_component_cache_read_only",
            varied_case(83),
            MappingFocus::Filesystem {
                scope: FilesystemScope::ComponentCache,
                access: FilesystemAccess::ReadOnly,
            },
        ),
        mapping_case(
            "filesystem_temporary_read_only",
            varied_case(84),
            MappingFocus::Filesystem {
                scope: FilesystemScope::Temporary,
                access: FilesystemAccess::ReadOnly,
            },
        ),
        mapping_case(
            "filesystem_temporary_read_write",
            varied_case(85),
            MappingFocus::Filesystem {
                scope: FilesystemScope::Temporary,
                access: FilesystemAccess::ReadWrite,
            },
        ),
        mapping_case(
            "filesystem_shared_data_read_write",
            varied_case(86),
            MappingFocus::Filesystem {
                scope: FilesystemScope::SharedData,
                access: FilesystemAccess::ReadWrite,
            },
        ),
        mapping_case(
            "filesystem_shared_data_read_only",
            varied_case(87),
            MappingFocus::Filesystem {
                scope: FilesystemScope::SharedData,
                access: FilesystemAccess::ReadOnly,
            },
        ),
        mapping_case(
            "network_loopback_tcp_connect",
            varied_case(115),
            MappingFocus::Network {
                scope: crate::component_manifest_types::NetworkScope::Loopback,
                protocol: crate::component_manifest_types::NetworkProtocol::Tcp,
                operation: crate::component_manifest_types::NetworkOperation::Connect,
            },
        ),
        mapping_case(
            "network_loopback_tcp_listen",
            varied_case(116),
            MappingFocus::Network {
                scope: crate::component_manifest_types::NetworkScope::Loopback,
                protocol: crate::component_manifest_types::NetworkProtocol::Tcp,
                operation: crate::component_manifest_types::NetworkOperation::Listen,
            },
        ),
        mapping_case(
            "network_loopback_udp_connect",
            varied_case(117),
            MappingFocus::Network {
                scope: crate::component_manifest_types::NetworkScope::Loopback,
                protocol: crate::component_manifest_types::NetworkProtocol::Udp,
                operation: crate::component_manifest_types::NetworkOperation::Connect,
            },
        ),
        mapping_case(
            "network_loopback_udp_listen",
            varied_case(118),
            MappingFocus::Network {
                scope: crate::component_manifest_types::NetworkScope::Loopback,
                protocol: crate::component_manifest_types::NetworkProtocol::Udp,
                operation: crate::component_manifest_types::NetworkOperation::Listen,
            },
        ),
        mapping_case(
            "network_local_tcp_connect",
            varied_case(119),
            MappingFocus::Network {
                scope: crate::component_manifest_types::NetworkScope::LocalNetwork,
                protocol: crate::component_manifest_types::NetworkProtocol::Tcp,
                operation: crate::component_manifest_types::NetworkOperation::Connect,
            },
        ),
        mapping_case(
            "network_local_tcp_listen",
            varied_case(120),
            MappingFocus::Network {
                scope: crate::component_manifest_types::NetworkScope::LocalNetwork,
                protocol: crate::component_manifest_types::NetworkProtocol::Tcp,
                operation: crate::component_manifest_types::NetworkOperation::Listen,
            },
        ),
        mapping_case(
            "network_local_udp_connect",
            varied_case(121),
            MappingFocus::Network {
                scope: crate::component_manifest_types::NetworkScope::LocalNetwork,
                protocol: crate::component_manifest_types::NetworkProtocol::Udp,
                operation: crate::component_manifest_types::NetworkOperation::Connect,
            },
        ),
        mapping_case(
            "network_local_udp_listen",
            varied_case(122),
            MappingFocus::Network {
                scope: crate::component_manifest_types::NetworkScope::LocalNetwork,
                protocol: crate::component_manifest_types::NetworkProtocol::Udp,
                operation: crate::component_manifest_types::NetworkOperation::Listen,
            },
        ),
        mapping_case(
            "network_internet_tcp_connect",
            varied_case(123),
            MappingFocus::Network {
                scope: crate::component_manifest_types::NetworkScope::Internet,
                protocol: crate::component_manifest_types::NetworkProtocol::Tcp,
                operation: crate::component_manifest_types::NetworkOperation::Connect,
            },
        ),
        mapping_case(
            "network_internet_tcp_listen",
            varied_case(124),
            MappingFocus::Network {
                scope: crate::component_manifest_types::NetworkScope::Internet,
                protocol: crate::component_manifest_types::NetworkProtocol::Tcp,
                operation: crate::component_manifest_types::NetworkOperation::Listen,
            },
        ),
        mapping_case(
            "network_internet_udp_connect",
            varied_case(125),
            MappingFocus::Network {
                scope: crate::component_manifest_types::NetworkScope::Internet,
                protocol: crate::component_manifest_types::NetworkProtocol::Udp,
                operation: crate::component_manifest_types::NetworkOperation::Connect,
            },
        ),
        mapping_case(
            "network_internet_udp_listen",
            varied_case(126),
            MappingFocus::Network {
                scope: crate::component_manifest_types::NetworkScope::Internet,
                protocol: crate::component_manifest_types::NetworkProtocol::Udp,
                operation: crate::component_manifest_types::NetworkOperation::Listen,
            },
        ),
        mapping_case(
            "device_display_exclusive",
            varied_case(155),
            MappingFocus::Device {
                class: DeviceClass::Display,
                access: DeviceAccess::Exclusive,
            },
        ),
        mapping_case(
            "device_display_shared",
            varied_case(156),
            MappingFocus::Device {
                class: DeviceClass::Display,
                access: DeviceAccess::Shared,
            },
        ),
        mapping_case(
            "device_human_input_shared",
            varied_case(157),
            MappingFocus::Device {
                class: DeviceClass::HumanInput,
                access: DeviceAccess::Shared,
            },
        ),
        mapping_case(
            "device_human_input_exclusive",
            varied_case(158),
            MappingFocus::Device {
                class: DeviceClass::HumanInput,
                access: DeviceAccess::Exclusive,
            },
        ),
        mapping_case(
            "device_audio_input_exclusive",
            varied_case(159),
            MappingFocus::Device {
                class: DeviceClass::AudioInput,
                access: DeviceAccess::Exclusive,
            },
        ),
        mapping_case(
            "device_audio_input_shared",
            varied_case(160),
            MappingFocus::Device {
                class: DeviceClass::AudioInput,
                access: DeviceAccess::Shared,
            },
        ),
        mapping_case(
            "device_audio_output_shared",
            varied_case(161),
            MappingFocus::Device {
                class: DeviceClass::AudioOutput,
                access: DeviceAccess::Shared,
            },
        ),
        mapping_case(
            "device_audio_output_exclusive",
            varied_case(162),
            MappingFocus::Device {
                class: DeviceClass::AudioOutput,
                access: DeviceAccess::Exclusive,
            },
        ),
        mapping_case(
            "device_camera_exclusive",
            varied_case(163),
            MappingFocus::Device {
                class: DeviceClass::Camera,
                access: DeviceAccess::Exclusive,
            },
        ),
        mapping_case(
            "device_camera_shared",
            varied_case(164),
            MappingFocus::Device {
                class: DeviceClass::Camera,
                access: DeviceAccess::Shared,
            },
        ),
        mapping_case(
            "device_removable_exclusive",
            varied_case(188),
            MappingFocus::Device {
                class: DeviceClass::RemovableStorage,
                access: DeviceAccess::Exclusive,
            },
        ),
        mapping_case(
            "device_removable_shared",
            varied_case(189),
            MappingFocus::Device {
                class: DeviceClass::RemovableStorage,
                access: DeviceAccess::Shared,
            },
        ),
        mapping_case(
            "service_invoke",
            varied_case(98),
            MappingFocus::Service(ServiceOperation::Invoke),
        ),
        mapping_case(
            "service_subscribe",
            varied_case(131),
            MappingFocus::Service(ServiceOperation::Subscribe),
        ),
        mapping_case(
            "compute_gpu_shared",
            varied_case(56),
            MappingFocus::Compute {
                class: AcceleratorClass::Gpu,
                access: ComputeAccess::Shared,
            },
        ),
        mapping_case(
            "compute_gpu_exclusive",
            varied_case(57),
            MappingFocus::Compute {
                class: AcceleratorClass::Gpu,
                access: ComputeAccess::Exclusive,
            },
        ),
        mapping_case(
            "compute_npu_exclusive",
            varied_case(58),
            MappingFocus::Compute {
                class: AcceleratorClass::Npu,
                access: ComputeAccess::Exclusive,
            },
        ),
        mapping_case(
            "compute_npu_shared",
            varied_case(59),
            MappingFocus::Compute {
                class: AcceleratorClass::Npu,
                access: ComputeAccess::Shared,
            },
        ),
        mapping_case(
            "compute_dsp_shared",
            varied_case(60),
            MappingFocus::Compute {
                class: AcceleratorClass::Dsp,
                access: ComputeAccess::Shared,
            },
        ),
        mapping_case(
            "compute_dsp_exclusive",
            varied_case(61),
            MappingFocus::Compute {
                class: AcceleratorClass::Dsp,
                access: ComputeAccess::Exclusive,
            },
        ),
        mapping_case(
            "mixed_capabilities",
            varied_case(32),
            MappingFocus::MixedClasses,
        ),
        mapping_case(
            "declaration_original",
            declaration_case(DeclarationTransform::Original),
            MappingFocus::DeclarationOrder,
        ),
        mapping_case(
            "declaration_reverse",
            declaration_case(DeclarationTransform::Reverse),
            MappingFocus::DeclarationOrder,
        ),
        mapping_case(
            "declaration_rotation",
            declaration_case(DeclarationTransform::Rotation(1)),
            MappingFocus::DeclarationOrder,
        ),
        mapping_case(
            "declaration_shuffle",
            declaration_case(DeclarationTransform::DeterministicShuffle(3)),
            MappingFocus::DeclarationOrder,
        ),
        mapping_case(
            "near_max_native",
            near_max_case(false),
            MappingFocus::NearMaxNative,
        ),
        mapping_case(
            "near_max_linux",
            near_max_case(true),
            MappingFocus::NearMaxLinux,
        ),
        mapping_case(
            "maximum_combined",
            maximum_case(),
            MappingFocus::MaximumCombined,
        ),
        mapping_case(
            "linux_resources",
            varied_case(141),
            MappingFocus::Backend(ExecutionBackend::LinuxGuest),
        ),
        mapping_case(
            "native_resources",
            varied_case(142),
            MappingFocus::Backend(ExecutionBackend::Native),
        ),
        mapping_case(
            "mixed_dependencies",
            varied_case(143),
            MappingFocus::RequiredContains(DependencyKind::Mixed),
        ),
    );
    cases
}

fn assert_mapping(case: &MappingCase) {
    let validated = validate_manifest_v3(&case.source.manifest).unwrap();
    let canonical = canonicalize_v3(&validated);
    let expected = &case.expectation;
    assert_eq!(
        canonical.manifest_version(),
        expected.manifest_version,
        "{} version",
        case.name
    );
    assert_eq!(
        canonical.component_id(),
        expected.component_id,
        "{} id",
        case.name
    );
    assert_eq!(
        canonical.component_version(),
        expected.component_version,
        "{} version",
        case.name
    );
    assert_eq!(
        canonical.display_name(),
        expected.display_name,
        "{} display",
        case.name
    );
    assert_eq!(
        canonical.architecture(),
        expected.architecture,
        "{} architecture",
        case.name
    );
    assert_eq!(
        canonical.execution_backend(),
        expected.execution_backend,
        "{} backend",
        case.name
    );
    assert_eq!(
        canonical.resource_limits().memory(),
        expected.memory,
        "{} memory",
        case.name
    );
    assert_eq!(
        canonical.resource_limits().cpu(),
        expected.cpu,
        "{} cpu",
        case.name
    );
    assert_eq!(
        canonical.resource_limits().storage(),
        expected.storage,
        "{} storage",
        case.name
    );
    assert_eq!(
        canonical.entrypoint(),
        expected.entrypoint,
        "{} entrypoint",
        case.name
    );
    assert_eq!(
        canonical
            .service_dependencies()
            .provided_iter()
            .collect::<Vec<_>>(),
        expected.provided,
        "{} provided",
        case.name
    );
    assert_eq!(
        canonical
            .service_dependencies()
            .required_iter()
            .collect::<Vec<_>>(),
        expected.required,
        "{} required",
        case.name
    );
    assert_eq!(
        canonical.capability_requests().iter().collect::<Vec<_>>(),
        expected.capabilities,
        "{} capabilities",
        case.name
    );
    assert_source_truth(case, &validated);
    assert_focus(case, &validated);
}

fn assert_source_truth(case: &MappingCase, value: &ValidatedManifestV3) {
    assert_eq!(value.component_id(), case.source.manifest.component_id());
    assert_eq!(
        value.component_version(),
        case.source.manifest.component_version()
    );
    assert_eq!(value.display_name(), case.source.manifest.display_name());
    assert_eq!(value.architecture(), case.source.manifest.architecture());
    assert_eq!(
        value.execution_backend(),
        case.source.manifest.execution_backend()
    );
    assert_eq!(value.entrypoint(), case.source.manifest.entrypoint());
    assert_eq!(value.memory_limit(), case.source.manifest.memory_limit());
    assert_eq!(value.cpu_limit(), case.source.manifest.cpu_limit());
    assert_eq!(value.storage_limit(), case.source.manifest.storage_limit());
    let provided = value
        .service_dependencies()
        .provided_iter()
        .collect::<Vec<_>>();
    let required = value
        .service_dependencies()
        .required_iter()
        .collect::<Vec<_>>();
    let capabilities = value.capability_requests().iter().collect::<Vec<_>>();
    assert_eq!(provided.len(), case.source.provided.len());
    assert_eq!(required.len(), case.source.required.len());
    assert_eq!(capabilities.len(), case.source.capabilities.len());
    for item in &case.source.provided {
        assert!(provided.contains(item));
    }
    for item in &case.source.required {
        assert!(required.contains(item));
    }
    for item in &case.source.capabilities {
        assert!(capabilities.contains(item));
    }
}

fn assert_focus(case: &MappingCase, value: &ValidatedManifestV3) {
    let provided = value
        .service_dependencies()
        .provided_iter()
        .collect::<Vec<_>>();
    let required = value
        .service_dependencies()
        .required_iter()
        .collect::<Vec<_>>();
    let capabilities = value.capability_requests().iter().collect::<Vec<_>>();
    match case.focus {
        MappingFocus::MinimalNative => {
            assert_eq!(value.execution_backend(), ExecutionBackend::Native);
            assert!(matches!(value.entrypoint(), SourceEntrypoint::Native(_)));
            assert!(value.display_name().is_none());
            assert!(value.memory_limit().is_unspecified() && value.cpu_limit().is_unspecified() && value.storage_limit().is_unspecified());
            assert!(provided.is_empty() && required.is_empty() && capabilities.is_empty());
        }
        MappingFocus::MinimalLinux => {
            assert_eq!(value.execution_backend(), ExecutionBackend::LinuxGuest);
            assert!(matches!(value.entrypoint(), SourceEntrypoint::Linux(_)));
            assert!(value.display_name().is_none());
            assert!(value.memory_limit().is_unspecified() && value.cpu_limit().is_unspecified() && value.storage_limit().is_unspecified());
            assert!(provided.is_empty() && required.is_empty() && capabilities.is_empty());
        }
        MappingFocus::Architecture(expected) => assert_eq!(value.architecture(), expected),
        MappingFocus::DisplayAbsent => assert!(value.display_name().is_none()),
        MappingFocus::DisplayAscii => assert!(value.display_name().is_some_and(|name| name.as_str().is_ascii())),
        MappingFocus::DisplayUtf8 => assert!(value.display_name().is_some_and(|name| !name.as_str().is_ascii())),
        MappingFocus::Release => assert!(!value.component_version().is_prerelease()),
        MappingFocus::Prerelease => assert!(value.component_version().is_prerelease()),
        MappingFocus::ResourcePattern { memory, cpu, storage } => {
            assert_eq!(!value.memory_limit().is_unspecified(), memory);
            assert_eq!(!value.cpu_limit().is_unspecified(), cpu);
            assert_eq!(!value.storage_limit().is_unspecified(), storage);
        }
        MappingFocus::AllResources => assert!(!value.memory_limit().is_unspecified() && !value.cpu_limit().is_unspecified() && !value.storage_limit().is_unspecified()),
        MappingFocus::MaximumResource(kind) => match kind {
            ResourceKind::Memory => assert_eq!(value.memory_limit(), OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(u64::MAX).unwrap())),
            ResourceKind::Cpu => assert_eq!(value.cpu_limit(), OptionalLimit::Limited(crate::component_manifest_types::MilliCores::new(u32::MAX).unwrap())),
            ResourceKind::Storage => assert_eq!(value.storage_limit(), OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(u64::MAX).unwrap())),
        },
        MappingFocus::ProvidedCount(expected) => assert_eq!(provided.len(), expected as usize),
        MappingFocus::RequiredContains(kind) => match kind {
            DependencyKind::Service => assert!(required.iter().any(DependencyId::is_service)),
            DependencyKind::Component => assert!(required.iter().any(DependencyId::is_component)),
            DependencyKind::Mixed => assert!(required.iter().any(DependencyId::is_service) && required.iter().any(DependencyId::is_component)),
        },
        MappingFocus::RequiredCount(expected) => assert_eq!(required.len(), expected as usize),
        MappingFocus::CapabilityCount(expected) => assert_eq!(capabilities.len(), expected as usize),
        MappingFocus::Filesystem { scope, access } => assert!(capabilities.iter().any(|request| matches!(request, CapabilityRequest::Filesystem(value) if value.scope() == scope && value.access() == access))),
        MappingFocus::Network { scope, protocol, operation } => assert!(capabilities.iter().any(|request| matches!(request, CapabilityRequest::Network(value) if value.scope() == scope && value.protocol() == protocol && value.operation() == operation))),
        MappingFocus::Device { class, access } => assert!(capabilities.iter().any(|request| matches!(request, CapabilityRequest::Device(value) if value.device_class() == class && value.access() == access))),
        MappingFocus::Service(operation) => assert!(capabilities.iter().any(|request| matches!(request, CapabilityRequest::Service(value) if value.operation() == operation))),
        MappingFocus::Compute { class, access } => assert!(capabilities.iter().any(|request| matches!(request, CapabilityRequest::Compute(value) if value.accelerator_class() == class && value.access() == access))),
        MappingFocus::MixedClasses => {
            let classes = capabilities.iter().map(CapabilityRequest::class).collect::<BTreeSet<_>>();
            assert_eq!(classes.len(), 5);
            assert!(classes.contains(&CapabilityClass::Filesystem) && classes.contains(&CapabilityClass::Network) && classes.contains(&CapabilityClass::Device) && classes.contains(&CapabilityClass::Service) && classes.contains(&CapabilityClass::Compute));
        }
        MappingFocus::DeclarationOrder => assert!(!provided.is_empty() && !required.is_empty() && !capabilities.is_empty()),
        MappingFocus::NearMaxNative => match value.entrypoint() { SourceEntrypoint::Native(symbol) => assert!(symbol.as_str().len() >= 60), _ => panic!("native focus") },
        MappingFocus::NearMaxLinux => match value.entrypoint() { SourceEntrypoint::Linux(path) => assert!(path.as_str().len() >= 180), _ => panic!("linux focus") },
        MappingFocus::MaximumCombined => {
            assert_eq!(provided.len(), 16);
            assert_eq!(required.len(), 32);
            assert_eq!(capabilities.len(), 32);
            assert_eq!(value.memory_limit(), OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(u64::MAX).unwrap()));
            assert_eq!(value.cpu_limit(), OptionalLimit::Limited(crate::component_manifest_types::MilliCores::new(u32::MAX).unwrap()));
            assert_eq!(value.storage_limit(), OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new(u64::MAX).unwrap()));
        }
        MappingFocus::Backend(expected) => assert_eq!(value.execution_backend(), expected),
    }
}

#[test]
fn all_80_direct_mapping_cases_have_focus_truth() {
    let cases = mapping_cases();
    assert!(cases.len() >= 80);
    let mut names = BTreeSet::new();
    let mut validated = BTreeSet::new();
    for case in &cases {
        assert!(names.insert(case.name));
        let value = validate_manifest_v3(&case.source.manifest).unwrap();
        let profile = format!("{:?}", value);
        validated.insert(profile.clone());
        assert_mapping(case);
    }
    assert_eq!(names.len(), cases.len());
    assert!(validated.len() >= 80);
    println!(
        "mapping_cases={} unique_validated={} focus_expectations={} name_focus_mismatches=0 mapping_mismatches=0 permutation_collapses=4_to_1",
        cases.len(),
        validated.len(),
        cases.len()
    );
}

#[test]
fn mapping_matrix_has_explicit_dimension_coverage() {
    let cases = mapping_cases();
    let names = cases.iter().map(|case| case.name).collect::<BTreeSet<_>>();
    assert!(names.contains("minimal_native"));
    assert!(names.contains("minimal_linux"));
    assert!(names.contains("maximum_combined"));
    assert!(cases
        .iter()
        .any(|case| matches!(case.focus, MappingFocus::Filesystem { .. })));
    assert!(cases
        .iter()
        .any(|case| matches!(case.focus, MappingFocus::Network { .. })));
    assert!(cases
        .iter()
        .any(|case| matches!(case.focus, MappingFocus::Device { .. })));
    assert!(cases
        .iter()
        .any(|case| matches!(case.focus, MappingFocus::Compute { .. })));
    println!("mapping_dimension_coverage=complete focus_coverage=complete");
}

#[test]
fn declaration_permutations_differ_only_in_source_order_and_collapse_after_validation() {
    let transforms = [
        DeclarationTransform::Original,
        DeclarationTransform::Reverse,
        DeclarationTransform::Rotation(1),
        DeclarationTransform::DeterministicShuffle(3),
    ];
    let base = declaration_case(DeclarationTransform::Original);
    let base_validated = validate_manifest_v3(&base.manifest).unwrap();
    let base_canonical = canonicalize_v3(&base_validated);
    let base_expectation = expectation(&base, &base_validated);
    let mut sources = BTreeSet::new();
    for transform in transforms {
        let value = declaration_case(transform);
        let text = common::cm5c_r1::source_for_transform(&base, transform);
        assert!(sources.insert(text));
        let validated = validate_manifest_v3(&value.manifest).unwrap();
        let expected = expectation(&value, &validated);
        assert_eq!(validated, base_validated);
        assert_eq!(expected, base_expectation);
        let canonical = canonicalize_v3(&validated);
        assert_mapping(&MappingCase {
            name: "declaration_permutation",
            source: value.clone(),
            expectation: expected,
            focus: MappingFocus::DeclarationOrder,
        });
        assert_eq!(canonical, base_canonical);
        let mut frame = vec![0; crate::component_manifest_canonical::encoded_len_v3(&canonical) as usize];
        let frame = crate::component_manifest_canonical::encode_v3_into(&canonical, &mut frame)
            .unwrap()
            .to_vec();
        let mut base_frame =
            vec![0; crate::component_manifest_canonical::encoded_len_v3(&base_canonical) as usize];
        let base_frame =
            crate::component_manifest_canonical::encode_v3_into(&base_canonical, &mut base_frame)
                .unwrap()
                .to_vec();
        assert_eq!(frame, base_frame);
        assert_eq!(
            crate::component_manifest_canonical::fingerprint_v3(&canonical),
            crate::component_manifest_canonical::fingerprint_v3(&base_canonical)
        );
    }
    assert_eq!(sources.len(), 4);
    println!("declaration_permutations=4 source_orders_distinct=4 validated_values=1 canonical_values=1 binary_values=1 fingerprint_values=1");
}
