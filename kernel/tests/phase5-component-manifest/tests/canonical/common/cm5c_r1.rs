//! Independent CM-5C-R1 V3 test data and source-spelling helpers.

#![allow(dead_code)]

use crate::component_manifest_types::{
    AcceleratorClass, Architecture, ByteCount, CapabilityRequest, CapabilityRequestDeclarations,
    ComponentId, ComponentVersion, ComputeAccess, ComputeCapabilityRequest, DependencyId,
    DeviceAccess, DeviceCapabilityRequest, DeviceClass, DisplayName, ExecutionBackend,
    FilesystemAccess, FilesystemCapabilityRequest, FilesystemScope, LinuxGuestExecutable,
    ManifestVersion, MilliCores, NativeSymbol, OptionalLimit, ProvidedServiceDeclarations,
    RequiredDependencyDeclarations, ServiceCapabilityRequest, ServiceDependencyDeclarations,
    ServiceId, ServiceOperation, SourceEntrypoint, SourceManifestV3, SourceManifestV3Parts,
};

/// A structured V3 case plus its independently emitted source representation.
#[derive(Clone)]
pub struct V3Case {
    /// The structured source declaration.
    pub manifest: SourceManifestV3,
    /// The selected capability values in source order.
    pub capabilities: Vec<CapabilityRequest>,
    /// The provided service values in source order.
    pub provided: Vec<ServiceId>,
    /// The required dependency values in source order.
    pub required: Vec<DependencyId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclarationTransform {
    Original,
    Reverse,
    Rotation(usize),
    DeterministicShuffle(u64),
}

/// Build a genuinely minimal native or Linux V3 declaration.
pub fn minimal_case(linux: bool) -> V3Case {
    let manifest = SourceManifestV3::try_from_parts(SourceManifestV3Parts {
        manifest_version: ManifestVersion::new(3, 0).unwrap(),
        component_id: ComponentId::new(if linux {
            "org.example.r2.mapping.minimal.linux"
        } else {
            "org.example.r2.mapping.minimal.native"
        })
        .unwrap(),
        display_name: None,
        component_version: ComponentVersion::new(1, 0, 0).unwrap(),
        architecture: Architecture::X86_64,
        execution_backend: if linux {
            ExecutionBackend::LinuxGuest
        } else {
            ExecutionBackend::Native
        },
        entrypoint: if linux {
            SourceEntrypoint::Linux(LinuxGuestExecutable::new("/usr/bin/minimal").unwrap())
        } else {
            SourceEntrypoint::Native(NativeSymbol::new("minimal").unwrap())
        },
        memory_limit: OptionalLimit::Unspecified,
        cpu_limit: OptionalLimit::Unspecified,
        storage_limit: OptionalLimit::Unspecified,
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&[]).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&[]).unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(&[]).unwrap(),
    })
    .unwrap();
    V3Case {
        manifest,
        capabilities: Vec::new(),
        provided: Vec::new(),
        required: Vec::new(),
    }
}

fn service_id(case: usize, slot: usize) -> ServiceId {
    ServiceId::new(&format!("org.example.r1.service.c{case:04}.s{slot:02}")).unwrap()
}

fn component_id(case: usize, slot: usize) -> ComponentId {
    ComponentId::new(&format!("org.example.r1.component.c{case:04}.d{slot:02}")).unwrap()
}

