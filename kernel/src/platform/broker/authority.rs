//! Kernel-native DMA authority adapter types (Phase 2, MERGE-MAP M5).
//!
//! Type-level port of the cross-sandbox dependency surface that
//! `device-broker-core` consumes. Sources (sealed PHASE2_SANDBOX_BASELINE):
//!
//! - `dma-domain-types` @ veridian-dma-domain-sandbox 82cea5498371193527c5a23bf9c6393ea20f0b46
//!   (`non_zero_id!`/`generation!` shapes: `new` validates non-zero, `get`
//!   accessor; `DeviceAttachmentToken` groups id+generation+domain+identity)
//! - `veridian-virtio-dma-integration` @ same repo
//!   (`DmaDomainAuthority::new` binds memory-domain + domain token +
//!   attachment token and REJECTS a token/domain mismatch)
//! - `virtio-core::MemoryDomainId` @ veridian-virtio-core-sandbox 11b09fe335bf0b47ebd00b7849f95c634feb2f74
//!   (process-local non-wrapping atomic allocator starting at 1)
//!
//! Reduction documented in MERGE-MAP.md section 7: the sealed
//! `DmaDomainAuthority` also carries `ranges: [Option<AuthorityRange>; N]`
//! (guest-memory range triad from the DMA sandbox). The broker never populates
//! or reads ranges; the kernel adapter keeps an equal-length array of a local
//! `AuthorityRange` value type so capacity shape is preserved without porting
//! the DMA sandbox. No behavior, no hardware paths, no `unsafe`.

use core::fmt;
use core::sync::atomic::{AtomicU64, Ordering};

/// Type-construction errors (mirrors `dma_domain_types::TypeError`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeError {
    /// Zero is not a valid identifier/generation value.
    ZeroValue,
}

/// DMA domain identifier (non-zero; mirrors `DmaDomainId`).
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct DmaDomainId(u64);

impl DmaDomainId {
    /// Construct; zero is rejected.
    pub const fn new(value: u64) -> Result<Self, TypeError> {
        if value == 0 {
            Err(TypeError::ZeroValue)
        } else {
            Ok(Self(value))
        }
    }
    /// Raw value.
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// DMA domain generation counter (mirrors `DmaDomainGeneration`).
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct DmaDomainGeneration(u64);

impl DmaDomainGeneration {
    /// Initial generation (1).
    pub const fn initial() -> Self {
        Self(1)
    }
    /// Construct; zero is rejected.
    pub const fn new(value: u64) -> Result<Self, TypeError> {
        if value == 0 {
            Err(TypeError::ZeroValue)
        } else {
            Ok(Self(value))
        }
    }
    /// Raw value.
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Capability pair naming one DMA domain at one generation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DmaDomainToken {
    id: DmaDomainId,
    generation: DmaDomainGeneration,
}

impl DmaDomainToken {
    /// Bind id + generation.
    pub const fn new(id: DmaDomainId, generation: DmaDomainGeneration) -> Self {
        Self { id, generation }
    }
    /// The domain id.
    pub const fn id(self) -> DmaDomainId {
        self.id
    }
    /// The generation.
    pub const fn generation(self) -> DmaDomainGeneration {
        self.generation
    }
}

/// Device attachment identifier (non-zero; mirrors `DeviceAttachmentId`).
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct DeviceAttachmentId(u64);

impl DeviceAttachmentId {
    /// Construct; zero is rejected.
    pub const fn new(value: u64) -> Result<Self, TypeError> {
        if value == 0 {
            Err(TypeError::ZeroValue)
        } else {
            Ok(Self(value))
        }
    }
    /// Raw value.
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Device attachment generation (mirrors `DeviceAttachmentGeneration`).
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct DeviceAttachmentGeneration(u64);

impl DeviceAttachmentGeneration {
    /// Initial generation (1).
    pub const fn initial() -> Self {
        Self(1)
    }
    /// Construct; zero is rejected.
    pub const fn new(value: u64) -> Result<Self, TypeError> {
        if value == 0 {
            Err(TypeError::ZeroValue)
        } else {
            Ok(Self(value))
        }
    }
    /// Raw value.
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Stable device identity (namespaced, non-zero value; mirrors `DeviceIdentity`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeviceIdentity {
    namespace: u64,
    value: u64,
}

impl DeviceIdentity {
    /// Construct; a zero value is rejected.
    pub const fn new(namespace: u64, value: u64) -> Result<Self, TypeError> {
        if value == 0 {
            Err(TypeError::ZeroValue)
        } else {
            Ok(Self { namespace, value })
        }
    }

    /// Firmware/namespace discriminator.
    pub const fn namespace(self) -> u64 {
        self.namespace
    }

    /// Identity within the namespace.
    pub const fn value(self) -> u64 {
        self.value
    }
}

/// Firmware-neutral PCI location bound to an authority at provisioning time.
///
/// The broker fills this from the platform manifest; no ring-3 address ever
/// selects a device. The IOMMU layer converts it to its own `Bdf` type only
/// after the authority/attachment pair has been validated.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DmaDeviceLocation {
    pub segment: u16,
    pub bus: u8,
    pub device: u8,
    pub function: u8,
}

impl DmaDeviceLocation {
    pub const fn new(segment: u16, bus: u8, device: u8, function: u8) -> Self {
        Self {
            segment,
            bus,
            device,
            function,
        }
    }
}

/// One device attachment bound to a domain token.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeviceAttachmentToken {
    id: DeviceAttachmentId,
    generation: DeviceAttachmentGeneration,
    domain: DmaDomainToken,
    device: DeviceIdentity,
}

impl DeviceAttachmentToken {
    /// Bind attachment id + generation + domain token + device identity.
    pub const fn new(
        id: DeviceAttachmentId,
        generation: DeviceAttachmentGeneration,
        domain: DmaDomainToken,
        device: DeviceIdentity,
    ) -> Self {
        Self {
            id,
            generation,
            domain,
            device,
        }
    }
    /// The domain this attachment belongs to.
    pub const fn domain(self) -> DmaDomainToken {
        self.domain
    }

