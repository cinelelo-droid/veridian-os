//! Independent CM-6C frame inspector (test-only).
//!
//! This parser interprets the Canonical Update Assessment Binary Frame V1 bytes
//! directly. It does NOT call `encode_update_assessment_v1_into`,
//! `write_update_assessment_v1`, `encoded_len_update_assessment_v1`, or
//! `fingerprint_update_assessment_v1`. It re-derives the normative tags and
//! bounds independently and rejects every malformed shape the campaigns use.
//!
//! Host-only collections are intentionally used here; this is not production.

use crate::component_manifest_types::{
    AcceleratorClass, CapabilityRequest, ComponentId, ComputeAccess, ComputeCapabilityRequest,
    DependencyId, DeviceAccess, DeviceCapabilityRequest, DeviceClass, FilesystemAccess,
    FilesystemCapabilityRequest, FilesystemScope, NetworkCapabilityRequest, NetworkOperation,
    NetworkProtocol, NetworkScope, ServiceCapabilityRequest, ServiceId, ServiceOperation,
};

/// Maximum items per provided set section.
pub const MAX_PROVIDED_PER_SECTION: usize = 16;
/// Maximum items per required set section.
pub const MAX_REQUIRED_PER_SECTION: usize = 32;
/// Maximum items per capability set section.
pub const MAX_CAPABILITY_PER_SECTION: usize = 32;
/// Maximum changed-kind count.
pub const MAX_CHANGED_KINDS: usize = 11;

/// Reasons the inspector rejects a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InspectError {
    /// Fewer bytes than the header itself.
    HeaderTruncated,
    /// Magic is not `VCUA`.
    WrongMagic,
    /// Major version is not 1.
    WrongMajor,
    /// Minor version is not 0.
    WrongMinor,
    /// Declared total length exceeds the provided buffer.
    TotalLenTooLarge,
    /// Declared total length is smaller than the provided buffer.
    TotalLenTooSmall,
    /// A section ran past the declared frame end.
    Truncated,
    /// An optional presence tag was not 0 or 1.
    InvalidPresenceTag,
    /// An architecture tag was outside 1..=3.
    InvalidArchitectureTag,
    /// A backend tag was outside 1..=2.
    InvalidBackendTag,
    /// An entrypoint tag was outside 1..=2.
    InvalidEntrypointTag,
    /// A version-relation tag was outside 1..=3.
    InvalidVersionRelation,
    /// A resource-relation tag was outside 1..=5.
    InvalidResourceRelation,
    /// Changed-kind count exceeds 11.
    ChangedCountTooBig,
    /// A changed-kind tag was outside 1..=11.
    InvalidChangedKindTag,
    /// A changed-kind tag repeated.
    DuplicateChangedKind,
    /// Changed-kind tags were not in strict normative (ascending) order.
    NonNormativeChangedOrder,
    /// A provided/set count exceeded its section maximum.
    CountAboveMax,
    /// A dependency tag was not 1 or 2.
    InvalidDependencyTag,
    /// A capability class tag was outside 1..=5.
    InvalidCapabilityClass,
    /// A capability qualifier tag was out of range.
    InvalidQualifierTag,
    /// Reserved fact-flag bits 9..15 were nonzero.
    ReservedFactBitsNonzero,
    /// An ID byte sequence was not a valid canonical identifier.
    InvalidId,
    /// Bytes remained after the last normative field.
    TrailingBytes,
}

/// A decoded component version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InspectedVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    pub prerelease: Vec<u8>,
}

/// A decoded entrypoint (tag + raw target bytes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InspectedEntrypoint {
    pub tag: u8,
    pub target: Vec<u8>,
}

/// The fully parsed assessment frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InspectedAssessment {
    pub total_len: u16,
    pub before_manifest_version: (u16, u16),
    pub after_manifest_version: (u16, u16),
    pub component_id: Vec<u8>,
    pub before_version: InspectedVersion,
    pub before_fingerprint: [u8; 32],
    pub after_version: InspectedVersion,
    pub after_fingerprint: [u8; 32],
    pub before_display: Option<Vec<u8>>,
    pub after_display: Option<Vec<u8>>,
    pub before_architecture: u8,
    pub after_architecture: u8,
    pub before_backend: u8,
    pub after_backend: u8,
    pub before_memory: Option<u64>,
    pub after_memory: Option<u64>,
    pub before_cpu: Option<u32>,
    pub after_cpu: Option<u32>,
    pub before_storage: Option<u64>,
    pub after_storage: Option<u64>,
    pub before_entrypoint: InspectedEntrypoint,
    pub after_entrypoint: InspectedEntrypoint,
    pub version_relation: u8,
    pub resource_relations: [u8; 3],
    pub changed_kinds: Vec<u8>,
    pub provided_added: Vec<ServiceId>,
    pub provided_removed: Vec<ServiceId>,
    pub required_added: Vec<DependencyId>,
    pub required_removed: Vec<DependencyId>,
    pub capability_added: Vec<CapabilityRequest>,
    pub capability_removed: Vec<CapabilityRequest>,
    pub facts_flags: u16,
}

struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
    end: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8], end: usize) -> Self {
        Self { bytes, pos: 0, end }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], InspectError> {
        if self.pos + n > self.end {
            return Err(InspectError::Truncated);
        }
        let slice = &self.bytes[self.pos..self.pos + n];
        self.pos += n;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, InspectError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, InspectError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32, InspectError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u64(&mut self) -> Result<u64, InspectError> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn id_bytes(&mut self) -> Result<Vec<u8>, InspectError> {
        let len = self.u16()? as usize;
        Ok(self.take(len)?.to_vec())
    }
}

fn decode_service(bytes: &[u8]) -> Result<ServiceId, InspectError> {
    let text = core::str::from_utf8(bytes).map_err(|_| InspectError::InvalidId)?;
    ServiceId::new(text).map_err(|_| InspectError::InvalidId)
}

fn decode_component(bytes: &[u8]) -> Result<ComponentId, InspectError> {
    let text = core::str::from_utf8(bytes).map_err(|_| InspectError::InvalidId)?;
    ComponentId::new(text).map_err(|_| InspectError::InvalidId)
}

fn decode_version(c: &mut Cursor<'_>) -> Result<InspectedVersion, InspectError> {
    let major = c.u32()?;
    let minor = c.u32()?;
    let patch = c.u32()?;
    let plen = c.u8()? as usize;
    let prerelease = c.take(plen)?.to_vec();
    Ok(InspectedVersion {
        major,
        minor,
        patch,
        prerelease,
    })
}

fn decode_display(c: &mut Cursor<'_>) -> Result<Option<Vec<u8>>, InspectError> {
    match c.u8()? {
        0 => Ok(None),
        1 => Ok(Some(c.id_bytes()?)),
        _ => Err(InspectError::InvalidPresenceTag),
    }
}

fn decode_arch(c: &mut Cursor<'_>) -> Result<u8, InspectError> {
    let tag = c.u8()?;
    if (1..=3).contains(&tag) {
        Ok(tag)
    } else {
        Err(InspectError::InvalidArchitectureTag)
    }
}

fn decode_backend(c: &mut Cursor<'_>) -> Result<u8, InspectError> {
    let tag = c.u8()?;
    if (1..=2).contains(&tag) {
        Ok(tag)
    } else {
        Err(InspectError::InvalidBackendTag)
    }
}

fn decode_byte_limit(c: &mut Cursor<'_>) -> Result<Option<u64>, InspectError> {
    match c.u8()? {
        0 => Ok(None),
        1 => Ok(Some(c.u64()?)),
        _ => Err(InspectError::InvalidPresenceTag),
    }
}

fn decode_cpu_limit(c: &mut Cursor<'_>) -> Result<Option<u32>, InspectError> {
    match c.u8()? {
        0 => Ok(None),
        1 => Ok(Some(c.u32()?)),
        _ => Err(InspectError::InvalidPresenceTag),
    }
}

fn decode_entrypoint(c: &mut Cursor<'_>) -> Result<InspectedEntrypoint, InspectError> {
    let tag = c.u8()?;
    if !(1..=2).contains(&tag) {
        return Err(InspectError::InvalidEntrypointTag);
    }
    let target = c.id_bytes()?;
    Ok(InspectedEntrypoint { tag, target })
}

fn decode_version_relation(c: &mut Cursor<'_>) -> Result<u8, InspectError> {
    let tag = c.u8()?;
    if (1..=3).contains(&tag) {
        Ok(tag)
    } else {
        Err(InspectError::InvalidVersionRelation)
    }
}

fn decode_resource_relation(c: &mut Cursor<'_>) -> Result<u8, InspectError> {
    let tag = c.u8()?;
    if (1..=5).contains(&tag) {
        Ok(tag)
    } else {
        Err(InspectError::InvalidResourceRelation)
    }
}

fn decode_changed_kinds(c: &mut Cursor<'_>) -> Result<Vec<u8>, InspectError> {
    let count = c.u8()? as usize;
    if count > MAX_CHANGED_KINDS {
        return Err(InspectError::ChangedCountTooBig);
    }
    let mut kinds = Vec::with_capacity(count);
    let mut previous = 0u8;
    for _ in 0..count {
        let tag = c.u8()?;
        if !(1..=11).contains(&tag) {
            return Err(InspectError::InvalidChangedKindTag);
        }
        if tag == previous {
            return Err(InspectError::DuplicateChangedKind);
        }
        if tag < previous {
            return Err(InspectError::NonNormativeChangedOrder);
        }
        previous = tag;
        kinds.push(tag);
    }
    Ok(kinds)
}