/// Return a 32-entry pool with all five capability classes and qualifiers.
pub fn capability_pool(case: usize) -> Vec<CapabilityRequest> {
    let filesystem = [
        FilesystemScope::ComponentData,
        FilesystemScope::ComponentCache,
        FilesystemScope::Temporary,
        FilesystemScope::SharedData,
    ];
    let network_scopes = [
        crate::component_manifest_types::NetworkScope::Loopback,
        crate::component_manifest_types::NetworkScope::LocalNetwork,
        crate::component_manifest_types::NetworkScope::Internet,
    ];
    let protocols = [
        crate::component_manifest_types::NetworkProtocol::Tcp,
        crate::component_manifest_types::NetworkProtocol::Udp,
    ];
    let operations = [
        crate::component_manifest_types::NetworkOperation::Connect,
        crate::component_manifest_types::NetworkOperation::Listen,
    ];
    let devices = [
        DeviceClass::Display,
        DeviceClass::HumanInput,
        DeviceClass::AudioInput,
        DeviceClass::AudioOutput,
        DeviceClass::Camera,
        DeviceClass::RemovableStorage,
    ];
    let accelerators = [
        AcceleratorClass::Gpu,
        AcceleratorClass::Npu,
        AcceleratorClass::Dsp,
    ];

    let mut pool = Vec::with_capacity(32);
    for (index, scope) in filesystem.into_iter().enumerate() {
        pool.push(CapabilityRequest::Filesystem(
            FilesystemCapabilityRequest::new(
                scope,
                if (case + index) % 2 == 0 {
                    FilesystemAccess::ReadOnly
                } else {
                    FilesystemAccess::ReadWrite
                },
            ),
        ));
    }
    for (index, scope) in network_scopes.into_iter().enumerate() {
        for (protocol_index, protocol) in protocols.into_iter().enumerate() {
            for (operation_index, operation) in operations.into_iter().enumerate() {
                let _variation = case + index + protocol_index + operation_index;
                pool.push(CapabilityRequest::Network(
                    crate::component_manifest_types::NetworkCapabilityRequest::new(
                        scope, protocol, operation,
                    ),
                ));
            }
        }
    }
    for (index, class) in devices.into_iter().enumerate() {
        pool.push(CapabilityRequest::Device(DeviceCapabilityRequest::new(
            class,
            if (case + index) % 2 == 0 {
                DeviceAccess::Shared
            } else {
                DeviceAccess::Exclusive
            },
        )));
    }
    for (index, class) in accelerators.into_iter().enumerate() {
        pool.push(CapabilityRequest::Compute(ComputeCapabilityRequest::new(
            class,
            if (case + index) % 2 == 0 {
                ComputeAccess::Shared
            } else {
                ComputeAccess::Exclusive
            },
        )));
    }
    for slot in 0..7 {
        pool.push(CapabilityRequest::Service(ServiceCapabilityRequest::new(
            service_id(case, slot),
            if (case + slot) % 2 == 0 {
                ServiceOperation::Invoke
            } else {
                ServiceOperation::Subscribe
            },
        )));
    }
    assert_eq!(pool.len(), 32);
    pool
}