    /// Attachment identifier.
    pub const fn id(self) -> DeviceAttachmentId {
        self.id
    }

    /// Attachment generation.
    pub const fn generation(self) -> DeviceAttachmentGeneration {
        self.generation
    }

    /// The attached device identity.
    pub const fn device(self) -> DeviceIdentity {
        self.device
    }
}

/// Opaque guest address-space domain id (mirrors `virtio_core::MemoryDomainId`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct MemoryDomainId(u64);

/// Allocator exhaustion (never hit in practice; u64 non-wrapping).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryDomainExhausted;

/// Process-local, non-wrapping domain-id allocator (starts at 1, as sealed).
static NEXT_MEMORY_DOMAIN_ID: AtomicU64 = AtomicU64::new(1);

impl MemoryDomainId {
    /// Allocate a fresh non-wrapping domain id.
    pub fn allocate() -> Result<Self, MemoryDomainExhausted> {
        loop {
            let cur = NEXT_MEMORY_DOMAIN_ID.load(Ordering::Relaxed);
            if cur == u64::MAX {
                return Err(MemoryDomainExhausted);
            }
            match NEXT_MEMORY_DOMAIN_ID.compare_exchange_weak(
                cur,
                cur + 1,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return Ok(Self(cur)),
                Err(_) => continue,
            }
        }
    }

    /// Raw value for diagnostics only (not a capability).
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Integration errors exercised on the authority path (mirrors the relevant
/// `IntegrationError` variants).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegrationError {
    /// The device attachment does not belong to the supplied domain token.
    AuthorityDomainMismatch,
    /// A requested range has zero length.
    EmptyDescriptor,
    /// An address/length addition overflowed.
    RangeOverflow,
    /// A requested range is outside every authority range.
    RangeNotAuthorized,
    /// A requested range asks for broader access than its range grants.
    PermissionDenied,
    /// An authority range overlaps an existing authority range.
    AuthorityRangeOverlap,
    /// The authority range table is full.
    RangeCapacityExhausted,
}

/// The backing class selected by the DMA authority for a range.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DmaBufferKind {
    /// Directly pinned guest pages.
    Pinned,
    /// A bounded bounce allocation selected by the authority.
    Bounce,
}

/// Device-facing permission set (mirrors `dma_domain_types::DmaPermissions`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DmaPermissions {
    /// Device-readable.
    pub read: bool,
    /// Device-writable.
    pub write: bool,
}

impl DmaPermissions {
    /// No access.
    pub const PROHIBITED: Self = Self {
        read: false,
        write: false,
    };
    /// Read-only device access.
    pub const DEVICE_READ: Self = Self {
        read: true,
        write: false,
    };
    /// Write-only device access.
    pub const DEVICE_WRITE: Self = Self {
        read: false,
        write: true,
    };

