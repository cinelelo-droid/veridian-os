//! CM-5B-R1 structured/source and spelling campaigns with independent keys.

use crate::component_manifest_parse::parse_manifest_document_default;
use crate::component_manifest_types::{
    AcceleratorClass, Architecture, CapabilityRequest, CapabilityRequestDeclarations, ComponentId,
    ComponentVersion, ComputeAccess, ComputeCapabilityRequest, DependencyId, DeviceAccess,
    DeviceCapabilityRequest, DeviceClass, ExecutionBackend, FilesystemAccess,
    FilesystemCapabilityRequest, FilesystemScope, ManifestVersion, NativeSymbol, OptionalLimit,
    ProvidedServiceDeclarations, RequiredDependencyDeclarations, ServiceCapabilityRequest,
    ServiceDependencyDeclarations, ServiceId, ServiceOperation, SourceEntrypoint, SourceManifestV3,
    SourceManifestV3Parts,
};
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
struct Spec {
    text: &'static str,
    request: CapabilityRequest,
}

fn pool() -> [Spec; 32] {
    [
        Spec {
            text: "filesystem:component-data:read-only",
            request: CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                FilesystemScope::ComponentData,
                FilesystemAccess::ReadOnly,
            )),
        },
        Spec {
            text: "filesystem:component-cache:read-write",
            request: CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                FilesystemScope::ComponentCache,
                FilesystemAccess::ReadWrite,
            )),
        },
        Spec {
            text: "filesystem:temporary:read-only",
            request: CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                FilesystemScope::Temporary,
                FilesystemAccess::ReadOnly,
            )),
        },
        Spec {
            text: "filesystem:shared-data:read-write",
            request: CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                FilesystemScope::SharedData,
                FilesystemAccess::ReadWrite,
            )),
        },
        Spec {
            text: "network:loopback:tcp:connect",
            request: CapabilityRequest::Network(
                crate::component_manifest_types::NetworkCapabilityRequest::new(
                    crate::component_manifest_types::NetworkScope::Loopback,
                    crate::component_manifest_types::NetworkProtocol::Tcp,
                    crate::component_manifest_types::NetworkOperation::Connect,
                ),
            ),
        },
        Spec {
            text: "network:local-network:udp:listen",
            request: CapabilityRequest::Network(
                crate::component_manifest_types::NetworkCapabilityRequest::new(
                    crate::component_manifest_types::NetworkScope::LocalNetwork,
                    crate::component_manifest_types::NetworkProtocol::Udp,
                    crate::component_manifest_types::NetworkOperation::Listen,
                ),
            ),
        },
        Spec {
            text: "network:internet:tcp:listen",
            request: CapabilityRequest::Network(
                crate::component_manifest_types::NetworkCapabilityRequest::new(
                    crate::component_manifest_types::NetworkScope::Internet,
                    crate::component_manifest_types::NetworkProtocol::Tcp,
                    crate::component_manifest_types::NetworkOperation::Listen,
                ),
            ),
        },
        Spec {
            text: "network:loopback:udp:connect",
            request: CapabilityRequest::Network(
                crate::component_manifest_types::NetworkCapabilityRequest::new(
                    crate::component_manifest_types::NetworkScope::Loopback,
                    crate::component_manifest_types::NetworkProtocol::Udp,
                    crate::component_manifest_types::NetworkOperation::Connect,
                ),
            ),
        },
        Spec {
            text: "device:display:shared",
            request: CapabilityRequest::Device(DeviceCapabilityRequest::new(
                DeviceClass::Display,
                DeviceAccess::Shared,
            )),
        },
        Spec {
            text: "device:human-input:exclusive",
            request: CapabilityRequest::Device(DeviceCapabilityRequest::new(
                DeviceClass::HumanInput,
                DeviceAccess::Exclusive,
            )),
        },
        Spec {
            text: "device:audio-input:shared",
            request: CapabilityRequest::Device(DeviceCapabilityRequest::new(
                DeviceClass::AudioInput,
                DeviceAccess::Shared,
            )),
        },
        Spec {
            text: "device:audio-output:exclusive",
            request: CapabilityRequest::Device(DeviceCapabilityRequest::new(
                DeviceClass::AudioOutput,
                DeviceAccess::Exclusive,
            )),
        },
        Spec {
            text: "device:camera:shared",
            request: CapabilityRequest::Device(DeviceCapabilityRequest::new(
                DeviceClass::Camera,
                DeviceAccess::Shared,
            )),
        },
        Spec {
            text: "device:removable-storage:exclusive",
            request: CapabilityRequest::Device(DeviceCapabilityRequest::new(
                DeviceClass::RemovableStorage,
                DeviceAccess::Exclusive,
            )),
        },
        Spec {
            text: "compute:gpu:shared",
            request: CapabilityRequest::Compute(ComputeCapabilityRequest::new(
                AcceleratorClass::Gpu,
                ComputeAccess::Shared,
            )),
        },
        Spec {
            text: "compute:npu:exclusive",
            request: CapabilityRequest::Compute(ComputeCapabilityRequest::new(
                AcceleratorClass::Npu,
                ComputeAccess::Exclusive,
            )),
        },
        Spec {
            text: "compute:dsp:shared",
            request: CapabilityRequest::Compute(ComputeCapabilityRequest::new(
                AcceleratorClass::Dsp,
                ComputeAccess::Shared,
            )),
        },
        Spec {
            text: "compute:gpu:exclusive",
            request: CapabilityRequest::Compute(ComputeCapabilityRequest::new(
                AcceleratorClass::Gpu,
                ComputeAccess::Exclusive,
            )),
        },
        Spec {
            text: "filesystem:component-data:read-write",
            request: CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                FilesystemScope::ComponentData,
                FilesystemAccess::ReadWrite,
            )),
        },
        Spec {
            text: "filesystem:component-cache:read-only",
            request: CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                FilesystemScope::ComponentCache,
                FilesystemAccess::ReadOnly,
            )),
        },
        Spec {
            text: "filesystem:temporary:read-write",
            request: CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                FilesystemScope::Temporary,
                FilesystemAccess::ReadWrite,
            )),
        },
        Spec {
            text: "filesystem:shared-data:read-only",
            request: CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
                FilesystemScope::SharedData,
                FilesystemAccess::ReadOnly,
            )),
        },
        Spec {
            text: "network:local-network:tcp:connect",
            request: CapabilityRequest::Network(
                crate::component_manifest_types::NetworkCapabilityRequest::new(
                    crate::component_manifest_types::NetworkScope::LocalNetwork,
                    crate::component_manifest_types::NetworkProtocol::Tcp,
                    crate::component_manifest_types::NetworkOperation::Connect,
                ),
            ),
        },
        Spec {
            text: "network:internet:udp:listen",
            request: CapabilityRequest::Network(
                crate::component_manifest_types::NetworkCapabilityRequest::new(
                    crate::component_manifest_types::NetworkScope::Internet,
                    crate::component_manifest_types::NetworkProtocol::Udp,
                    crate::component_manifest_types::NetworkOperation::Listen,
                ),
            ),
        },
        Spec {
            text: "device:display:exclusive",
            request: CapabilityRequest::Device(DeviceCapabilityRequest::new(
                DeviceClass::Display,
                DeviceAccess::Exclusive,
            )),
        },
        Spec {
            text: "device:camera:exclusive",
            request: CapabilityRequest::Device(DeviceCapabilityRequest::new(
                DeviceClass::Camera,
                DeviceAccess::Exclusive,
            )),
        },
        Spec {
            text: "compute:npu:shared",
            request: CapabilityRequest::Compute(ComputeCapabilityRequest::new(
                AcceleratorClass::Npu,
                ComputeAccess::Shared,
            )),
        },
        Spec {
            text: "compute:dsp:exclusive",
            request: CapabilityRequest::Compute(ComputeCapabilityRequest::new(
                AcceleratorClass::Dsp,
                ComputeAccess::Exclusive,
            )),
        },
        Spec {
            text: "service:org.example.logging:invoke",
            request: CapabilityRequest::Service(ServiceCapabilityRequest::new(
                ServiceId::new("org.example.logging").unwrap(),
                ServiceOperation::Invoke,
            )),
        },
        Spec {
            text: "service:org.example.metrics:subscribe",
            request: CapabilityRequest::Service(ServiceCapabilityRequest::new(
                ServiceId::new("org.example.metrics").unwrap(),
                ServiceOperation::Subscribe,
            )),
        },
        Spec {
            text: "service:org.example.telemetry:invoke",
            request: CapabilityRequest::Service(ServiceCapabilityRequest::new(
                ServiceId::new("org.example.telemetry").unwrap(),
                ServiceOperation::Invoke,
            )),
        },
        Spec {
            text: "service:org.example.events:subscribe",
            request: CapabilityRequest::Service(ServiceCapabilityRequest::new(
                ServiceId::new("org.example.events").unwrap(),
                ServiceOperation::Subscribe,
            )),
        },
    ]
}