/// Build one semantically varied, structurally valid V3 source manifest.
pub fn case(case: usize) -> V3Case {
    let pool = capability_pool(case);
    let capability_len = case % 33;
    let capabilities = pool.into_iter().take(capability_len).collect::<Vec<_>>();
    let service_slots = capabilities
        .iter()
        .filter_map(|request| request.as_service().map(|value| value.service_id()))
        .collect::<Vec<_>>();

    let provided_len = case % 17;
    let provided = (0..provided_len)
        .map(|slot| service_id(case, 10 + slot))
        .collect::<Vec<_>>();
    let requested_required_len = case % 33;
    let required_len = requested_required_len.max(service_slots.len());
    let mut required = service_slots
        .iter()
        .copied()
        .map(DependencyId::from_service)
        .collect::<Vec<_>>();
    let mut slot = 0usize;
    while required.len() < required_len {
        if required.len() % 2 == 0 {
            required.push(DependencyId::from_component(component_id(case, slot)));
        } else {
            required.push(DependencyId::from_service(service_id(case, 20 + slot)));
        }
        slot += 1;
    }

    let linux = case % 5 == 1;
    let architecture = match case % 3 {
        0 => Architecture::X86_64,
        1 => Architecture::Aarch64,
        _ => Architecture::ArchitectureIndependent,
    };
    let version = if case % 2 == 0 {
        ComponentVersion::with_prerelease(
            (case % 97) as u32,
            (case / 3 % 97) as u32,
            (case / 7 % 97) as u32,
            Some("rc.1"),
        )
        .unwrap()
    } else {
        ComponentVersion::new(
            (case % 97) as u32,
            (case / 3 % 97) as u32,
            (case / 7 % 97) as u32,
        )
        .unwrap()
    };
    let display = match case % 3 {
        0 => None,
        1 => Some(DisplayName::new(&format!("R1 component {case}")).unwrap()),
        _ => Some(DisplayName::new(&format!("Componente {case} Ω")).unwrap()),
    };
    let memory_limit = match case % 3 {
        0 => OptionalLimit::Unspecified,
        1 => OptionalLimit::Limited(ByteCount::new((case + 1) as u64).unwrap()),
        _ => OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
    };
    let cpu_limit = match case % 4 {
        0 => OptionalLimit::Unspecified,
        1 | 2 => OptionalLimit::Limited(MilliCores::new((case % 4_000 + 1) as u32).unwrap()),
        _ => OptionalLimit::Limited(MilliCores::new(u32::MAX).unwrap()),
    };
    let storage_limit = match case % 3 {
        0 => OptionalLimit::Limited(ByteCount::new((case + 2) as u64).unwrap()),
        1 => OptionalLimit::Unspecified,
        _ => OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
    };
    let entrypoint = if linux {
        SourceEntrypoint::Linux(
            LinuxGuestExecutable::new(&format!("/usr/lib/r1/component-{case}")).unwrap(),
        )
    } else {
        SourceEntrypoint::Native(NativeSymbol::new(&format!("r1_component_{case}")).unwrap())
    };
    let manifest = SourceManifestV3::try_from_parts(SourceManifestV3Parts {
        manifest_version: ManifestVersion::new(3, 0).unwrap(),
        component_id: ComponentId::new(&format!("org.example.r1.component.case{case:05}")).unwrap(),
        display_name: display,
        component_version: version,
        architecture,
        execution_backend: if linux {
            ExecutionBackend::LinuxGuest
        } else {
            ExecutionBackend::Native
        },
        entrypoint,
        memory_limit,
        cpu_limit,
        storage_limit,
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&provided).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&required).unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(&capabilities).unwrap(),
    })
    .unwrap();
    V3Case {
        manifest,
        capabilities,
        provided,
        required,
    }
}

/// Return two manifests with identical semantics except for display metadata.
pub fn display_pair(case_id: usize) -> (V3Case, V3Case) {
    let base = case(case_id);
    let make = |display_name: Option<DisplayName>| {
        let manifest = &base.manifest;
        let provided = base.provided.clone();
        let required = base.required.clone();
        let capabilities = base.capabilities.clone();
        let manifest = SourceManifestV3::try_from_parts(SourceManifestV3Parts {
            manifest_version: manifest.manifest_version(),
            component_id: manifest.component_id(),
            display_name,
            component_version: manifest.component_version(),
            architecture: manifest.architecture(),
            execution_backend: manifest.execution_backend(),
            entrypoint: manifest.entrypoint(),
            memory_limit: manifest.memory_limit(),
            cpu_limit: manifest.cpu_limit(),
            storage_limit: manifest.storage_limit(),
            service_dependencies: ServiceDependencyDeclarations::new(
                ProvidedServiceDeclarations::try_from_slice(&provided).unwrap(),
                RequiredDependencyDeclarations::try_from_slice(&required).unwrap(),
            ),
            capability_requests: CapabilityRequestDeclarations::try_from_slice(&capabilities)
                .unwrap(),
        })
        .unwrap();
        V3Case {
            manifest,
            capabilities,
            provided,
            required,
        }
    };
    (
        make(None),
        make(Some(
            DisplayName::new(&format!("Display-only {case_id}")).unwrap(),
        )),
    )
}

