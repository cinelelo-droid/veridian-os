//! Canonical Binary Frame V3 encoding (CM-5C).

use super::v3_writer::{write_v3, SliceSinkV3};
use super::{CanonicalManifestV3, EncodeError};

/// Magic bytes identifying a Canonical Binary Frame V3.
pub const CANONICAL_BINARY_V3_MAGIC: [u8; 4] = *b"VCMF";

/// Canonical Binary V3 major version.
pub const CANONICAL_BINARY_V3_MAJOR: u8 = 3;

/// Canonical Binary V3 minor version.
pub const CANONICAL_BINARY_V3_MINOR: u8 = 0;

const HEADER_LEN: u16 = 8;
const MANIFEST_VERSION_LEN: u16 = 4;
const COMPONENT_ID_MAX: u16 = 2 + 128;
const COMPONENT_VERSION_MAX: u16 = 12 + 1 + 32;
const DISPLAY_MAX: u16 = 1 + 2 + 96;
const ARCH_LEN: u16 = 1;
const BACKEND_LEN: u16 = 1;
const MEMORY_MAX: u16 = 1 + 8;
const CPU_MAX: u16 = 1 + 4;
const STORAGE_MAX: u16 = 1 + 8;
const ENTRYPOINT_MAX: u16 = 1 + 2 + 192;
const PROVIDED_COUNT_LEN: u16 = 1;
const PROVIDED_ITEM_MAX: u16 = 2 + 128;
const REQUIRED_COUNT_LEN: u16 = 1;
const REQUIRED_ITEM_MAX: u16 = 1 + 2 + 128;
const CAPABILITY_COUNT_LEN: u16 = 1;
const SERVICE_CAPABILITY_MAX: u16 = 1 + 2 + 128 + 1;
const CAPABILITY_REQUEST_MAX: u16 = 32;

/// Maximum possible Canonical Binary V3 frame length.
pub const MAX_CANONICAL_BINARY_V3_LEN: u16 = 11_005;

const _: () = assert!(
    HEADER_LEN
        + MANIFEST_VERSION_LEN
        + COMPONENT_ID_MAX
        + COMPONENT_VERSION_MAX
        + DISPLAY_MAX
        + ARCH_LEN
        + BACKEND_LEN
        + MEMORY_MAX
        + CPU_MAX
        + STORAGE_MAX
        + ENTRYPOINT_MAX
        + PROVIDED_COUNT_LEN
        + 16 * PROVIDED_ITEM_MAX
        + REQUIRED_COUNT_LEN
        + 32 * REQUIRED_ITEM_MAX
        + CAPABILITY_COUNT_LEN
        + CAPABILITY_REQUEST_MAX * SERVICE_CAPABILITY_MAX
        == MAX_CANONICAL_BINARY_V3_LEN
);

/// Compute the exact encoded V3 frame length.
pub fn encoded_len_v3(manifest: &CanonicalManifestV3) -> u16 {
    let component_id_len = 2 + manifest.component_id().as_bytes().len() as u16;
    let version = manifest.component_version();
    let component_version_len = 12 + 1 + version.prerelease_bytes().len() as u16;
    let display_len = match manifest.display_name() {
        None => 1,
        Some(value) => 1 + 2 + value.as_bytes().len() as u16,
    };
    let limits = manifest.resource_limits();
    let memory_len = match limits.memory() {
        crate::component::types::OptionalLimit::Unspecified => 1,
        crate::component::types::OptionalLimit::Limited(_) => 1 + 8,
    };
    let cpu_len = match limits.cpu() {
        crate::component::types::OptionalLimit::Unspecified => 1,
        crate::component::types::OptionalLimit::Limited(_) => 1 + 4,
    };
    let storage_len = match limits.storage() {
        crate::component::types::OptionalLimit::Unspecified => 1,
        crate::component::types::OptionalLimit::Limited(_) => 1 + 8,
    };
    let entrypoint_target_len = match manifest.entrypoint() {
        super::CanonicalEntrypoint::Native(symbol) => symbol.as_bytes().len() as u16,
        super::CanonicalEntrypoint::LinuxGuest(path) => path.as_bytes().len() as u16,
    };
    let entrypoint_len = 1 + 2 + entrypoint_target_len;

    let dependencies = manifest.service_dependencies();
    let mut provided_len = PROVIDED_COUNT_LEN;
    let mut provided_index = 0u8;
    while provided_index < dependencies.provided_len() {
        if let Some(service) = dependencies.provided_at(provided_index) {
            provided_len += 2 + service.as_bytes().len() as u16;
        }
        provided_index += 1;
    }
    let mut required_len = REQUIRED_COUNT_LEN;
    let mut required_index = 0u8;
    while required_index < dependencies.required_len() {
        if let Some(dependency) = dependencies.required_at(required_index) {
            let bytes_len = match dependency {
                crate::component::types::DependencyId::Service(service) => {
                    service.as_bytes().len()
                }
                crate::component::types::DependencyId::Component(component) => {
                    component.as_bytes().len()
                }
            } as u16;
            required_len += 1 + 2 + bytes_len;
        }
        required_index += 1;
    }

    let mut capability_len = CAPABILITY_COUNT_LEN;
    let mut capability_index = 0u8;
    while capability_index < manifest.capability_requests().len() {
        if let Some(request) = manifest.capability_requests().get(capability_index) {
            capability_len += match request {
                crate::component::types::CapabilityRequest::Filesystem(_) => 3,
                crate::component::types::CapabilityRequest::Network(_) => 4,
                crate::component::types::CapabilityRequest::Device(_) => 3,
                crate::component::types::CapabilityRequest::Service(value) => {
                    1 + 2 + value.service_id().as_bytes().len() as u16 + 1
                }
                crate::component::types::CapabilityRequest::Compute(_) => 3,
            };
        }
        capability_index += 1;
    }

    HEADER_LEN
        + MANIFEST_VERSION_LEN
        + component_id_len
        + component_version_len
        + display_len
        + ARCH_LEN
        + BACKEND_LEN
        + memory_len
        + cpu_len
        + storage_len
        + entrypoint_len
        + provided_len
        + required_len
        + capability_len
}

/// Encode a canonical V3 manifest into a caller-owned buffer.
///
/// An undersized buffer is rejected before the first write. Success returns
/// exactly the frame prefix and leaves any tail bytes untouched.
pub fn encode_v3_into<'a>(
    manifest: &CanonicalManifestV3,
    output: &'a mut [u8],
) -> Result<&'a [u8], EncodeError> {
    let required = encoded_len_v3(manifest);
    let available_len = output.len();
    if available_len < required as usize {
        let (available, available_saturated) = if available_len > u32::MAX as usize {
            (u32::MAX, true)
        } else {
            (available_len as u32, false)
        };
        return Err(EncodeError::BufferTooSmall {
            required,
            available,
            available_saturated,
        });
    }

    let mut sink = SliceSinkV3::new(output);
    let written = write_v3(manifest, &mut sink);
    debug_assert_eq!(written, required);
    debug_assert_eq!(sink.position(), required as usize);
    Ok(sink.written())
}
