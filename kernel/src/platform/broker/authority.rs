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

use crate::platform::device_tree::DeviceId;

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

    /// Derive a stable, `DeviceId`-based attachment id.
    ///
    /// PCI BDFs are packed into the low 32 bits and offset by one, giving an
    /// *injective* id over the whole BDF space — including 00:00.0 — while
    /// keeping tag bit 63 clear. Platform identifiers are hashed and tagged
    /// in bit 63 to stay disjoint. (R-17-1: the earlier `packed == 0 -> 1`
    /// remap collided 00:00.0 with 00:00.1.)
    pub fn from_device_id(id: DeviceId) -> Result<Self, TypeError> {
        match id {
            DeviceId::Pci(bdf) => {
                // (segment:16, bus:8, device:5, function:3) = 32 bits, +1:
                // non-zero and injective over all BDFs.
                let packed = (((bdf.segment() as u64) << 16)
                    | ((bdf.bus() as u64) << 8)
                    | ((bdf.device() as u64) << 3)
                    | (bdf.function() as u64))
                    + 1;
                Self::new(packed)
            }
            DeviceId::Platform { namespace, identifier } => {
                // Deterministic 64-bit hash of (namespace, identifier), then
                // tag the high bit to keep platform ids disjoint from PCI ids.
                let mut h = splitmix64(namespace as u64);
                h = splitmix64(h ^ identifier);
                Self::new(h | (1u64 << 63))
            }
        }
    }

    /// Raw value.
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Deterministic 64-bit splitmix64 finalizer, used to hash platform identifiers
/// into a compact `DeviceAttachmentId` without touching host state.
const fn splitmix64(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9e3779b97f4a7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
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

    /// Derive a stable, BDF-based device identity.
    ///
    /// PCI devices use namespace `0` and a packed BDF value. Platform devices
    /// use a non-zero namespace (`original_namespace + 1`) and `identifier + 1`
    /// as the value, preserving uniqueness without depending on manifest order.
    pub fn from_device_id(id: DeviceId) -> Result<Self, TypeError> {
        match id {
            DeviceId::Pci(bdf) => {
                let value = ((bdf.segment() as u64) << 32)
                    | ((bdf.bus() as u64) << 24)
                    | ((bdf.device() as u64) << 16)
                    | ((bdf.function() as u64) << 8);
                // (0,0,0,0) would produce value 0; map it to 1.
                Self::new(0, if value == 0 { 1 } else { value })
            }
            DeviceId::Platform { namespace, identifier } => {
                let ns = match (namespace as u64).checked_add(1) {
                    Some(v) => v,
                    None => return Err(TypeError::ZeroValue),
                };
                let value = match identifier.checked_add(1) {
                    Some(v) => v,
                    None => return Err(TypeError::ZeroValue),
                };
                Self::new(ns, value)
            }
        }
    }

    /// The identity namespace (`0` for PCI BDF-derived identities).
    pub const fn namespace(self) -> u64 {
        self.namespace
    }

    /// The identity value (packed BDF for PCI, `identifier + 1` for platform).
    pub const fn value(self) -> u64 {
        self.value
    }
}

/// One device attachment bound to a domain token.
///
/// F-9/F-10 extension over the sealed four-field shape: `generation` is
/// the DOMAIN's epoch — "domain X live at generation G", what a domain
/// binding must attest — and `attachment_epoch` is the per-device
/// attachment-cycle counter bumped by every clearing door
/// (`clear_dma_attachment` / `revoke_device` / `release_provisioned` /
/// `provision_device`'s re-provision dissolve), so a retired token can
/// never compare equal to a re-issued one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeviceAttachmentToken {
    id: DeviceAttachmentId,
    generation: DeviceAttachmentGeneration,
    attachment_epoch: DeviceAttachmentGeneration,
    domain: DmaDomainToken,
    device: DeviceIdentity,
}

impl DeviceAttachmentToken {
    /// Bind attachment id + domain generation + attachment epoch +
    /// domain token + device identity.
    pub const fn new(
        id: DeviceAttachmentId,
        generation: DeviceAttachmentGeneration,
        attachment_epoch: DeviceAttachmentGeneration,
        domain: DmaDomainToken,
        device: DeviceIdentity,
    ) -> Self {
        Self {
            id,
            generation,
            attachment_epoch,
            domain,
            device,
        }
    }
    /// The attachment id.
    pub const fn attachment_id(self) -> DeviceAttachmentId {
        self.id
    }

    /// The domain epoch this attachment attests (`domain.generation()`).
    pub const fn generation(self) -> DeviceAttachmentGeneration {
        self.generation
    }

    /// The device's attachment-cycle epoch — advanced on every
    /// clearing door (`clear_dma_attachment` / `revoke_device` /
    /// `release_provisioned` / `provision_device`'s dissolve).
    pub const fn attachment_epoch(self) -> DeviceAttachmentGeneration {
        self.attachment_epoch
    }

    /// The domain this attachment belongs to.
    pub const fn domain(self) -> DmaDomainToken {
        self.domain
    }

    /// The stable device identity bound to this attachment.
    pub const fn device_identity(self) -> DeviceIdentity {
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
            ranges: [None; MAX_RANGES],
        })
    }

    /// The attachment token bound into this authority.
    pub(crate) fn attachment_token(self) -> DeviceAttachmentToken {
        self.attachment
    }

    /// The domain token bound into this authority — the orphan-reclaim key
    /// for a refused attach's domain record (P34.6 / m-34-2): a re-open
    /// presents a fresh attachment token, so reclaim keys on the domain
    /// token that survives across attempts.
    #[cfg(any(feature = "iommu-program", test))]
    pub(crate) fn domain_token(self) -> DmaDomainToken {
        self.domain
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
        if permissions == DmaPermissions::PROHIBITED {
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
    ///
    /// A zero-permission request (`PROHIBITED`) is never authorizable: the
    /// empty set is a subset of every allowed range, so admitting it would
    /// let a syscall caller pass a no-access request through any grant.
    pub fn authorize(
        &self,
        iova: u64,
        len: u64,
        permissions: DmaPermissions,
    ) -> Result<DmaBufferKind, IntegrationError> {
        if len == 0 {
            return Err(IntegrationError::EmptyDescriptor);
        }
        if permissions == DmaPermissions::PROHIBITED {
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