/// Build a bounded near-maximum native or Linux entrypoint case.
pub fn near_max_case(linux: bool) -> V3Case {
    let target = if linux {
        format!("/{}x", "x/".repeat(95))
    } else {
        format!("n{}", "x".repeat(63))
    };
    let entrypoint = if linux {
        SourceEntrypoint::Linux(LinuxGuestExecutable::new(&target).unwrap())
    } else {
        SourceEntrypoint::Native(NativeSymbol::new(&target).unwrap())
    };
    let manifest = SourceManifestV3::try_from_parts(SourceManifestV3Parts {
        manifest_version: ManifestVersion::new(3, 0).unwrap(),
        component_id: ComponentId::new(if linux {
            "org.example.r2.mapping.near.max.linux"
        } else {
            "org.example.r2.mapping.near.max.native"
        })
        .unwrap(),
        display_name: None,
        component_version: ComponentVersion::new(1_000_000_000, 1_000_000_000, 999_999_999)
            .unwrap(),
        architecture: Architecture::X86_64,
        execution_backend: if linux {
            ExecutionBackend::LinuxGuest
        } else {
            ExecutionBackend::Native
        },
        entrypoint,
        memory_limit: OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
        cpu_limit: OptionalLimit::Limited(MilliCores::new(u32::MAX).unwrap()),
        storage_limit: OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&[]).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&[]).unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(&[]).unwrap(),
    })
    .unwrap();
    V3Case {
        manifest,
        capabilities: Vec::new(),
        provided: Vec::new(),
        required: Vec::new(),
    }
}

/// Build one declaration at every bounded list maximum.
pub fn maximum_case() -> V3Case {
    let base = case(65);
    let provided = (0..16)
        .map(|slot| service_id(65, 10 + slot))
        .collect::<Vec<_>>();
    let manifest = SourceManifestV3::try_from_parts(SourceManifestV3Parts {
        manifest_version: ManifestVersion::new(3, 0).unwrap(),
        component_id: ComponentId::new("org.example.r2.mapping.maximum.combined").unwrap(),
        display_name: Some(DisplayName::new("Maximum combined Î©").unwrap()),
        component_version: ComponentVersion::with_prerelease(
            1_000_000_000,
            1_000_000_000,
            999_999_999,
            Some("rc.1"),
        )
        .unwrap(),
        architecture: Architecture::Aarch64,
        execution_backend: ExecutionBackend::Native,
        entrypoint: SourceEntrypoint::Native(NativeSymbol::new("maximum_combined").unwrap()),
        memory_limit: OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
        cpu_limit: OptionalLimit::Limited(MilliCores::new(u32::MAX).unwrap()),
        storage_limit: OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap()),
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&provided).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&base.required).unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(&base.capabilities)
            .unwrap(),
    })
    .unwrap();
    V3Case {
        manifest,
        capabilities: base.capabilities,
        provided,
        required: base.required,
    }
}

/// An independent semantic key for campaign uniqueness checks.
pub fn semantic_key(index: usize) -> String {
    let value = case(index);
    format!(
        "id={:?};version={:?};display={:?};arch={:?};backend={:?};entry={:?};mem={:?};cpu={:?};storage={:?};provided={:?};required={:?};caps={:?}",
        value.manifest.component_id(),
        value.manifest.component_version(),
        value.manifest.display_name(),
        value.manifest.architecture(),
        value.manifest.execution_backend(),
        value.manifest.entrypoint(),
        value.manifest.memory_limit(),
        value.manifest.cpu_limit(),
        value.manifest.storage_limit(),
        value.provided,
        value.required,
        value.capabilities,
    )
}

