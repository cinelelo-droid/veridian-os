#![allow(dead_code)]
//! Deterministic owned-part generators for the large CM-6C campaigns.
//!
//! Everything here is a pure function of a `u64` seed: no randomness, no
//! clocks, no I/O. Generators build `CanonicalManifestV3` through the real
//! source -> validate -> canonical pipeline.

use crate::component_manifest_canonical::{canonicalize_v3, CanonicalManifestV3};
use crate::component_manifest_types::{
    AcceleratorClass, Architecture, ByteCount, CapabilityRequest, CapabilityRequestDeclarations,
    ComponentId, ComponentVersion, ComputeAccess, ComputeCapabilityRequest, DependencyId,
    DeviceAccess, DeviceCapabilityRequest, DeviceClass, DisplayName, ExecutionBackend,
    FilesystemAccess, FilesystemCapabilityRequest, FilesystemScope, LinuxGuestExecutable,
    ManifestVersion, MilliCores, NativeSymbol, NetworkCapabilityRequest, NetworkOperation,
    NetworkProtocol, NetworkScope, OptionalLimit, ProvidedServiceDeclarations,
    RequiredDependencyDeclarations, ServiceDependencyDeclarations, ServiceId, SourceEntrypoint,
    SourceManifestV3, SourceManifestV3Parts,
};
use crate::component_manifest_validate::validate_manifest_v3;

/// Owned, growable counterpart of the borrowed `ManifestParts`.
#[derive(Clone, Debug)]
pub struct OwnedParts {
    pub id: String,
    pub version: (u32, u32, u32, Option<String>),
    pub display: Option<String>,
    pub architecture: Architecture,
    pub backend: ExecutionBackend,
    pub entrypoint: SourceEntrypoint,
    pub memory: OptionalLimit<ByteCount>,
    pub cpu: OptionalLimit<MilliCores>,
    pub storage: OptionalLimit<ByteCount>,
    pub provided: Vec<ServiceId>,
    pub required: Vec<DependencyId>,
    pub capabilities: Vec<CapabilityRequest>,
}

pub fn base_owned(id: &str) -> OwnedParts {
    OwnedParts {
        id: id.to_string(),
        version: (1, 0, 0, None),
        display: None,
        architecture: Architecture::X86_64,
        backend: ExecutionBackend::Native,
        entrypoint: SourceEntrypoint::Native(NativeSymbol::new("cm6c_entry").unwrap()),
        memory: OptionalLimit::Unspecified,
        cpu: OptionalLimit::Unspecified,
        storage: OptionalLimit::Unspecified,
        provided: Vec::new(),
        required: Vec::new(),
        capabilities: Vec::new(),
    }
}

pub fn canonical_owned(parts: &OwnedParts) -> CanonicalManifestV3 {
    let component_id = ComponentId::new(&parts.id).unwrap();
    let component_version = ComponentVersion::with_prerelease(
        parts.version.0,
        parts.version.1,
        parts.version.2,
        parts.version.3.as_deref(),
    )
    .unwrap();
    let source = SourceManifestV3::try_from_parts(SourceManifestV3Parts {
        manifest_version: ManifestVersion::new(3, 0).unwrap(),
        component_id,
        display_name: parts
            .display
            .as_deref()
            .map(|value| DisplayName::new(value).unwrap()),
        component_version,
        architecture: parts.architecture,
        execution_backend: parts.backend,
        entrypoint: parts.entrypoint,
        memory_limit: parts.memory,
        cpu_limit: parts.cpu,
        storage_limit: parts.storage,
        service_dependencies: ServiceDependencyDeclarations::new(
            ProvidedServiceDeclarations::try_from_slice(&parts.provided).unwrap(),
            RequiredDependencyDeclarations::try_from_slice(&parts.required).unwrap(),
        ),
        capability_requests: CapabilityRequestDeclarations::try_from_slice(&parts.capabilities)
            .unwrap(),
    })
    .unwrap();
    canonicalize_v3(&validate_manifest_v3(&source).unwrap())
}

/// A coherent capability vocabulary of 25 distinct requests.
///
/// Coherence means at most one access per filesystem scope, device class, and
/// accelerator class (the CM-5A redundancy/conflict rules), so ANY subset of
/// this vocabulary is itself a valid, conflict-free capability set.
pub fn vocab_capabilities() -> Vec<CapabilityRequest> {
    let mut out = Vec::new();
    // Filesystem: one access per scope (4).
    for scope in [
        FilesystemScope::ComponentData,
        FilesystemScope::ComponentCache,
        FilesystemScope::Temporary,
        FilesystemScope::SharedData,
    ] {
        out.push(CapabilityRequest::Filesystem(
            FilesystemCapabilityRequest::new(scope, FilesystemAccess::ReadOnly),
        ));
    }
    // Network: all scope/protocol/operation combinations (12).
    for scope in [
        NetworkScope::Loopback,
        NetworkScope::LocalNetwork,
        NetworkScope::Internet,
    ] {
        for protocol in [NetworkProtocol::Tcp, NetworkProtocol::Udp] {
            for operation in [NetworkOperation::Connect, NetworkOperation::Listen] {
                out.push(CapabilityRequest::Network(NetworkCapabilityRequest::new(
                    scope, protocol, operation,
                )));
            }
        }
    }
    // Device: one access per class (6).
    for class in [
        DeviceClass::Display,
        DeviceClass::HumanInput,
        DeviceClass::AudioInput,
        DeviceClass::AudioOutput,
        DeviceClass::Camera,
        DeviceClass::RemovableStorage,
    ] {
        out.push(CapabilityRequest::Device(DeviceCapabilityRequest::new(
            class,
            DeviceAccess::Shared,
        )));
    }
    // Compute: one access per accelerator (3).
    for accelerator in [
        AcceleratorClass::Gpu,
        AcceleratorClass::Npu,
        AcceleratorClass::Dsp,
    ] {
        out.push(CapabilityRequest::Compute(ComputeCapabilityRequest::new(
            accelerator,
            ComputeAccess::Shared,
        )));
    }
    out
}

