//! In-memory DMA domain model, lifecycle, and handle generation.
//!
//! The authority gate and the lifecycle gate are pure: no `unsafe`, no MMIO,
//! no allocation. `IommuManager::map_iova` calls these methods before it
//! touches a page table, and the host harness exercises the same methods.

use heapless::Vec;

use crate::mm::address::{PAGE_SIZE, PhysAddr};
use crate::pci::device::Bdf;
use crate::platform::broker::authority::{
    DmaBufferKind, DmaDomainAuthority, DmaPermissions, IntegrationError,
};

use super::error::{IommuBackendKind, IommuError};

pub const MAX_DMA_MAPPINGS: usize = 4;
/// Maximum approved authority ranges per domain (mirrors the broker authority).
pub const MAX_AUTHORITY_RANGES: usize = 8;
/// Tables owned by one domain (root + intermediate levels + leaf tables).
pub const MAX_DOMAIN_TABLE_PAGES: usize = 32;

/// Fixed, bounded IOVA test window for the boot-time IOMMU self-test
/// (Step 9 PREP). Chosen high in the 48-bit IOVA space (≈1 TiB), far above
/// the low 4 GiB window real devices DMA within, and unreachable by any real
/// device because the self-test domain is never attached to a device. Bounded
/// to `SELFTEST_IOVA_PAGES` pages. Shared by the gated boot self-test and the
/// host mirror tests so the window can never drift.
pub const SELFTEST_IOVA_BASE: u64 = 0x0000_00F0_0000_0000;
pub const SELFTEST_IOVA_PAGES: u64 = 4;
pub const SELFTEST_IOVA_LEN: u64 = SELFTEST_IOVA_PAGES * PAGE_SIZE;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DmaDomainId(pub u16);

/// Opaque, generation-checked reference to a manager-owned domain.
///
/// `DmaDomainId` names the hardware DID slot and may be reused after
/// destruction; a handle is only accepted while `generation` still matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmaDomainHandle {
    id: DmaDomainId,
    generation: u32,
}

impl DmaDomainHandle {
    pub const fn id(self) -> DmaDomainId {
        self.id
    }

    pub const fn generation(self) -> u32 {
        self.generation
    }

    fn from_parts(id: DmaDomainId, generation: u32) -> Result<Self, IommuError> {
        if generation == 0 {
            return Err(IommuError::StaleDomainHandle);
        }
        Ok(Self { id, generation })
    }

    pub fn matches(self, domain: &DmaDomain) -> bool {
        self.id == domain.id && self.generation == domain.generation
    }
}

/// Allocates domain ids and monotonic generations. A destroyed slot may be
/// reused, but the new record always carries a fresh generation so every old
/// handle is rejected.
#[derive(Debug)]
pub struct DomainIdAllocator {
    next_id: u16,
    next_generation: u32,
}

impl DomainIdAllocator {
    pub const fn new() -> Self {
        Self {
            next_id: 0,
            next_generation: 1,
        }
    }

    pub fn allocate(
        &mut self,
        reusable: Option<DmaDomainId>,
    ) -> Result<DmaDomainHandle, IommuError> {
        let generation = self.next_generation;
        self.next_generation = generation.checked_add(1).ok_or(IommuError::CapacityFull)?;
        let id = match reusable {
            Some(id) => id,
            None => {
                let id = DmaDomainId(self.next_id);
                self.next_id = self
                    .next_id
                    .checked_add(1)
                    .ok_or(IommuError::CapacityFull)?;
                id
            }
        };
        DmaDomainHandle::from_parts(id, generation)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DmaDomainState {
    Blocked,
    ReadOnlyProbe,
    GuestCandidate,
}

/// Explicit lifecycle. `Revoked` is the linearization point after which no new
/// map may use the old authority. `InvalidationPending` means leaves are gone
/// but hardware completion is not yet proven. `Quarantined` retains every
/// resource because DMA might still be possible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainLifecycle {
    /// Allocated, not yet configured with an authority.
    Created,
    /// Authority bound; may be attached and accepts its first mapping.
    Configured,
    /// At least one mapping is installed; normal use.
    Active,
    /// New operations are refused; revocation/invalidation may proceed.
    Revoked,
    /// Leaves removed, hardware invalidation not yet confirmed.
    InvalidationPending,
    /// Invalidation could not be proven; tables/handles are retained.
    Quarantined,
    /// A programming/configuration failure; no new use.
    Failed,
    /// Hardware confirmed; owned tables released and the slot reusable.
    Destroyed,
}

impl DomainLifecycle {
    pub const fn accepts_map(self) -> bool {
        matches!(self, Self::Configured | Self::Active)
    }