fn capability_text(request: CapabilityRequest) -> String {
    match request {
        CapabilityRequest::Filesystem(value) => format!(
            "filesystem:{}:{}",
            match value.scope() {
                FilesystemScope::ComponentData => "component-data",
                FilesystemScope::ComponentCache => "component-cache",
                FilesystemScope::Temporary => "temporary",
                FilesystemScope::SharedData => "shared-data",
            },
            match value.access() {
                FilesystemAccess::ReadOnly => "read-only",
                FilesystemAccess::ReadWrite => "read-write",
            }
        ),
        CapabilityRequest::Network(value) => format!(
            "network:{}:{}:{}",
            match value.scope() {
                crate::component_manifest_types::NetworkScope::Loopback => "loopback",
                crate::component_manifest_types::NetworkScope::LocalNetwork => "local-network",
                crate::component_manifest_types::NetworkScope::Internet => "internet",
            },
            match value.protocol() {
                crate::component_manifest_types::NetworkProtocol::Tcp => "tcp",
                crate::component_manifest_types::NetworkProtocol::Udp => "udp",
            },
            match value.operation() {
                crate::component_manifest_types::NetworkOperation::Connect => "connect",
                crate::component_manifest_types::NetworkOperation::Listen => "listen",
            }
        ),
        CapabilityRequest::Device(value) => format!(
            "device:{}:{}",
            match value.device_class() {
                DeviceClass::Display => "display",
                DeviceClass::HumanInput => "human-input",
                DeviceClass::AudioInput => "audio-input",
                DeviceClass::AudioOutput => "audio-output",
                DeviceClass::Camera => "camera",
                DeviceClass::RemovableStorage => "removable-storage",
            },
            match value.access() {
                DeviceAccess::Shared => "shared",
                DeviceAccess::Exclusive => "exclusive",
            }
        ),
        CapabilityRequest::Service(value) => format!(
            "service:{}:{}",
            value.service_id().as_str(),
            match value.operation() {
                ServiceOperation::Invoke => "invoke",
                ServiceOperation::Subscribe => "subscribe",
            }
        ),
        CapabilityRequest::Compute(value) => format!(
            "compute:{}:{}",
            match value.accelerator_class() {
                AcceleratorClass::Gpu => "gpu",
                AcceleratorClass::Npu => "npu",
                AcceleratorClass::Dsp => "dsp",
            },
            match value.access() {
                ComputeAccess::Shared => "shared",
                ComputeAccess::Exclusive => "exclusive",
            }
        ),
    }
}

fn dependency_text(value: DependencyId) -> String {
    match value {
        DependencyId::Service(id) => format!("service:{}", id.as_str()),
        DependencyId::Component(id) => format!("component:{}", id.as_str()),
    }
}

fn array(values: &[String], multiline: bool, nl: &str, comments: bool) -> String {
    if values.is_empty() {
        return if multiline {
            format!("[{nl}]")
        } else {
            "[]".to_owned()
        };
    }
    if !multiline {
        return format!(
            "[{}]",
            values
                .iter()
                .map(|value| format!("\"{value}\""))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    let mut output = format!("[{nl}");
    if comments {
        output.push_str(&format!("    # declaration list{nl}"));
    }
    for value in values {
        output.push_str("    ");
        output.push('"');
        output.push_str(value);
        output.push_str("\",");
        if comments {
            output.push_str(" # item");
        }
        output.push_str(nl);
    }
    output.push(']');
    output
}

fn reorder<T: Clone>(values: &[T], transform: DeclarationTransform) -> Vec<T> {
    let mut output = values.to_vec();
    match transform {
        DeclarationTransform::Original => {}
        DeclarationTransform::Reverse => output.reverse(),
        DeclarationTransform::Rotation(offset) => {
            if !output.is_empty() {
                let length = output.len();
                output.rotate_left(offset % length);
            }
        }
        DeclarationTransform::DeterministicShuffle(seed) => {
            for index in 0..output.len() {
                let other = ((index as u64 * 17 + seed * 13) % output.len() as u64) as usize;
                output.swap(index, other);
            }
        }
    }
    output
}

pub fn transform_for_variant(variant: usize) -> DeclarationTransform {
    match variant % 4 {
        0 => DeclarationTransform::Original,
        1 => DeclarationTransform::Reverse,
        2 => DeclarationTransform::Rotation(1),
        _ => DeclarationTransform::DeterministicShuffle(variant as u64),
    }
}

pub fn declaration_case(transform: DeclarationTransform) -> V3Case {
    let base = case(201);
    let provided = reorder(&base.provided, transform);
    let required = reorder(&base.required, transform);
    let capabilities = reorder(&base.capabilities, transform);
    let manifest = SourceManifestV3::try_from_parts(SourceManifestV3Parts {
        manifest_version: base.manifest.manifest_version(),
        component_id: base.manifest.component_id(),
        display_name: base.manifest.display_name(),
        component_version: base.manifest.component_version(),
        architecture: base.manifest.architecture(),
        execution_backend: base.manifest.execution_backend(),
        entrypoint: base.manifest.entrypoint(),
        memory_limit: base.manifest.memory_limit(),
        cpu_limit: base.manifest.cpu_limit(),
        storage_limit: base.manifest.storage_limit(),
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&provided).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&required).unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(&capabilities).unwrap(),
    })
    .unwrap();
    V3Case {
        manifest,
        capabilities,
        provided,
        required,
    }
}