struct Base {
    expected: SourceManifestV3,
    fields: Vec<String>,
    request_text: Vec<String>,
    provided_text: Vec<String>,
    required_text: Vec<String>,
    entrypoint_kind: &'static str,
    entrypoint_target: String,
}

fn version_text(value: &ComponentVersion) -> String {
    if value.is_prerelease() {
        format!(
            "{}.{}.{}-{}",
            value.major(),
            value.minor(),
            value.patch(),
            value.prerelease_str()
        )
    } else {
        format!("{}.{}.{}", value.major(), value.minor(), value.patch())
    }
}

fn array(items: &[String], variant: usize, nl: &str) -> String {
    if items.is_empty() {
        return if variant % 2 == 0 {
            "[]".into()
        } else {
            format!("[{nl}]")
        };
    }
    if variant % 3 == 0 && items.len() <= 4 {
        return format!("[ {} ]", items.join(", "));
    }
    let mut out = format!("[{nl}");
    if variant % 4 == 1 {
        out.push_str(&format!("    # array comment{nl}"));
    }
    for item in items {
        out.push_str("    ");
        out.push_str(item);
        out.push(',');
        if variant % 5 == 2 {
            out.push_str(" # trailing comment");
        }
        out.push_str(nl);
    }
    out.push(']');
    out
}

