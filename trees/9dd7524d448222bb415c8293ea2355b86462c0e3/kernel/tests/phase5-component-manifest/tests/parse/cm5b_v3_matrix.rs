//! CM-5B-R1 V3 matrices: directly linked semantic successes and unique errors.

mod common;

use common::{assert_error_location_consistent, expected_location};
use crate::component_manifest_parse::{
    parse_manifest_document_default, ParseError, ParseErrorDetail, ParseErrorKind, SourceField,
};
use crate::component_manifest_types::{
    AcceleratorClass, Architecture, CapabilityRequest, CapabilityRequestDeclarations, ComponentId,
    ComponentVersion, ComputeAccess, ComputeCapabilityRequest, DependencyId, DeviceAccess,
    DeviceCapabilityRequest, DeviceClass, ExecutionBackend, FilesystemAccess,
    FilesystemCapabilityRequest, FilesystemScope, ManifestVersion, NativeSymbol, OptionalLimit,
    ProvidedServiceDeclarations, RequiredDependencyDeclarations, ServiceCapabilityRequest,
    ServiceDependencyDeclarations, ServiceId, ServiceOperation, SourceEntrypoint, SourceManifestV3,
    SourceManifestV3Parts,
};

fn pool() -> [(&'static str, CapabilityRequest); 32] {
    [
        (
            "filesystem:component-data:read-only",
            CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                FilesystemScope::ComponentData,
                FilesystemAccess::ReadOnly,
            )),
        ),
        (
            "filesystem:component-cache:read-write",
            CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                FilesystemScope::ComponentCache,
                FilesystemAccess::ReadWrite,
            )),
        ),
        (
            "filesystem:temporary:read-only",
            CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                FilesystemScope::Temporary,
                FilesystemAccess::ReadOnly,
            )),
        ),
        (
            "filesystem:shared-data:read-write",
            CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                FilesystemScope::SharedData,
                FilesystemAccess::ReadWrite,
            )),
        ),
        (
            "network:loopback:tcp:connect",
            CapabilityRequest::Network(crate::component_manifest_types::NetworkCapabilityRequest::new(
                crate::component_manifest_types::NetworkScope::Loopback,
                crate::component_manifest_types::NetworkProtocol::Tcp,
                crate::component_manifest_types::NetworkOperation::Connect,
            )),
        ),
        (
            "network:local-network:udp:listen",
            CapabilityRequest::Network(crate::component_manifest_types::NetworkCapabilityRequest::new(
                crate::component_manifest_types::NetworkScope::LocalNetwork,
                crate::component_manifest_types::NetworkProtocol::Udp,
                crate::component_manifest_types::NetworkOperation::Listen,
            )),
        ),
        (
            "network:internet:tcp:listen",
            CapabilityRequest::Network(crate::component_manifest_types::NetworkCapabilityRequest::new(
                crate::component_manifest_types::NetworkScope::Internet,
                crate::component_manifest_types::NetworkProtocol::Tcp,
                crate::component_manifest_types::NetworkOperation::Listen,
            )),
        ),
        (
            "network:loopback:udp:connect",
            CapabilityRequest::Network(crate::component_manifest_types::NetworkCapabilityRequest::new(
                crate::component_manifest_types::NetworkScope::Loopback,
                crate::component_manifest_types::NetworkProtocol::Udp,
                crate::component_manifest_types::NetworkOperation::Connect,
            )),
        ),
        (
            "network:local-network:tcp:connect",
            CapabilityRequest::Network(crate::component_manifest_types::NetworkCapabilityRequest::new(
                crate::component_manifest_types::NetworkScope::LocalNetwork,
                crate::component_manifest_types::NetworkProtocol::Tcp,
                crate::component_manifest_types::NetworkOperation::Connect,
            )),
        ),
        (
            "network:internet:udp:listen",
            CapabilityRequest::Network(crate::component_manifest_types::NetworkCapabilityRequest::new(
                crate::component_manifest_types::NetworkScope::Internet,
                crate::component_manifest_types::NetworkProtocol::Udp,
                crate::component_manifest_types::NetworkOperation::Listen,
            )),
        ),
        (
            "device:display:shared",
            CapabilityRequest::Device(DeviceCapabilityRequest::new(
                DeviceClass::Display,
                DeviceAccess::Shared,
            )),
        ),
        (
            "device:human-input:exclusive",
            CapabilityRequest::Device(DeviceCapabilityRequest::new(
                DeviceClass::HumanInput,
                DeviceAccess::Exclusive,
            )),
        ),
        (
            "device:audio-input:shared",
            CapabilityRequest::Device(DeviceCapabilityRequest::new(
                DeviceClass::AudioInput,
                DeviceAccess::Shared,
            )),
        ),
        (
            "device:audio-output:exclusive",
            CapabilityRequest::Device(DeviceCapabilityRequest::new(
                DeviceClass::AudioOutput,
                DeviceAccess::Exclusive,
            )),
        ),
        (
            "device:camera:shared",
            CapabilityRequest::Device(DeviceCapabilityRequest::new(
                DeviceClass::Camera,
                DeviceAccess::Shared,
            )),
        ),
        (
            "device:removable-storage:exclusive",
            CapabilityRequest::Device(DeviceCapabilityRequest::new(
                DeviceClass::RemovableStorage,
                DeviceAccess::Exclusive,
            )),
        ),
        (
            "compute:gpu:shared",
            CapabilityRequest::Compute(ComputeCapabilityRequest::new(
                AcceleratorClass::Gpu,
                ComputeAccess::Shared,
            )),
        ),
        (
            "compute:npu:exclusive",
            CapabilityRequest::Compute(ComputeCapabilityRequest::new(
                AcceleratorClass::Npu,
                ComputeAccess::Exclusive,
            )),
        ),
        (
            "compute:dsp:shared",
            CapabilityRequest::Compute(ComputeCapabilityRequest::new(
                AcceleratorClass::Dsp,
                ComputeAccess::Shared,
            )),
        ),
        (
            "compute:gpu:exclusive",
            CapabilityRequest::Compute(ComputeCapabilityRequest::new(
                AcceleratorClass::Gpu,
                ComputeAccess::Exclusive,
            )),
        ),
        (
            "filesystem:component-data:read-write",
            CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                FilesystemScope::ComponentData,
                FilesystemAccess::ReadWrite,
            )),
        ),
        (
            "filesystem:component-cache:read-only",
            CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                FilesystemScope::ComponentCache,
                FilesystemAccess::ReadOnly,
            )),
        ),
        (
            "filesystem:temporary:read-write",
            CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                FilesystemScope::Temporary,
                FilesystemAccess::ReadWrite,
            )),
        ),
        (
            "filesystem:shared-data:read-only",
            CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                FilesystemScope::SharedData,
                FilesystemAccess::ReadOnly,
            )),
        ),
        (
            "device:display:exclusive",
            CapabilityRequest::Device(DeviceCapabilityRequest::new(
                DeviceClass::Display,
                DeviceAccess::Exclusive,
            )),
        ),
        (
            "device:camera:exclusive",
            CapabilityRequest::Device(DeviceCapabilityRequest::new(
                DeviceClass::Camera,
                DeviceAccess::Exclusive,
            )),
        ),
        (
            "compute:npu:shared",
            CapabilityRequest::Compute(ComputeCapabilityRequest::new(
                AcceleratorClass::Npu,
                ComputeAccess::Shared,
            )),
        ),
        (
            "compute:dsp:exclusive",
            CapabilityRequest::Compute(ComputeCapabilityRequest::new(
                AcceleratorClass::Dsp,
                ComputeAccess::Exclusive,
            )),
        ),
        (
            "service:org.example.logging:invoke",
            CapabilityRequest::Service(ServiceCapabilityRequest::new(
                ServiceId::new("org.example.logging").unwrap(),
                ServiceOperation::Invoke,
            )),
        ),
        (
            "service:org.example.metrics:subscribe",
            CapabilityRequest::Service(ServiceCapabilityRequest::new(
                ServiceId::new("org.example.metrics").unwrap(),
                ServiceOperation::Subscribe,
            )),
        ),
        (
            "service:org.example.telemetry:invoke",
            CapabilityRequest::Service(ServiceCapabilityRequest::new(
                ServiceId::new("org.example.telemetry").unwrap(),
                ServiceOperation::Invoke,
            )),
        ),
        (
            "service:org.example.events:subscribe",
            CapabilityRequest::Service(ServiceCapabilityRequest::new(
                ServiceId::new("org.example.events").unwrap(),
                ServiceOperation::Subscribe,
            )),
        ),
    ]
}

