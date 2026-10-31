//! In-memory DMA domain model.

use heapless::Vec;

use crate::mm::address::{PAGE_SIZE, PhysAddr};
use crate::platform::broker::authority::{
    DmaBufferKind, DmaDomainAuthority, DmaPermissions, IntegrationError,
};

pub const MAX_DMA_MAPPINGS: usize = 4;
/// w9-iommu-nested-shadow: the shadowed first-level ledger carries the
/// same bound as its second-level twin — one `FlMapping` shadow per
/// `DmaMapping` is the nested context's own ceiling.
pub const MAX_DMA_FL_MAPPINGS: usize = MAX_DMA_MAPPINGS;
/// Maximum approved authority ranges per domain (mirrors the broker authority).
pub const MAX_AUTHORITY_RANGES: usize = 8;

/// Fixed, bounded IOVA test window for the boot-time IOMMU self-test
/// (Step 9 PREP). 256 GiB — far above the low 4 GiB window real devices
/// DMA within, unreachable by any real device because the self-test
/// domain is never attached to a device, and inside every AW choice a
/// VT-d unit can legitimately make (the narrowest legal SLPT is aw=1 →
/// 39-bit guest width / 512 GiB). Bounded to `SELFTEST_IOVA_PAGES` pages.
/// Shared by the gated boot self-test and the host mirror tests so the
/// window can never drift.
pub const SELFTEST_IOVA_BASE: u64 = 0x0000_0040_0000_0000;
pub const SELFTEST_IOVA_PAGES: u64 = 4;
pub const SELFTEST_IOVA_LEN: u64 = SELFTEST_IOVA_PAGES * PAGE_SIZE;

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

/// w9-iommu-nested-shadow: guest virtual address — the first-level
/// (nested-stage) translation input a device presents with PASID. A
/// bound window's shadow entry keys on the install's `user_vaddr`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gva(pub u64);

/// w9-iommu-nested-shadow: guest physical address — the first-level
/// translation's output and the second-level twin's input (`iova` in
/// `DmaMapping` is already this address class under the SharedFrame
/// claim model).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gpa(pub u64);

/// w9-iommu-nested-shadow: the shadowed first-level claim record —
/// `gva -> gpa` at `perms` for `len` bytes, the FL twin of
/// `DmaMapping`'s `iova -> hpa` second-level row. The record IS the
/// shadow-table surface this lane delivers: on nested-capable coverage
/// the program door plants one per bound install, the lifecycle doors
/// drain it in lockstep (drain-by-record keyed on `(gpa, len)` — the
/// same claim tuple the SL drain uses).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlMapping {
    pub gva: Gva,
    pub gpa: Gpa,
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
    /// w9-iommu-nested-shadow: the shadowed first-level ledger — the
    /// `gva -> gpa` records a nested context's FL stage resolves.
    /// Bounded like `mappings` and drained by the same doors; empty on
    /// coverage that carries no first-level capability.
    pub fl_mappings: Vec<FlMapping, MAX_DMA_FL_MAPPINGS>,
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
            fl_mappings: Vec::new(),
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
        let authority = self
            .authority
            .as_ref()
            .ok_or(AuthorityRejection::NotBound)?;
        authority
            .authorize(iova, len, permissions)
            .map_err(AuthorityRejection::Rejected)
    }
}
