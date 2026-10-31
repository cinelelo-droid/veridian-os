//! Private shared Canonical Binary V3 writer.
//!
//! The caller-buffer encoder and streaming fingerprint use the same field
//! writer, so there is one normative V3 layout and no second hash layout.

use crate::component::types::{
    Architecture, CapabilityRequest, DependencyId, ExecutionBackend, OptionalLimit,
};

use super::{CanonicalEntrypoint, CanonicalManifestV3};

pub(crate) trait V3Sink {
    fn put(&mut self, bytes: &[u8]);
}

pub(crate) struct SliceSinkV3<'a> {
    output: &'a mut [u8],
    position: usize,
}

impl<'a> SliceSinkV3<'a> {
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

impl V3Sink for SliceSinkV3<'_> {
    fn put(&mut self, bytes: &[u8]) {
        let end = self.position + bytes.len();
        self.output[self.position..end].copy_from_slice(bytes);
        self.position = end;
    }
}

pub(crate) fn write_v3<S: V3Sink>(manifest: &CanonicalManifestV3, sink: &mut S) -> u16 {
    let required = super::encoded_len_v3(manifest);

    sink.put(&super::CANONICAL_BINARY_V3_MAGIC);
    put_u8(sink, super::CANONICAL_BINARY_V3_MAJOR);
    put_u8(sink, super::CANONICAL_BINARY_V3_MINOR);
    put_u16_le(sink, required);

    let version = manifest.manifest_version();
    put_u16_le(sink, version.major());
    put_u16_le(sink, version.minor());

    put_id(sink, manifest.component_id().as_bytes());

    let component_version = manifest.component_version();
    put_u32_le(sink, component_version.major());
    put_u32_le(sink, component_version.minor());
    put_u32_le(sink, component_version.patch());
    put_u8(sink, component_version.prerelease_bytes().len() as u8);
    sink.put(component_version.prerelease_bytes());

    match manifest.display_name() {
        None => put_u8(sink, 0),
        Some(display_name) => {
            put_u8(sink, 1);
            put_id(sink, display_name.as_bytes());
        }
    }

    let architecture_tag = match manifest.architecture() {
        Architecture::X86_64 => 1,
        Architecture::Aarch64 => 2,
        Architecture::ArchitectureIndependent => 3,
    };
    put_u8(sink, architecture_tag);

    let backend_tag = match manifest.execution_backend() {
        ExecutionBackend::Native => 1,
        ExecutionBackend::LinuxGuest => 2,
    };
    put_u8(sink, backend_tag);

    let limits = manifest.resource_limits();
    put_byte_limit(sink, limits.memory());
    put_cpu_limit(sink, limits.cpu());
    put_byte_limit(sink, limits.storage());

    match manifest.entrypoint() {
        CanonicalEntrypoint::Native(symbol) => {
            put_u8(sink, 1);
            put_id(sink, symbol.as_bytes());
        }
        CanonicalEntrypoint::LinuxGuest(path) => {
            put_u8(sink, 2);
            put_id(sink, path.as_bytes());
        }
    }

    let dependencies = manifest.service_dependencies();
    put_u8(sink, dependencies.provided_len());
    let mut provided_index = 0u8;
    while provided_index < dependencies.provided_len() {
        if let Some(service) = dependencies.provided_at(provided_index) {
            put_id(sink, service.as_bytes());
        }
        provided_index += 1;
    }

    put_u8(sink, dependencies.required_len());
    let mut required_index = 0u8;
    while required_index < dependencies.required_len() {
        if let Some(dependency) = dependencies.required_at(required_index) {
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
        required_index += 1;
    }

    put_u8(sink, manifest.capability_requests().len());
    let mut capability_index = 0u8;
    while capability_index < manifest.capability_requests().len() {
        if let Some(request) = manifest.capability_requests().get(capability_index) {
            put_capability_request(sink, request);
        }
        capability_index += 1;
    }

    required
}

fn put_capability_request<S: V3Sink>(sink: &mut S, request: CapabilityRequest) {
    match request {
        CapabilityRequest::Filesystem(value) => {
            put_u8(sink, 1);
            put_u8(
                sink,
                match value.scope() {
                    crate::component::types::FilesystemScope::ComponentData => 1,
                    crate::component::types::FilesystemScope::ComponentCache => 2,
                    crate::component::types::FilesystemScope::Temporary => 3,
                    crate::component::types::FilesystemScope::SharedData => 4,
                },
            );
            put_u8(
                sink,
                match value.access() {
                    crate::component::types::FilesystemAccess::ReadOnly => 1,
                    crate::component::types::FilesystemAccess::ReadWrite => 2,
                },
            );
        }
        CapabilityRequest::Network(value) => {
            put_u8(sink, 2);
            put_u8(
                sink,
                match value.scope() {
                    crate::component::types::NetworkScope::Loopback => 1,
                    crate::component::types::NetworkScope::LocalNetwork => 2,
                    crate::component::types::NetworkScope::Internet => 3,
                },
            );
            put_u8(
                sink,
                match value.protocol() {
                    crate::component::types::NetworkProtocol::Tcp => 1,
                    crate::component::types::NetworkProtocol::Udp => 2,
                },
            );
            put_u8(
                sink,
                match value.operation() {
                    crate::component::types::NetworkOperation::Connect => 1,
                    crate::component::types::NetworkOperation::Listen => 2,
                },
            );
        }
        CapabilityRequest::Device(value) => {
            put_u8(sink, 3);
            put_u8(
                sink,
                match value.device_class() {
                    crate::component::types::DeviceClass::Display => 1,
                    crate::component::types::DeviceClass::HumanInput => 2,
                    crate::component::types::DeviceClass::AudioInput => 3,
                    crate::component::types::DeviceClass::AudioOutput => 4,
                    crate::component::types::DeviceClass::Camera => 5,
                    crate::component::types::DeviceClass::RemovableStorage => 6,
                },
            );
            put_u8(
                sink,
                match value.access() {
                    crate::component::types::DeviceAccess::Shared => 1,
                    crate::component::types::DeviceAccess::Exclusive => 2,
                },
            );
        }
        CapabilityRequest::Service(value) => {
            put_u8(sink, 4);
            put_id(sink, value.service_id().as_bytes());
            put_u8(
                sink,
                match value.operation() {
                    crate::component::types::ServiceOperation::Invoke => 1,
                    crate::component::types::ServiceOperation::Subscribe => 2,
                },
            );
        }
        CapabilityRequest::Compute(value) => {
            put_u8(sink, 5);
            put_u8(
                sink,
                match value.accelerator_class() {
                    crate::component::types::AcceleratorClass::Gpu => 1,
                    crate::component::types::AcceleratorClass::Npu => 2,
                    crate::component::types::AcceleratorClass::Dsp => 3,
                },
            );
            put_u8(
                sink,
                match value.access() {
                    crate::component::types::ComputeAccess::Shared => 1,
                    crate::component::types::ComputeAccess::Exclusive => 2,
                },
            );
        }
    }
}

fn put_u8<S: V3Sink>(sink: &mut S, value: u8) {
    sink.put(&[value]);
}

fn put_u16_le<S: V3Sink>(sink: &mut S, value: u16) {
    sink.put(&value.to_le_bytes());
}

fn put_u32_le<S: V3Sink>(sink: &mut S, value: u32) {
    sink.put(&value.to_le_bytes());
}

fn put_u64_le<S: V3Sink>(sink: &mut S, value: u64) {
    sink.put(&value.to_le_bytes());
}

fn put_id<S: V3Sink>(sink: &mut S, bytes: &[u8]) {
    put_u16_le(sink, bytes.len() as u16);
    sink.put(bytes);
}

fn put_byte_limit<S: V3Sink>(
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

fn put_cpu_limit<S: V3Sink>(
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