fn base(seed: usize) -> Base {
    let all = pool();
    let count = seed % 33;
    let requests: Vec<CapabilityRequest> = (0..count)
        .map(|position| all[(seed.wrapping_mul(5) + position.wrapping_mul(7)) % all.len()].request)
        .collect();
    let request_text = (0..count)
        .map(|position| {
            format!(
                "\"{}\"",
                all[(seed.wrapping_mul(5) + position.wrapping_mul(7)) % all.len()].text
            )
        })
        .collect::<Vec<_>>();
    let provided_text = (0..seed % 4)
        .map(|index| format!("\"org.example.provided.case{seed}.item{index}\""))
        .collect::<Vec<_>>();
    let required_text = (0..seed % 5)
        .map(|index| {
            if index % 2 == 0 {
                format!("\"service:org.example.required.case{seed}.item{index}\"")
            } else {
                format!("\"component:org.example.dependency.case{seed}.item{index}\"")
            }
        })
        .collect::<Vec<_>>();
    let provided = (0..seed % 4)
        .map(|index| {
            ServiceId::new(&format!("org.example.provided.case{seed}.item{index}")).unwrap()
        })
        .collect::<Vec<_>>();
    let required = (0..seed % 5)
        .map(|index| {
            if index % 2 == 0 {
                DependencyId::from_service(
                    ServiceId::new(&format!("org.example.required.case{seed}.item{index}"))
                        .unwrap(),
                )
            } else {
                DependencyId::from_component(
                    ComponentId::new(&format!("org.example.dependency.case{seed}.item{index}"))
                        .unwrap(),
                )
            }
        })
        .collect::<Vec<_>>();
    let linux = seed % 5 == 0;
    let architecture = match seed % 3 {
        0 => Architecture::X86_64,
        1 => Architecture::Aarch64,
        _ => Architecture::ArchitectureIndependent,
    };
    let version = ComponentVersion::with_prerelease(
        (seed % 1000) as u32,
        (seed / 3 % 1000) as u32,
        (seed / 7 % 1000) as u32,
        (seed % 2 == 0).then_some("rc.1"),
    )
    .unwrap();
    let display = (seed % 2 == 0)
        .then(|| crate::component_manifest_types::DisplayName::new(&format!("Component {seed}")).unwrap());
    let memory = if seed % 3 == 0 {
        OptionalLimit::Limited(crate::component_manifest_types::ByteCount::new((seed + 1) as u64).unwrap())
    } else {
        OptionalLimit::Unspecified
    };
    let cpu = if seed % 3 == 1 {
        OptionalLimit::Limited(
            crate::component_manifest_types::MilliCores::new((seed + 1) as u32).unwrap(),
        )
    } else {
        OptionalLimit::Unspecified
    };
    let storage = if seed % 3 == 2 {
        OptionalLimit::Limited(
            crate::component_manifest_types::ByteCount::new((seed + 1) as u64 * 2).unwrap(),
        )
    } else {
        OptionalLimit::Unspecified
    };
    let entrypoint_kind = if linux {
        "linux_executable"
    } else {
        "native_symbol"
    };
    let entrypoint_target = if linux {
        format!("/usr/bin/component{seed}")
    } else {
        format!("component_{seed}")
    };
    let expected = SourceManifestV3::try_from_parts(SourceManifestV3Parts {
        manifest_version: ManifestVersion::new(3, 0).unwrap(),
        component_id: ComponentId::new(&format!("org.example.component.case{seed}")).unwrap(),
        display_name: display,
        component_version: version,
        architecture,
        execution_backend: if linux {
            ExecutionBackend::LinuxGuest
        } else {
            ExecutionBackend::Native
        },
        entrypoint: if linux {
            SourceEntrypoint::Linux(
                crate::component_manifest_types::LinuxGuestExecutable::new(&entrypoint_target).unwrap(),
            )
        } else {
            SourceEntrypoint::Native(NativeSymbol::new(&entrypoint_target).unwrap())
        },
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
    let mut fields = vec![
        format!("component_id = \"org.example.component.case{seed}\""),
        display.as_ref().map_or(String::new(), |value| {
            format!("display_name = \"{}\"", value.as_str())
        }),
        format!("component_version = \"{}\"", version_text(&version)),
        format!("architecture = \"{}\"", architecture.as_str()),
        format!(
            "execution_backend = \"{}\"",
            if linux { "linux_guest" } else { "native" }
        ),
        memory.as_limited().map_or(String::new(), |value| {
            format!("memory_limit_bytes = {}", value.get())
        }),
        cpu.as_limited().map_or(String::new(), |value| {
            format!("cpu_limit_millicores = {}", value.get())
        }),
        storage.as_limited().map_or(String::new(), |value| {
            format!("storage_limit_bytes = {}", value.get())
        }),
    ];
    fields.retain(|field| !field.is_empty());
    Base {
        expected,
        fields,
        request_text,
        provided_text,
        required_text,
        entrypoint_kind,
        entrypoint_target,
    }
}

fn emit(base: &Base, variant: usize) -> String {
    let nl = if variant % 2 == 0 { "\n" } else { "\r\n" };
    let mut fields = base.fields.clone();
    let declaration_variant = match variant {
        0 => 0,
        1 => 1,
        2 => 2,
        3 => 3,
        4 => 4,
        5 => 5,
        6 => {
            fields.reverse();
            6
        }
        7 => 7,
        8 => 8,
        9 => 9,
        10 => {
            let rotation = 3 % fields.len();
            fields.rotate_left(rotation);
            10
        }
        _ => {
            let rotation = 5 % fields.len();
            fields.rotate_left(rotation);
            11
        }
    };
    fields.push(format!(
        "provided_services = {}",
        array(&base.provided_text, declaration_variant, nl)
    ));
    fields.push(format!(
        "required_dependencies = {}",
        array(&base.required_text, declaration_variant + 1, nl)
    ));
    fields.push(format!(
        "capability_requests = {}",
        array(&base.request_text, declaration_variant + 2, nl)
    ));
    let mut lines = vec!["manifest_version = \"3.0\"".to_string()];
    if variant == 3 || variant == 5 {
        lines.push("# spelling campaign comment".into());
    }
    lines.extend(fields);
    if variant == 4 || variant == 5 || variant == 11 {
        lines.insert(1, String::new());
    }
    lines.extend([
        "[entrypoint]".into(),
        format!("kind = \"{}\"", base.entrypoint_kind),
        format!("target = \"{}\"", base.entrypoint_target),
    ]);
    let mut source = lines.join(nl);
    if variant != 8 {
        source.push_str(nl);
    }
    source
}

fn semantic_key(value: &SourceManifestV3) -> String {
    format!("{value:?}")
}

#[test]
fn structured_source_v3_parity_has_10_000_unique_semantic_keys() {
    let mut keys = BTreeSet::new();
    for seed in 0..10_000usize {
        let item = base(seed);
        assert!(
            keys.insert(semantic_key(&item.expected)),
            "duplicate semantic key at seed {seed}"
        );
        let parsed = parse_manifest_document_default(emit(&item, seed % 12).as_bytes())
            .unwrap_or_else(|error| panic!("structured/source case {seed}: {error:?}"));
        assert_eq!(
            parsed.as_v3(),
            Some(&item.expected),
            "structured/source case {seed}"
        );
    }
    assert_eq!(keys.len(), 10_000);
    println!(
        "structured_source_v3: generated=10000 unique_semantic_keys={} mismatches=0",
        keys.len()
    );
}

#[test]
fn source_spelling_v3_has_2_000_unique_bases_and_24_000_equal_parses() {
    let mut keys = BTreeSet::new();
    let mut parses = 0usize;
    for seed in 0..2_000usize {
        let item = base(seed + 17_000);
        assert!(
            keys.insert(semantic_key(&item.expected)),
            "duplicate spelling base at seed {seed}"
        );
        let mut reference = None;
        for variant in 0..12usize {
            let source = emit(&item, variant);
            let parsed =
                parse_manifest_document_default(source.as_bytes()).unwrap_or_else(|error| {
                    panic!("spelling base {seed} variant {variant}: {error:?}")
                });
            if let Some(previous) = &reference {
                assert_eq!(parsed, *previous, "spelling base {seed} variant {variant}");
            }
            reference = Some(parsed);
            parses += 1;
        }
    }
    assert_eq!(keys.len(), 2_000);
    assert_eq!(parses, 24_000);
    println!("source_spelling_v3: unique_bases=2000 parses=24000 mismatches=0");
}