    /// Whether `self` grants at least the access requested by `other`.
    pub const fn contains(self, other: Self) -> bool {
        (!other.read || self.read) && (!other.write || self.write)
    }

    /// Whether no device access is granted.
    pub const fn is_empty(self) -> bool {
        !self.read && !self.write
    }
}

/// One approved guest-memory range (mirrors the sealed `AuthorityRange`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AuthorityRange {
    /// Guest physical start.
    pub iova: u64,
    /// Range length in bytes.
    pub len: u64,
    /// Permissions granted to the device on this range.
    pub permissions: DmaPermissions,
    /// Backing class (pinned or bounce).
    pub kind: DmaBufferKind,
}

impl AuthorityRange {
    /// Exclusive end address; overflow is a typed error, never a wrap.
    pub fn end(self) -> Result<u64, IntegrationError> {
        self.iova
            .checked_add(self.len)
            .ok_or(IntegrationError::RangeOverflow)
    }

    /// Whether `[iova, iova + len)` is fully contained in this range.
    pub fn contains(self, iova: u64, len: u64) -> Result<bool, IntegrationError> {
        let end = iova
            .checked_add(len)
            .ok_or(IntegrationError::RangeOverflow)?;
        let self_end = self.end()?;
        Ok(self.iova <= iova && end <= self_end)
    }

    /// Whether `[iova, iova + len)` overlaps this range.
    pub fn overlaps(self, iova: u64, len: u64) -> Result<bool, IntegrationError> {
        let end = iova
            .checked_add(len)
            .ok_or(IntegrationError::RangeOverflow)?;
        let self_end = self.end()?;
        Ok(iova < self_end && self.iova < end)
    }
}

/// A copyable authority binding for one DMA domain and one device attachment.
///
/// Contains no host pointer and never dereferences an address: it is pure
/// capability data. The kernel IOMMU remains dry-run; nothing here programs
/// hardware.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct DmaDomainAuthority<const MAX_RANGES: usize> {
    memory_domain: MemoryDomainId,
    domain: DmaDomainToken,
    attachment: DeviceAttachmentToken,
    /// Kernel provisioning hint binding this authority to the physical device
    /// this grant was issued for. It is never derived from an address supplied
    /// by a ring-3 caller; the broker fills it from the platform manifest.
    device_location: Option<DmaDeviceLocation>,
    ranges: [Option<AuthorityRange>; MAX_RANGES],
}

impl<const MAX_RANGES: usize> fmt::Debug for DmaDomainAuthority<MAX_RANGES> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DmaDomainAuthority")
            .field("memory_domain", &self.memory_domain)
            .field("domain", &self.domain)
            .field("attachment", &self.attachment)
            .field("range_count", &self.ranges.iter().flatten().count())
            .finish_non_exhaustive()
    }
}

impl<const MAX_RANGES: usize> DmaDomainAuthority<MAX_RANGES> {
    /// Bind one memory domain to a core-issued DMA domain/attachment.
    ///
    /// Rejects an attachment that belongs to a different domain token
    /// (fail-closed, as sealed).
    pub(crate) fn new(
        memory_domain: MemoryDomainId,
        domain: DmaDomainToken,
        attachment: DeviceAttachmentToken,
    ) -> Result<Self, IntegrationError> {
        if domain != attachment.domain() {
            return Err(IntegrationError::AuthorityDomainMismatch);
        }
        Ok(Self {
            memory_domain,
            domain,
            attachment,
            device_location: None,
            ranges: [None; MAX_RANGES],
        })
    }