fn service_id(tag: &str, index: u32) -> ServiceId {
    ServiceId::new(&format!("org.example.cm6c.{tag}.s{index:04}")).unwrap()
}

fn service_dep(tag: &str, index: u32) -> DependencyId {
    DependencyId::from_service(service_id(tag, index))
}

fn component_dep(tag: &str, index: u32) -> DependencyId {
    DependencyId::from_component(
        ComponentId::new(&format!("org.example.cm6c.{tag}.c{index:04}")).unwrap(),
    )
}

const ARCHS: [Architecture; 3] = [
    Architecture::X86_64,
    Architecture::Aarch64,
    Architecture::ArchitectureIndependent,
];

fn linux(tag: &str, index: u32) -> SourceEntrypoint {
    SourceEntrypoint::Linux(
        LinuxGuestExecutable::new(&format!("/opt/cm6c/{tag}/bin/exec{index:04}")).unwrap(),
    )
}

fn native(tag: &str, index: u32) -> SourceEntrypoint {
    SourceEntrypoint::Native(NativeSymbol::new(&format!("{tag}_entry_{index:04}")).unwrap())
}

/// Build a diverse same-component before/after pair from a seed.
///
/// The pair is identical when `seed == 0`; otherwise a deterministic subset of
/// dimensions differs, so semantic keys are unique across distinct seeds.
pub fn dynamic_pair(seed: u64) -> (OwnedParts, OwnedParts) {
    let id = "org.example.cm6c.dyn";
    let mut before = base_owned(id);
    let mut after = base_owned(id);

    // Component version varies with the seed (unique per seed).
    let major = ((seed % 900) + 1) as u32;
    let minor = ((seed / 900) % 900) as u32;
    let patch = ((seed / 810_000) % 900) as u32;
    before.version = (major, minor, patch, None);
    after.version = (major, minor, patch, None);

    let vocab = vocab_capabilities();

    // Dimension perturbations selected by seed bits.
    if seed & 0x1 != 0 {
        after.version.0 = major + 1; // version forward
    }
    if seed & 0x2 != 0 {
        after.display = Some(format!("Display {seed:08}"));
    }
    if seed & 0x4 != 0 {
        after.architecture = ARCHS[((seed >> 3) % 3) as usize];
        if after.architecture == before.architecture {
            after.architecture = ARCHS[((seed >> 3) + 1) as usize % 3];
        }
    }
    if seed & 0x8 != 0 {
        after.backend = ExecutionBackend::LinuxGuest;
        after.entrypoint = linux("after", (seed % 10_000) as u32);
    } else {
        after.entrypoint = native("after", (seed % 10_000) as u32);
        before.entrypoint = native("before", (seed % 10_000) as u32);
    }
    if seed & 0x10 != 0 {
        after.memory = OptionalLimit::Limited(ByteCount::new(1024 + seed % 1_000_000).unwrap());
    }
    if seed & 0x20 != 0 {
        after.cpu = OptionalLimit::Limited(MilliCores::new(100 + (seed % 3_000) as u32).unwrap());
    }
    if seed & 0x40 != 0 {
        after.storage = OptionalLimit::Limited(ByteCount::new(4096 + seed % 2_000_000).unwrap());
    }

    // Provided service deltas (bounded by 16).
    let provided_count = (seed % 5) as u32;
    for index in 0..provided_count {
        before.provided.push(service_id("prov", index));
    }
    for index in 0..provided_count {
        after.provided.push(service_id("prov", index + 1));
    }

    // Required dependency deltas (mix of kinds, bounded by 32).
    let required_count = (seed % 6) as u32;
    for index in 0..required_count {
        if index % 2 == 0 {
            before.required.push(service_dep("req", index));
        } else {
            before.required.push(component_dep("req", index));
        }
    }
    for index in 0..required_count {
        if index % 2 == 1 {
            after.required.push(service_dep("req", index + 1));
        } else {
            after.required.push(component_dep("req", index + 1));
        }
    }

    // Capability deltas drawn from the finite vocabulary.
    let cap_count = (seed % 7) as usize;
    let offset = ((seed >> 5) as usize) % vocab.len();
    for k in 0..cap_count {
        before.capabilities.push(vocab[(offset + k) % vocab.len()]);
    }
    let offset2 = (offset + 13) % vocab.len();
    for k in 0..cap_count {
        after.capabilities.push(vocab[(offset2 + k) % vocab.len()]);
    }

    (before, after)
}

/// A pair guaranteed to be non-identical (for directionality).
pub fn nonidentical_pair(seed: u64) -> (OwnedParts, OwnedParts) {
    let (mut before, mut after) = dynamic_pair(seed + 1);
    // Force at least a version difference so the pair is non-identical.
    after.version.0 = before.version.0 + 1;
    before.id = "org.example.cm6c.dir".to_string();
    after.id = "org.example.cm6c.dir".to_string();
    (before, after)
}

/// A pair with two distinct component identities (for identity mismatch).
pub fn mismatched_pair(seed: u64) -> (OwnedParts, OwnedParts) {
    let mut before = base_owned(&format!("org.example.cm6c.mismatch.a{seed:06}"));
    let mut after = base_owned(&format!("org.example.cm6c.mismatch.b{seed:06}"));
    before.version = (1 + (seed % 50) as u32, 0, 0, None);
    after.version = (1 + (seed % 50) as u32, 0, 0, None);
    (before, after)
}