    pub const fn accepts_unmap(self) -> bool {
        matches!(
            self,
            Self::Configured | Self::Active | Self::Revoked | Self::InvalidationPending
        )
    }

    pub const fn is_usable(self) -> bool {
        matches!(self, Self::Configured | Self::Active)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmaPerms {
    pub read: bool,
    pub write: bool,
}

impl DmaPerms {
    pub const fn is_empty(self) -> bool {
        !self.read && !self.write
    }

    /// Intel second-level entries cannot express write-only access; accepting
    /// it would silently grant reads. Reject it at the common gate.
    pub const fn is_supported(self) -> bool {
        self.read
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Iova(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hpa(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmaMapping {
    pub iova: Iova,
    pub hpa: Hpa,
    pub len: u64,
    pub perms: DmaPerms,
}

impl DmaMapping {
    pub fn iova_end(self) -> Result<u64, IommuError> {
        self.iova
            .0
            .checked_add(self.len)
            .ok_or(IommuError::AddressOverflow)
    }

    pub fn hpa_end(self) -> Result<u64, IommuError> {
        self.hpa
            .0
            .checked_add(self.len)
            .ok_or(IommuError::AddressOverflow)
    }

    pub fn overlaps_iova(self, iova: u64, len: u64) -> Result<bool, IommuError> {
        let end = iova.checked_add(len).ok_or(IommuError::AddressOverflow)?;
        let self_end = self.iova_end()?;
        Ok(iova < self_end && self.iova.0 < end)
    }

    pub fn overlaps_hpa(self, hpa: u64, len: u64) -> Result<bool, IommuError> {
        let end = hpa.checked_add(len).ok_or(IommuError::AddressOverflow)?;
        let self_end = self.hpa_end()?;
        Ok(hpa < self_end && self.hpa.0 < end)
    }
}

/// Typed rejection from the authority gate at the IOMMU boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorityRejection {
    /// No authority is bound to this domain.
    NotBound,
    /// The domain lifecycle does not accept new mappings.
    Lifecycle(DomainLifecycle),
    /// The request carries no access bits, or a permission the backend cannot
    /// express without widening it.
    InvalidPermissions,
    /// The bound authority rejected the request.
    Rejected(IntegrationError),
}

#[derive(Debug)]
pub struct DmaDomain {
    pub id: DmaDomainId,
    pub generation: u32,
    pub state: DmaDomainState,
    pub lifecycle: DomainLifecycle,
    pub second_level_root: Option<PhysAddr>,
    pub mappings: Vec<DmaMapping, MAX_DMA_MAPPINGS>,
    /// The broker-issued authority binding (None = not authorized to map).
    pub authority: Option<DmaDomainAuthority<MAX_AUTHORITY_RANGES>>,
    /// Backend family that owns `second_level_root`; set when managed.
    pub backend: Option<IommuBackendKind>,
    /// Device this domain was attached to. One authority = one device.
    pub attached_device: Option<Bdf>,
    /// Page-table pages owned by this domain (root + intermediates).
    pub table_pages: Vec<PhysAddr, MAX_DOMAIN_TABLE_PAGES>,
    /// True once a translation was installed or a context was programmed, so
    /// destruction knows a hardware invalidation is required even with an
    /// empty mapping table.
    pub hardware_active: bool,
}

impl DmaDomain {
    pub fn new(
        id: DmaDomainId,
        state: DmaDomainState,
        second_level_root: Option<PhysAddr>,
    ) -> Self {
        Self::with_generation(id, 1, state, second_level_root, None)
    }

    pub fn with_generation(
        id: DmaDomainId,
        generation: u32,
        state: DmaDomainState,
        second_level_root: Option<PhysAddr>,
        backend: Option<IommuBackendKind>,
    ) -> Self {
        Self {
            id,
            generation,
            state,
            lifecycle: DomainLifecycle::Created,
            second_level_root,
            mappings: Vec::new(),
            authority: None,
            backend,
            attached_device: None,
            table_pages: Vec::new(),
            hardware_active: false,
        }
    }

    pub fn handle(&self) -> Result<DmaDomainHandle, IommuError> {
        DmaDomainHandle::from_parts(self.id, self.generation)
    }

    pub fn record_table_page(&mut self, phys: PhysAddr) -> Result<(), IommuError> {
        self.table_pages
            .push(phys)
            .map_err(|_| IommuError::CapacityFull)
    }

    /// Bind a broker-issued authority exactly once. Replacing a bound
    /// authority would let a caller expand its own grant and is rejected.
    pub fn bind_authority(
        &mut self,
        authority: DmaDomainAuthority<MAX_AUTHORITY_RANGES>,
    ) -> Result<(), IommuError> {
        if self.authority.is_some() {
            return Err(IommuError::PermissionDenied);
        }
        if !matches!(
            self.lifecycle,
            DomainLifecycle::Created | DomainLifecycle::Configured
        ) {
            return Err(match self.lifecycle {
                DomainLifecycle::Revoked => IommuError::DomainRevoked,
                DomainLifecycle::Quarantined => IommuError::DomainQuarantined,
                _ => IommuError::DomainNotActive,
            });
        }
        if self.state != DmaDomainState::GuestCandidate {
            return Err(IommuError::PermissionDenied);
        }
        self.authority = Some(authority);
        self.lifecycle = DomainLifecycle::Configured;
        Ok(())
    }

    /// Fail-closed authority + lifecycle gate. No hardware side effects.
    pub fn authorize_mapping(
        &self,
        iova: u64,
        len: u64,
        permissions: DmaPermissions,
    ) -> Result<DmaBufferKind, AuthorityRejection> {
        if permissions.is_empty() {
            return Err(AuthorityRejection::InvalidPermissions);
        }
        let authority = self
            .authority
            .as_ref()
            .ok_or(AuthorityRejection::NotBound)?;
        if self.state != DmaDomainState::GuestCandidate || !self.lifecycle.accepts_map() {
            return Err(AuthorityRejection::Lifecycle(self.lifecycle));
        }
        authority
            .authorize(iova, len, permissions)
            .map_err(AuthorityRejection::Rejected)
    }

    /// Bind the attached device once. The authority must have been issued for
    /// exactly this BDF by the broker; an unbound authority cannot attach.
    pub fn attach_device(&mut self, bdf: Bdf) -> Result<(), IommuError> {
        if let Some(existing) = self.attached_device {
            return if existing == bdf {
                Ok(())
            } else {
                Err(IommuError::DeviceOwnershipMismatch)
            };
        }
        if !self.lifecycle.is_usable() {
            return Err(match self.lifecycle {
                DomainLifecycle::Revoked => IommuError::DomainRevoked,
                DomainLifecycle::Quarantined => IommuError::DomainQuarantined,
                _ => IommuError::DomainNotActive,
            });
        }
        let authority = self
            .authority
            .as_ref()
            .ok_or(IommuError::PermissionDenied)?;
        let location = authority
            .device_location()
            .ok_or(IommuError::DeviceNotAttached)?;
        if location.segment != bdf.segment
            || location.bus != bdf.bus
            || location.device != bdf.device
            || location.function != bdf.function
        {
            return Err(IommuError::DeviceOwnershipMismatch);
        }
        self.attached_device = Some(bdf);
        self.hardware_active = true;
        Ok(())
    }

    /// Side-effect-free preflight for a mapping record. The manager calls this
    /// before any page-table write; `record_mapping` repeats it before commit.
    pub fn preflight_mapping(&self, mapping: DmaMapping) -> Result<(), IommuError> {
        if !self.lifecycle.accepts_map() {
            return Err(match self.lifecycle {
                DomainLifecycle::Revoked => IommuError::DomainRevoked,
                DomainLifecycle::Quarantined => IommuError::DomainQuarantined,
                _ => IommuError::DomainNotActive,
            });
        }
        if mapping.len == 0 || mapping.perms.is_empty() {
            return Err(IommuError::InvalidPermissions);
        }
        mapping.iova_end()?;
        mapping.hpa_end()?;
        if self.mappings.len() >= MAX_DMA_MAPPINGS {
            return Err(IommuError::CapacityFull);
        }
        for prior in self.mappings.iter() {
            if prior.overlaps_iova(mapping.iova.0, mapping.len)? {
                return Err(IommuError::MappingOverlap);
            }
            if prior.overlaps_hpa(mapping.hpa.0, mapping.len)? {
                return Err(IommuError::HpaAlias);
            }
        }
        Ok(())
    }

    /// Preflight and record a committed mapping.
    pub fn record_mapping(&mut self, mapping: DmaMapping) -> Result<(), IommuError> {
        self.preflight_mapping(mapping)?;
        self.mappings
            .push(mapping)
            .map_err(|_| IommuError::CapacityFull)?;
        self.lifecycle = DomainLifecycle::Active;
        self.hardware_active = true;
        Ok(())
    }

    pub fn clear_attached_device(&mut self) {
        self.attached_device = None;
    }

    pub fn mapping(&self, iova: u64, len: u64) -> Option<&DmaMapping> {
        self.mappings
            .iter()
            .find(|mapping| mapping.iova.0 == iova && mapping.len == len)
    }

    pub fn remove_mapping(&mut self, iova: u64, len: u64) -> Option<DmaMapping> {
        let index = self
            .mappings
            .iter()
            .position(|mapping| mapping.iova.0 == iova && mapping.len == len)?;
        Some(self.mappings.remove(index))
    }

    pub fn mark_active(&mut self) {
        if self.lifecycle == DomainLifecycle::Configured {
            self.lifecycle = DomainLifecycle::Active;
        }
    }

    /// Cross the revocation linearization point. Idempotent for domains that
    /// are already revoked or awaiting invalidation.
    pub fn begin_revoke(&mut self) -> Result<bool, IommuError> {
        match self.lifecycle {
            DomainLifecycle::Created
            | DomainLifecycle::Configured
            | DomainLifecycle::Active
            | DomainLifecycle::Failed => {
                self.lifecycle = DomainLifecycle::Revoked;
                Ok(true)
            }
            DomainLifecycle::Revoked | DomainLifecycle::InvalidationPending => Ok(false),
            DomainLifecycle::Quarantined => Err(IommuError::DomainQuarantined),
            DomainLifecycle::Destroyed => Ok(false),
        }
    }

    pub fn mark_invalidation_pending(&mut self) {
        if !matches!(self.lifecycle, DomainLifecycle::Destroyed) {
            self.lifecycle = DomainLifecycle::InvalidationPending;
        }
    }

    pub fn mark_quarantined(&mut self) {
        if !matches!(self.lifecycle, DomainLifecycle::Destroyed) {
            self.lifecycle = DomainLifecycle::Quarantined;
        }
    }

    pub fn mark_failed(&mut self) {
        if self.lifecycle.is_usable() {
            self.lifecycle = DomainLifecycle::Failed;
        }
    }

    pub fn mark_destroyed(&mut self) {
        self.lifecycle = DomainLifecycle::Destroyed;
    }

    pub fn can_destroy(&self) -> bool {
        self.mappings.is_empty()
            && matches!(
                self.lifecycle,
                DomainLifecycle::Created
                    | DomainLifecycle::Configured
                    | DomainLifecycle::Active
                    | DomainLifecycle::Revoked
                    | DomainLifecycle::InvalidationPending
                    | DomainLifecycle::Failed
                    | DomainLifecycle::Destroyed
            )
    }
}
