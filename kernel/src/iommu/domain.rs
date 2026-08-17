//! In-memory DMA domain model.

use heapless::Vec;

use crate::mm::address::PhysAddr;
use crate::platform::broker::authority::{
    DmaBufferKind, DmaDomainAuthority, DmaPermissions, IntegrationError,
};

pub const MAX_DMA_MAPPINGS: usize = 4;
/// Maximum approved authority ranges per domain (mirrors the broker authority).
pub const MAX_AUTHORITY_RANGES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmaDomainId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DmaDomainState {
    Blocked,
    ReadOnlyProbe,
    GuestCandidate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmaPerms {
    pub read: bool,
    pub write: bool,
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

/// Typed rejection from the authority gate at the IOMMU boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorityRejection {
    /// No authority is bound to this domain.
    NotBound,
    /// The bound authority rejected the request.
    Rejected(IntegrationError),
}

#[derive(Debug)]
pub struct DmaDomain {
    pub id: DmaDomainId,
    pub state: DmaDomainState,
    pub second_level_root: Option<PhysAddr>,
    pub mappings: Vec<DmaMapping, MAX_DMA_MAPPINGS>,
    /// The broker-issued authority binding (None = not authorized to map).
    pub authority: Option<DmaDomainAuthority<MAX_AUTHORITY_RANGES>>,
}

impl DmaDomain {
    pub fn new(
        id: DmaDomainId,
        state: DmaDomainState,
        second_level_root: Option<PhysAddr>,
    ) -> Self {
        Self {
            id,
            state,
            second_level_root,
            mappings: Vec::new(),
            authority: None,
        }
    }

    /// Bind a broker-issued authority to this domain. Idempotent overwrite of
    /// a prior binding is a caller policy decision; the gate itself is pure.
    pub fn bind_authority(&mut self, authority: DmaDomainAuthority<MAX_AUTHORITY_RANGES>) {
        self.authority = Some(authority);
    }

    /// Fail-closed authority gate (Objective 5): authorize a mapping request
    /// BEFORE any hardware side effect.
    ///
    /// Returns the backing kind (pinned/bounce) only when an authority is bound
    /// and it authorizes the exact range + permissions; otherwise a typed
    /// rejection. No `unsafe`, no hardware access.
    pub fn authorize_mapping(
        &self,
        iova: u64,
        len: u64,
        permissions: DmaPermissions,
    ) -> Result<DmaBufferKind, AuthorityRejection> {
        let authority = self.authority.as_ref().ok_or(AuthorityRejection::NotBound)?;
        authority
            .authorize(iova, len, permissions)
            .map_err(AuthorityRejection::Rejected)
    }
}