/// Emit Schema V3 source with one of twelve spelling/layout variants.
pub fn source_for(value: &V3Case, variant: usize) -> String {
    let manifest = &value.manifest;
    let nl = if variant % 2 == 0 { "\n" } else { "\r\n" };
    let eq = if variant % 3 == 0 { " = " } else { "\t=\t" };
    let mut fields = Vec::new();
    fields.push(format!(
        "component_id{eq}\"{}\"",
        manifest.component_id().as_str()
    ));
    if let Some(display) = manifest.display_name() {
        fields.push(format!("display_name{eq}\"{}\"", display.as_str()));
    }
    let version = manifest.component_version();
    let version_text = if version.is_prerelease() {
        format!(
            "{}.{}.{}-{}",
            version.major(),
            version.minor(),
            version.patch(),
            version.prerelease_str()
        )
    } else {
        format!(
            "{}.{}.{}",
            version.major(),
            version.minor(),
            version.patch()
        )
    };
    fields.push(format!("component_version{eq}\"{version_text}\""));
    fields.push(format!(
        "architecture{eq}\"{}\"",
        manifest.architecture().as_str()
    ));
    fields.push(format!(
        "execution_backend{eq}\"{}\"",
        manifest.execution_backend().as_str()
    ));
    if let OptionalLimit::Limited(value) = manifest.memory_limit() {
        fields.push(format!("memory_limit_bytes{eq}{}", value.get()));
    }
    if let OptionalLimit::Limited(value) = manifest.cpu_limit() {
        fields.push(format!("cpu_limit_millicores{eq}{}", value.get()));
    }
    if let OptionalLimit::Limited(value) = manifest.storage_limit() {
        fields.push(format!("storage_limit_bytes{eq}{}", value.get()));
    }
    if variant % 5 == 1 {
        fields.reverse();
    } else if variant % 5 == 2 && !fields.is_empty() {
        let offset = variant % fields.len();
        fields.rotate_left(offset);
    }

    let transform = transform_for_variant(variant);
    let provided = reorder(
        &value
            .provided
            .iter()
            .map(|id| id.as_str().to_owned())
            .collect::<Vec<_>>(),
        transform,
    );
    let required = reorder(
        &value
            .required
            .iter()
            .map(|id| dependency_text(*id))
            .collect::<Vec<_>>(),
        transform,
    );
    let capabilities = reorder(
        &value
            .capabilities
            .iter()
            .copied()
            .map(capability_text)
            .collect::<Vec<_>>(),
        transform,
    );
    let multiline =
        variant % 3 != 0 || provided.len() > 4 || required.len() > 4 || capabilities.len() > 4;
    fields.push(format!(
        "provided_services{eq}{}",
        array(&provided, multiline, nl, variant % 4 == 0)
    ));
    fields.push(format!(
        "required_dependencies{eq}{}",
        array(&required, multiline, nl, variant % 4 == 1)
    ));
    fields.push(format!(
        "capability_requests{eq}{}",
        array(&capabilities, multiline, nl, variant % 4 == 2)
    ));

    let mut output = format!("manifest_version{eq}\"3.0\"{nl}");
    if variant % 4 == 0 {
        output.push_str(&format!("# spelling variant {variant}{nl}"));
    }
    for field in fields {
        output.push_str(&field);
        if variant % 6 == 3 {
            output.push_str(" # trailing declaration comment");
        }
        output.push_str(nl);
        if variant % 7 == 4 {
            output.push_str(nl);
        }
    }
    output.push_str(&format!("[entrypoint]{nl}"));
    match manifest.entrypoint() {
        SourceEntrypoint::Native(value) => {
            output.push_str(&format!("kind{eq}\"native_symbol\"{nl}"));
            output.push_str(&format!("target{eq}\"{}\"", value.as_str()));
        }
        SourceEntrypoint::Linux(value) => {
            output.push_str(&format!("kind{eq}\"linux_executable\"{nl}"));
            output.push_str(&format!("target{eq}\"{}\"", value.as_str()));
        }
    }
    if variant % 5 == 3 {
        output.push_str(" # entrypoint comment");
    }
    if variant % 4 != 3 {
        output.push_str(nl);
    }
    output
}