fn array(items: &[String], style: usize, nl: &str) -> String {
    if items.is_empty() {
        return if style % 2 == 0 {
            "[]".into()
        } else {
            format!("[{nl}]")
        };
    }
    if style % 3 == 0 && items.len() <= 4 {
        return format!("[ {} ]", items.join(", "));
    }
    let mut out = format!("[{nl}");
    if style % 4 == 1 {
        out.push_str(&format!("    # case array comment{nl}"));
    }
    for item in items {
        out.push_str("    ");
        out.push_str(item);
        out.push(',');
        if style % 5 == 2 {
            out.push_str(" # trailing");
        }
        out.push_str(nl);
    }
    out.push(']');
    out
}

fn case_manifest(case: usize) -> (SourceManifestV3, String) {
    let all = pool();
    let count = case % 33;
    let requests: Vec<CapabilityRequest> = (0..count)
        .map(|position| all[(case.wrapping_mul(7) + position.wrapping_mul(11)) % all.len()].1)
        .collect();
    let request_text: Vec<String> = (0..count)
        .map(|position| {
            format!(
                "\"{}\"",
                all[(case.wrapping_mul(7) + position.wrapping_mul(11)) % all.len()].0
            )
        })
        .collect();
    let provided_text: Vec<String> = (0..case % 4)
        .map(|index| format!("\"org.example.provided.case{case}.item{index}\""))
        .collect();
    let required_text: Vec<String> = (0..case % 5)
        .map(|index| {
            if index % 2 == 0 {
                format!("\"service:org.example.required.case{case}.item{index}\"")
            } else {
                format!("\"component:org.example.dependency.case{case}.item{index}\"")
            }
        })
        .collect();
    let provided: Vec<ServiceId> = (0..case % 4)
        .map(|index| {
            ServiceId::new(&format!("org.example.provided.case{case}.item{index}")).unwrap()
        })
        .collect();
    let required: Vec<DependencyId> = (0..case % 5)
        .map(|index| {
            if index % 2 == 0 {
                DependencyId::from_service(
                    ServiceId::new(&format!("org.example.required.case{case}.item{index}"))
                        .unwrap(),
                )
            } else {
                DependencyId::from_component(
                    ComponentId::new(&format!("org.example.dependency.case{case}.item{index}"))
                        .unwrap(),
                )
            }
        })
        .collect();
    let linux = case % 5 == 0;
    let architecture = match case % 3 {
        0 => Architecture::X86_64,
        1 => Architecture::Aarch64,
        _ => Architecture::ArchitectureIndependent,
    };
    let version = ComponentVersion::with_prerelease(
        (case % 17) as u32,
        (case % 29) as u32,
        case as u32,
        (case % 2 == 0).then_some("rc.1"),
    )
    .unwrap();
    let display = (case % 2 == 0)
        .then(|| crate::component_manifest_types::DisplayName::new(&format!("Component {case}")).unwrap());
    let memory = if case % 3 == 0 {
        OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new((case + 1) as u64).unwrap())
    } else {
        OptionalLimit::Unspecified
    };
    let cpu = if case % 3 == 1 {
        OptionalLimit::Limited(
            crate::component_manifest_types::MilliCores::new((case + 1) as u32).unwrap(),
        )
    } else {
        OptionalLimit::Unspecified
    };
    let storage = if case % 3 == 2 {
        OptionalLimit::Limited(
            crate::component_manifest_types::ByteCount::new((case + 1) as u64 * 2).unwrap(),
        )
    } else {
        OptionalLimit::Unspecified
    };
    let entrypoint = if linux {
        SourceEntrypoint::Linux(
            crate::component_manifest_types::LinuxGuestExecutable::new(&format!(
                "/usr/bin/component{case}"
            ))
            .unwrap(),
        )
    } else {
        SourceEntrypoint::Native(NativeSymbol::new(&format!("component_{case}")).unwrap())
    };
    let expected = SourceManifestV3::try_from_parts(SourceManifestV3Parts {
        manifest_version: ManifestVersion::new(3, 0).unwrap(),
        component_id: ComponentId::new(&format!("org.example.component.case{case}")).unwrap(),
        display_name: display,
        component_version: version,
        architecture,
        execution_backend: if linux {
            ExecutionBackend::LinuxGuest
        } else {
            ExecutionBackend::Native
        },
        entrypoint,
        memory_limit: memory,
        cpu_limit: cpu,
        storage_limit: storage,
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&provided).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&required).unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(&requests).unwrap(),
    })
    .unwrap();
    let nl = if case % 2 == 0 { "\n" } else { "\r\n" };
    let mut fields = vec![
        format!("component_id = \"org.example.component.case{case}\""),
        format!(
            "{}",
            display.as_ref().map_or(String::new(), |value| format!(
                "display_name = \"{}\"{nl}",
                value.as_str()
            ))
        ),
        format!(
            "component_version = \"{}.{}.{}{}\"",
            version.major(),
            version.minor(),
            version.patch(),
            if version.is_prerelease() {
                format!("-{}", version.prerelease_str())
            } else {
                String::new()
            }
        ),
        format!("architecture = \"{}\"", architecture.as_str()),
        format!(
            "execution_backend = \"{}\"",
            if linux { "linux_guest" } else { "native" }
        ),
        format!(
            "{}",
            memory.as_limited().map_or(String::new(), |value| format!(
                "memory_limit_bytes = {}",
                value.get()
            ))
        ),
        format!(
            "{}",
            cpu.as_limited().map_or(String::new(), |value| format!(
                "cpu_limit_millicores = {}",
                value.get()
            ))
        ),
        format!(
            "{}",
            storage.as_limited().map_or(String::new(), |value| format!(
                "storage_limit_bytes = {}",
                value.get()
            ))
        ),
        format!("provided_services = {}", array(&provided_text, case, nl)),
        format!(
            "required_dependencies = {}",
            array(&required_text, case + 1, nl)
        ),
        format!(
            "capability_requests = {}",
            array(&request_text, case + 2, nl)
        ),
    ];
    fields.retain(|field| !field.is_empty());
    let rotate = case % fields.len();
    fields.rotate_left(rotate);
    if case % 4 == 1 {
        fields.reverse();
    }
    let entry = if linux {
        ("linux_executable", format!("/usr/bin/component{case}"))
    } else {
        ("native_symbol", format!("component_{case}"))
    };
    let mut lines = vec!["manifest_version = \"3.0\"".to_string()];
    lines.extend(fields);
    lines.extend([
        "[entrypoint]".into(),
        format!("kind = \"{}\"", entry.0),
        format!("target = \"{}\"", entry.1),
    ]);
    let mut source = lines.join(nl);
    if case % 6 != 0 {
        source.push_str(nl);
    }
    (expected, source)
}