    /// Bind the kernel-selected PCI location this authority was issued for.
    ///
    /// This is a provisioning surface, not a client-controlled setter: the
    /// broker derives the BDF from the platform manifest, and the IOMMU
    /// attach gate refuses an authority without a matching binding.
    pub fn bind_device_location(
        &mut self,
        location: DmaDeviceLocation,
    ) -> Result<(), IntegrationError> {
        if self.device_location.is_some() {
            return Err(IntegrationError::AuthorityDomainMismatch);
        }
        self.device_location = Some(location);
        Ok(())
    }

    /// The broker-bound PCI location, when one was recorded.
    pub const fn device_location(&self) -> Option<DmaDeviceLocation> {
        self.device_location
    }

    /// The memory-domain id this authority was issued against.
    pub const fn memory_domain(&self) -> MemoryDomainId {
        self.memory_domain
    }

    /// The bound DMA-domain token.
    pub const fn domain_token(&self) -> DmaDomainToken {
        self.domain
    }

    /// The bound device attachment token.
    pub const fn attachment_token(&self) -> DeviceAttachmentToken {
        self.attachment
    }

    /// Number of approved ranges currently held.
    pub fn range_count(&self) -> usize {
        self.ranges.iter().flatten().count()
    }

    #[cfg(not(target_os = "none"))]
    pub fn new_for_test(
        memory_domain: MemoryDomainId,
        domain: DmaDomainToken,
        attachment: DeviceAttachmentToken,
    ) -> Result<Self, IntegrationError> {
        Self::new(memory_domain, domain, attachment)
    }

    /// Add one non-overlapping, permission-bounded approved range.
    ///
    /// Rejects empty ranges, prohibited permissions, overlap with a prior
    /// range, and a full table (all fail-closed, as sealed).
    pub fn add_range(
        &mut self,
        iova: u64,
        len: u64,
        permissions: DmaPermissions,
        kind: DmaBufferKind,
    ) -> Result<(), IntegrationError> {
        if len == 0 {
            return Err(IntegrationError::EmptyDescriptor);
        }
        if permissions.is_empty() {
            return Err(IntegrationError::PermissionDenied);
        }
        iova.checked_add(len)
            .ok_or(IntegrationError::RangeOverflow)?;
        for prior in self.ranges.iter().flatten() {
            if prior.overlaps(iova, len)? {
                return Err(IntegrationError::AuthorityRangeOverlap);
            }
        }
        let slot = self
            .ranges
            .iter_mut()
            .find(|entry| entry.is_none())
            .ok_or(IntegrationError::RangeCapacityExhausted)?;
        *slot = Some(AuthorityRange {
            iova,
            len,
            permissions,
            kind,
        });
        Ok(())
    }

    /// Authorize a request range against the approved ranges.
    ///
    /// Returns the backing kind (pinned or bounce) for a request that is
    /// contained in an approved range with sufficient permissions, or a typed
    /// rejection (`RangeNotAuthorized` when no range contains it;
    /// `PermissionDenied` when contained but the permissions are insufficient).
    pub fn authorize(
        &self,
        iova: u64,
        len: u64,
        permissions: DmaPermissions,
    ) -> Result<DmaBufferKind, IntegrationError> {
        if len == 0 {
            return Err(IntegrationError::EmptyDescriptor);
        }
        // AUD-050: "no bits requested" is not a subset relation that can grant
        // authority. A zero-permission request must never yield a mapping.
        if permissions.is_empty() {
            return Err(IntegrationError::PermissionDenied);
        }
        iova.checked_add(len)
            .ok_or(IntegrationError::RangeOverflow)?;
        let mut matched = false;
        for allowed in self.ranges.iter().flatten() {
            if allowed.contains(iova, len)? {
                matched = true;
                if allowed.permissions.contains(permissions) {
                    return Ok(allowed.kind);
                }
            }
        }
        if matched {
            Err(IntegrationError::PermissionDenied)
        } else {
            Err(IntegrationError::RangeNotAuthorized)
        }
    }
}