pub fn source_for_transform(value: &V3Case, transform: DeclarationTransform) -> String {
    let manifest = &value.manifest;
    let provided = reorder(
        &value
            .provided
            .iter()
            .map(|id| id.as_str().to_owned())
            .collect::<Vec<_>>(),
        transform,
    );
    let required = reorder(
        &value
            .required
            .iter()
            .map(|id| dependency_text(*id))
            .collect::<Vec<_>>(),
        transform,
    );
    let capabilities = reorder(
        &value
            .capabilities
            .iter()
            .copied()
            .map(capability_text)
            .collect::<Vec<_>>(),
        transform,
    );
    let version = manifest.component_version();
    let version_text = if version.is_prerelease() {
        format!(
            "{}.{}.{}-{}",
            version.major(),
            version.minor(),
            version.patch(),
            version.prerelease_str()
        )
    } else {
        format!(
            "{}.{}.{}",
            version.major(),
            version.minor(),
            version.patch()
        )
    };
    let mut output = format!(
        "manifest_version = \"3.0\"\ncomponent_id = \"{}\"\n",
        manifest.component_id().as_str()
    );
    if let Some(display) = manifest.display_name() {
        output.push_str(&format!("display_name = \"{}\"\n", display.as_str()));
    }
    output.push_str(&format!(
        "component_version = \"{version_text}\"\narchitecture = \"{}\"\nexecution_backend = \"{}\"\n",
        manifest.architecture().as_str(),
        manifest.execution_backend().as_str()
    ));
    if let OptionalLimit::Limited(limit) = manifest.memory_limit() {
        output.push_str(&format!("memory_limit_bytes = {}\n", limit.get()));
    }
    if let OptionalLimit::Limited(limit) = manifest.cpu_limit() {
        output.push_str(&format!("cpu_limit_millicores = {}\n", limit.get()));
    }
    if let OptionalLimit::Limited(limit) = manifest.storage_limit() {
        output.push_str(&format!("storage_limit_bytes = {}\n", limit.get()));
    }
    output.push_str(&format!(
        "provided_services = {}\nrequired_dependencies = {}\ncapability_requests = {}\n[entrypoint]\n",
        array(&provided, false, "\n", false),
        array(&required, false, "\n", false),
        array(&capabilities, false, "\n", false)
    ));
    match manifest.entrypoint() {
        SourceEntrypoint::Native(value) => {
            output.push_str(&format!(
                "kind = \"native_symbol\"\ntarget = \"{}\"\n",
                value.as_str()
            ));
        }
        SourceEntrypoint::Linux(value) => {
            output.push_str(&format!(
                "kind = \"linux_executable\"\ntarget = \"{}\"\n",
                value.as_str()
            ));
        }
    }
    output
}