#[test]
fn v3_success_matrix_has_96_named_unique_integral_vectors() {
    let mut values = std::collections::BTreeSet::new();
    for case in 0..96usize {
        let (expected, source) = case_manifest(case);
        let parsed = parse_manifest_document_default(source.as_bytes())
            .unwrap_or_else(|error| panic!("success_case_{case:03}: {error:?}\n{source}"));
        assert_eq!(parsed.as_v3(), Some(&expected), "success_case_{case:03}");
        values.insert(format!("{expected:?}"));
    }
    assert_eq!(values.len(), 96);
}

struct ErrorCase {
    name: String,
    text: String,
    detail: ParseErrorDetail,
    relative_offset: usize,
}

fn error_case(index: usize) -> ErrorCase {
    let (text, detail, relative_offset) = match index / 10 {
        0 => (
            format!("bogus_class_{index}:x:y"),
            ParseErrorDetail::UnknownCapabilityClass,
            0,
        ),
        1 => (
            format!("filesystem:scope_{index}:read-only"),
            ParseErrorDetail::UnknownFilesystemScope,
            11,
        ),
        2 => (
            format!("filesystem:temporary:access_{index}"),
            ParseErrorDetail::UnknownFilesystemAccess,
            "filesystem:temporary:".len(),
        ),
        3 => (
            format!("network:scope_{index}:tcp:connect"),
            ParseErrorDetail::UnknownNetworkScope,
            8,
        ),
        4 => (
            format!("network:internet:proto_{index}:connect"),
            ParseErrorDetail::UnknownNetworkProtocol,
            "network:internet:".len(),
        ),
        5 => (
            format!("network:internet:tcp:operation_{index}"),
            ParseErrorDetail::UnknownNetworkOperation,
            "network:internet:tcp:".len(),
        ),
        6 => (
            format!("device:class_{index}:shared"),
            ParseErrorDetail::UnknownDeviceClass,
            7,
        ),
        7 => (
            format!("device:display:access_{index}"),
            ParseErrorDetail::UnknownDeviceAccess,
            "device:display:".len(),
        ),
        8 => {
            let id = format!("Org.example.service{index}");
            (
                format!("service:{id}:invoke"),
                ParseErrorDetail::InvalidCapabilityServiceId,
                "service:".len(),
            )
        }
        9 => {
            let id = format!("org.example.service{index}");
            (
                format!("service:{id}:call"),
                ParseErrorDetail::UnknownServiceOperation,
                "service:".len() + id.len() + 1,
            )
        }
        10 => (
            format!("compute:accelerator_{index}:shared"),
            ParseErrorDetail::UnknownAcceleratorClass,
            8,
        ),
        11 => (
            format!("compute:gpu:access_{index}"),
            ParseErrorDetail::UnknownComputeAccess,
            "compute:gpu:".len(),
        ),
        _ => match index % 5 {
            0 => {
                let text = format!("filesystem:temporary{index}");
                let offset = text.len();
                (
                    text,
                    ParseErrorDetail::CapabilitySegmentCountMismatch,
                    offset,
                )
            }
            1 => {
                let text = format!("network:internet{index}:tcp");
                let offset = text.len();
                (
                    text,
                    ParseErrorDetail::CapabilitySegmentCountMismatch,
                    offset,
                )
            }
            2 => {
                let text = format!("device:camera{index}");
                let offset = text.len();
                (
                    text,
                    ParseErrorDetail::CapabilitySegmentCountMismatch,
                    offset,
                )
            }
            3 => {
                let text = format!("service:org.example.service{index}");
                let offset = text.len();
                (
                    text,
                    ParseErrorDetail::CapabilitySegmentCountMismatch,
                    offset,
                )
            }
            _ => {
                let text = format!("compute:gpu{index}");
                let offset = text.len();
                (
                    text,
                    ParseErrorDetail::CapabilitySegmentCountMismatch,
                    offset,
                )
            }
        },
    };
    ErrorCase {
        name: format!("error_case_{index:03}"),
        text,
        detail,
        relative_offset,
    }
}

fn error_source(index: usize, text: &str) -> String {
    format!("manifest_version = \"3.0\"\ncomponent_id = \"org.example.error.case{index}\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\ncapability_requests = [\"{text}\"]\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n")
}

#[test]
fn v3_error_matrix_has_150_named_unique_inputs_and_exact_tuples() {
    let mut inputs = std::collections::BTreeSet::new();
    for index in 0..150usize {
        let case = error_case(index);
        let source = error_source(index, &case.text);
        assert!(
            inputs.insert(source.clone()),
            "duplicate input {}",
            case.name
        );
        let error = parse_manifest_document_default(source.as_bytes()).unwrap_err();
        let capability_start = source.find(&case.text).unwrap();
        let expected = ParseError::new(
            ParseErrorKind::InvalidFieldValue,
            expected_location(source.as_bytes(), capability_start + case.relative_offset),
            Some(SourceField::CapabilityRequests),
            case.detail,
        );
        assert_eq!(error, expected, "exact V3 error mismatch: {}", case.name);
        assert_error_location_consistent(source.as_bytes(), &error);
    }
    assert_eq!(inputs.len(), 150);
}
