//! Private shared Canonical Binary V2 writer.
//!
//! The encoder and fingerprint both use this one normative field writer. The
//! sink is crate-private and exposes no public generic serialization API.

use crate::component::types::{Architecture, DependencyId, ExecutionBackend, OptionalLimit};

use super::{CanonicalEntrypoint, CanonicalManifestV2};

/// Private sink used by the V2 encoder and streaming fingerprint.
pub(crate) trait V2Sink {
    fn put(&mut self, bytes: &[u8]);
}

/// Caller-buffer sink. Capacity is established by the public encoder's global
/// preflight before this sink is constructed.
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

impl V2Sink for SliceSink<'_> {
    fn put(&mut self, bytes: &[u8]) {
        let end = self.position + bytes.len();
        self.output[self.position..end].copy_from_slice(bytes);
        self.position = end;
    }
}

/// Emit one Canonical Binary Frame V2 into the supplied private sink.
pub(crate) fn write_v2<S: V2Sink>(manifest: &CanonicalManifestV2, sink: &mut S) -> u16 {
    let required = super::encoded_len_v2(manifest);

    sink.put(&super::CANONICAL_BINARY_V2_MAGIC);
    sink.put(&[super::CANONICAL_BINARY_V2_MAJOR]);
    sink.put(&[super::CANONICAL_BINARY_V2_MINOR]);
    put_u16_le(sink, required);

    let version = manifest.manifest_version();
    put_u16_le(sink, version.major());
    put_u16_le(sink, version.minor());

    put_id(sink, manifest.component_id().as_bytes());

    let component_version = manifest.component_version();
    put_u32_le(sink, component_version.major());
    put_u32_le(sink, component_version.minor());
    put_u32_le(sink, component_version.patch());
    let prerelease_len = component_version
        .prerelease_bytes()
        .iter()
        .fold(0u8, |length, _| length.saturating_add(1));
    put_u8(sink, prerelease_len);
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

    required
}

fn put_u8<S: V2Sink>(sink: &mut S, value: u8) {
    sink.put(&[value]);
}

fn put_u16_le<S: V2Sink>(sink: &mut S, value: u16) {
    sink.put(&value.to_le_bytes());
}

fn put_u32_le<S: V2Sink>(sink: &mut S, value: u32) {
    sink.put(&value.to_le_bytes());
}

fn put_u64_le<S: V2Sink>(sink: &mut S, value: u64) {
    sink.put(&value.to_le_bytes());
}

fn put_id<S: V2Sink>(sink: &mut S, bytes: &[u8]) {
    put_u16_le(sink, bytes.len() as u16);
    sink.put(bytes);
}

fn put_byte_limit<S: V2Sink>(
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

fn put_cpu_limit<S: V2Sink>(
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