fn decode_provided_section(c: &mut Cursor<'_>) -> Result<Vec<ServiceId>, InspectError> {
    let count = c.u8()? as usize;
    if count > MAX_PROVIDED_PER_SECTION {
        return Err(InspectError::CountAboveMax);
    }
    let mut items = Vec::with_capacity(count);
    for _ in 0..count {
        let bytes = c.id_bytes()?;
        items.push(decode_service(&bytes)?);
    }
    Ok(items)
}

fn decode_required_section(c: &mut Cursor<'_>) -> Result<Vec<DependencyId>, InspectError> {
    let count = c.u8()? as usize;
    if count > MAX_REQUIRED_PER_SECTION {
        return Err(InspectError::CountAboveMax);
    }
    let mut items = Vec::with_capacity(count);
    for _ in 0..count {
        let tag = c.u8()?;
        let bytes = c.id_bytes()?;
        let dependency = match tag {
            1 => DependencyId::Service(decode_service(&bytes)?),
            2 => DependencyId::Component(decode_component(&bytes)?),
            _ => return Err(InspectError::InvalidDependencyTag),
        };
        items.push(dependency);
    }
    Ok(items)
}

fn decode_capability_section(c: &mut Cursor<'_>) -> Result<Vec<CapabilityRequest>, InspectError> {
    let count = c.u8()? as usize;
    if count > MAX_CAPABILITY_PER_SECTION {
        return Err(InspectError::CountAboveMax);
    }
    let mut items = Vec::with_capacity(count);
    for _ in 0..count {
        items.push(decode_capability(c)?);
    }
    Ok(items)
}

fn decode_capability(c: &mut Cursor<'_>) -> Result<CapabilityRequest, InspectError> {
    let class = c.u8()?;
    match class {
        1 => {
            let scope = match c.u8()? {
                1 => FilesystemScope::ComponentData,
                2 => FilesystemScope::ComponentCache,
                3 => FilesystemScope::Temporary,
                4 => FilesystemScope::SharedData,
                _ => return Err(InspectError::InvalidQualifierTag),
            };
            let access = match c.u8()? {
                1 => FilesystemAccess::ReadOnly,
                2 => FilesystemAccess::ReadWrite,
                _ => return Err(InspectError::InvalidQualifierTag),
            };
            Ok(CapabilityRequest::Filesystem(
                FilesystemCapabilityRequest::new(scope, access),
            ))
        }
        2 => {
            let scope = match c.u8()? {
                1 => NetworkScope::Loopback,
                2 => NetworkScope::LocalNetwork,
                3 => NetworkScope::Internet,
                _ => return Err(InspectError::InvalidQualifierTag),
            };
            let protocol = match c.u8()? {
                1 => NetworkProtocol::Tcp,
                2 => NetworkProtocol::Udp,
                _ => return Err(InspectError::InvalidQualifierTag),
            };
            let operation = match c.u8()? {
                1 => NetworkOperation::Connect,
                2 => NetworkOperation::Listen,
                _ => return Err(InspectError::InvalidQualifierTag),
            };
            Ok(CapabilityRequest::Network(NetworkCapabilityRequest::new(
                scope, protocol, operation,
            )))
        }
        3 => {
            let device_class = match c.u8()? {
                1 => DeviceClass::Display,
                2 => DeviceClass::HumanInput,
                3 => DeviceClass::AudioInput,
                4 => DeviceClass::AudioOutput,
                5 => DeviceClass::Camera,
                6 => DeviceClass::RemovableStorage,
                _ => return Err(InspectError::InvalidQualifierTag),
            };
            let access = match c.u8()? {
                1 => DeviceAccess::Shared,
                2 => DeviceAccess::Exclusive,
                _ => return Err(InspectError::InvalidQualifierTag),
            };
            Ok(CapabilityRequest::Device(DeviceCapabilityRequest::new(
                device_class,
                access,
            )))
        }
        4 => {
            let bytes = c.id_bytes()?;
            let service_id = decode_service(&bytes)?;
            let operation = match c.u8()? {
                1 => ServiceOperation::Invoke,
                2 => ServiceOperation::Subscribe,
                _ => return Err(InspectError::InvalidQualifierTag),
            };
            Ok(CapabilityRequest::Service(ServiceCapabilityRequest::new(
                service_id, operation,
            )))
        }
        5 => {
            let accelerator = match c.u8()? {
                1 => AcceleratorClass::Gpu,
                2 => AcceleratorClass::Npu,
                3 => AcceleratorClass::Dsp,
                _ => return Err(InspectError::InvalidQualifierTag),
            };
            let access = match c.u8()? {
                1 => ComputeAccess::Shared,
                2 => ComputeAccess::Exclusive,
                _ => return Err(InspectError::InvalidQualifierTag),
            };
            Ok(CapabilityRequest::Compute(ComputeCapabilityRequest::new(
                accelerator,
                access,
            )))
        }
        _ => Err(InspectError::InvalidCapabilityClass),
    }
}

/// Independently parse and validate an assessment frame.
pub fn inspect(bytes: &[u8]) -> Result<InspectedAssessment, InspectError> {
    if bytes.len() < 8 {
        return Err(InspectError::HeaderTruncated);
    }
    if &bytes[0..4] != b"VCUA" {
        return Err(InspectError::WrongMagic);
    }
    if bytes[4] != 1 {
        return Err(InspectError::WrongMajor);
    }
    if bytes[5] != 0 {
        return Err(InspectError::WrongMinor);
    }
    let total_len = u16::from_le_bytes([bytes[6], bytes[7]]);
    if (total_len as usize) > bytes.len() {
        return Err(InspectError::TotalLenTooLarge);
    }
    if (total_len as usize) < bytes.len() {
        return Err(InspectError::TotalLenTooSmall);
    }

    let mut c = Cursor::new(bytes, total_len as usize);
    c.pos = 8;

    let before_manifest_version = (c.u16()?, c.u16()?);
    let after_manifest_version = (c.u16()?, c.u16()?);
    let component_id = c.id_bytes()?;
    let before_version = decode_version(&mut c)?;
    let before_fingerprint = fp(&mut c)?;
    let after_version = decode_version(&mut c)?;
    let after_fingerprint = fp(&mut c)?;
    let before_display = decode_display(&mut c)?;
    let after_display = decode_display(&mut c)?;
    let before_architecture = decode_arch(&mut c)?;
    let after_architecture = decode_arch(&mut c)?;
    let before_backend = decode_backend(&mut c)?;
    let after_backend = decode_backend(&mut c)?;
    let before_memory = decode_byte_limit(&mut c)?;
    let after_memory = decode_byte_limit(&mut c)?;
    let before_cpu = decode_cpu_limit(&mut c)?;
    let after_cpu = decode_cpu_limit(&mut c)?;
    let before_storage = decode_byte_limit(&mut c)?;
    let after_storage = decode_byte_limit(&mut c)?;
    let before_entrypoint = decode_entrypoint(&mut c)?;
    let after_entrypoint = decode_entrypoint(&mut c)?;
    let version_relation = decode_version_relation(&mut c)?;
    let memory_relation = decode_resource_relation(&mut c)?;
    let cpu_relation = decode_resource_relation(&mut c)?;
    let storage_relation = decode_resource_relation(&mut c)?;
    let changed_kinds = decode_changed_kinds(&mut c)?;
    let provided_added = decode_provided_section(&mut c)?;
    let provided_removed = decode_provided_section(&mut c)?;
    let required_added = decode_required_section(&mut c)?;
    let required_removed = decode_required_section(&mut c)?;
    let capability_added = decode_capability_section(&mut c)?;
    let capability_removed = decode_capability_section(&mut c)?;
    let facts_flags = c.u16()?;

    if facts_flags & 0xFE00 != 0 {
        return Err(InspectError::ReservedFactBitsNonzero);
    }
    if c.pos != total_len as usize {
        return Err(InspectError::TrailingBytes);
    }

    Ok(InspectedAssessment {
        total_len,
        before_manifest_version,
        after_manifest_version,
        component_id,
        before_version,
        before_fingerprint,
        after_version,
        after_fingerprint,
        before_display,
        after_display,
        before_architecture,
        after_architecture,
        before_backend,
        after_backend,
        before_memory,
        after_memory,
        before_cpu,
        after_cpu,
        before_storage,
        after_storage,
        before_entrypoint,
        after_entrypoint,
        version_relation,
        resource_relations: [memory_relation, cpu_relation, storage_relation],
        changed_kinds,
        provided_added,
        provided_removed,
        required_added,
        required_removed,
        capability_added,
        capability_removed,
        facts_flags,
    })
}

fn fp(c: &mut Cursor<'_>) -> Result<[u8; 32], InspectError> {
    let bytes = c.take(32)?;
    let mut out = [0u8; 32];
    out.copy_from_slice(bytes);
    Ok(out)
}
