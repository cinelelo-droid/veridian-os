//! # DmaDomain — R0.6 DMA-domain capability object model (Phase 18)
//!
//! Implements the ratified-amended R0.6 DMA-domain contract
//! (`docs/ring0/R0_6_IOMMU_DESIGN.md`): the `DmaDomain` capability family
//! behind `CapType::DmaDomain` and syscalls 60–66.
//!
//! This module is **unconditional**: the object model and syscalls exist on
//! every profile. Creation fails closed with a typed [`DmaDomainError`]
//! when the authority or the destination slot is invalid. Hardware steps
//! (DTE re-point, IOTLB flush, per-device programming) stay behind the
//! existing `iommu`/`iommu-program` feature chain.

use heapless::Vec;

use crate::platform::broker::authority::{
    DeviceAttachmentToken, DmaDomainGeneration, DmaDomainId, DmaDomainToken, MemoryDomainId,
    MemoryDomainExhausted,
};
use crate::platform::device_tree::DeviceId;

/// Registry capacity for `DmaDomain` objects (ADR-0001 index identity:
/// `object_ref` is the 1-based index into the `CapabilitySpace` registry).
pub const MAX_DMA_DOMAINS: usize = 16;
/// Max IOVA mappings recorded per domain (host-testable second-level table).
pub const MAX_DMA_DOMAIN_MAPPINGS: usize = 16;
/// Max devices attached to one domain.
pub const MAX_DMA_DOMAIN_DEVICES: usize = 8;
/// Small, fixed-size circular fault log for post-mortem diagnosis.
pub const MAX_DMA_FAULT_LOG: usize = 4;
/// Default fault-storm budget: one fault quarantines the domain (A16-D-8).
pub const DEFAULT_FAULT_BUDGET: u32 = 1;

/// Device-readable permission bit (matching `Frame` `READ` right).
pub const DMA_PERM_READ: u8 = 1 << 0;
/// Device-writable permission bit (matching `Frame` `WRITE` right).
pub const DMA_PERM_WRITE: u8 = 1 << 1;

/// Lifecycle state of a `DmaDomain` object (§4.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DmaDomainLifecycle {
    /// Object just created; no mapping or device attached yet.
    Created,
    /// Mappings may exist; the domain is in normal use.
    Active,
    /// Transient quiescence in progress (re-point → flush → poll).
    Quiescing,
    /// Quiescence completed; teardown may proceed.
    Quiesced,
    /// A fault has been observed and the device-quarantine action is in
    /// progress before quarantine is declared.
    Faulted,
    /// Terminal state for active use. Containment may or may not be
    /// confirmed per A-16-5.
    Quarantined,
}

/// Recorded IOVA mapping inside a `DmaDomain` object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmaMapping {
    pub iova: u64,
    pub frame_ref: u64,
    pub len: u64,
    pub perms: u8,
}

/// Recorded fault entry inside a `DmaDomain` object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmaFault {
    pub reason: u64,
    pub iova: u64,
    pub device_attachment_id: u64,
}

/// The kernel object behind a `CapType::DmaDomain` capability.
///
/// The cap is a CPtr to a CSpace slot; the object is referenced by
/// `object_ref` (1-based index) and a CDT node (ADR-0001/ADR-0002).
pub struct DmaDomainObject {
    /// §4.2 lifecycle state.
    pub lifecycle: DmaDomainLifecycle,
    /// A-16-5: true only when every attached device's DTE/context was
    /// successfully re-pointed to the blocked table and the domain-scoped
    /// IOTLB flush completed before quarantine was declared.
    pub containment_confirmed: bool,
    /// A-18-1: broker-level memory-domain id used to construct the
    /// `DmaDomainAuthority` for every attachment into this domain.
    pub memory_domain: MemoryDomainId,
    /// A-18-1: broker-level domain token minted at creation and verified
    /// against the attachment token at attach time.
    pub broker_token: DmaDomainToken,
    /// A-18-1 / R0.7 25.10 (P25-R4): IOMMU-side domain id — the VT-d
    /// DID this domain's context entries carry. Materialized by
    /// `bind_iommu_did` only after `program_device_context` succeeds on
    /// the first attach. Stored as the raw `iommu::domain::DmaDomainId.0`
    /// so the object is unconditional. Never cleared — one domain ↔ one
    /// DID for the object's lifetime, and the binding deliberately
    /// outlives the per-device `attached_devices` record so a mid-detach
    /// fault still resolves a live DID→domain binding.
    pub iommu_domain: Option<u16>,
    /// Recorded IOVA mappings (host-testable second-level table).
    pub mappings: Vec<DmaMapping, MAX_DMA_DOMAIN_MAPPINGS>,
    /// Attached devices (broker-issued attachment tokens — F-10: the
    /// full (id, domain, generation) record so a detach is scoped to
    /// the exact binding it retires).
    pub attached_devices: Vec<DeviceAttachmentToken, MAX_DMA_DOMAIN_DEVICES>,
    /// Circular fault log; the first fault is never overwritten until the
    /// domain is quarantined.
    pub fault_log: Vec<DmaFault, MAX_DMA_FAULT_LOG>,
    /// Number of faults observed in the current budget window.
    pub fault_count: u32,
    /// Fault-storm budget; default is 1.
    pub quarantine_budget: u32,
    /// Optional notification object id for owner notification.
    pub notification: Option<u64>,
    /// R0.8 §4 / Phase 24.5c: the `(DeviceId, claim generation)` claim
    /// this domain was created under — the binding carried by the
    /// creation-authority cap at `dma_domain_create` time (`None` when
    /// the authority was unbound, e.g. a VMM-path grant). This is the
    /// revoke-cleanup containment link: while a live domain names a
    /// claim, the claim's DMA containment is unconfirmed by
    /// construction; the domain's own teardown eligibility
    /// (Quiesced / confirmed-Quarantined, A-16-5) is the evidence the
    /// pending revoke waits on.
    pub claim_binding: Option<(DeviceId, u32)>,
}

impl DmaDomainObject {
    /// Mint a fresh broker-level domain identity.  Fails only if the
    /// process-local memory-domain allocator is exhausted (u64::MAX).
    ///
    /// F-10: `domain_epoch` is the object's own registry-slot epoch —
    /// bumped on every free/recreate of the slot — so the broker token
    /// attests "this domain instance is live", never a borrowed
    /// device-cycle counter.
    pub fn new(domain_epoch: u64) -> Result<Self, MemoryDomainExhausted> {
        let memory_domain = MemoryDomainId::allocate()?;
        let domain_id = DmaDomainId::new(memory_domain.get())
            .expect("MemoryDomainId allocator starts at 1 and never wraps to 0");
        let broker_token = DmaDomainToken::new(
            domain_id,
            DmaDomainGeneration::new(domain_epoch)
                .expect("registry slot generations start at 1"),
        );

        Ok(Self {
            lifecycle: DmaDomainLifecycle::Created,
            containment_confirmed: false,
            memory_domain,
            broker_token,
            iommu_domain: None,
            mappings: Vec::new(),
            attached_devices: Vec::new(),
            fault_log: Vec::new(),
            fault_count: 0,
            quarantine_budget: DEFAULT_FAULT_BUDGET,
            notification: None,
            claim_binding: None,
        })
    }

    /// A-18-1: the broker-level domain token derived from `memory_domain`.
    /// Stored explicitly so the token is immutable after creation.
    pub const fn broker_token(&self) -> DmaDomainToken {
        self.broker_token
    }

    /// R0.7 25.10 (P25-R4, DQ-25-3): stamp the IOMMU-side domain id (the
    /// VT-d DID) this domain was programmed under.
    ///
    /// One domain ↔ one DID: materialized once, at the first attach whose
    /// `program_device_context` succeeded; a later attach to the same
    /// domain re-stamps the same DID (idempotent `Ok`), and a request to
    /// bind a different DID is a typed refusal — the DID namespace is the
    /// manager's `domains` index, shared across units of the same family
    /// (a domain's second-level root is per-unit-independent, so every
    /// Intel unit that ever covers one of its devices carries the same
    /// DID; multi-unit detachment never re-scopes a domain's DID).
    /// The binding is never cleared — even the last device's detach keeps
    /// it — so `dma_domain_by_iommu_did` keeps resolving the domain for a
    /// fault that lands mid-detach.
    pub fn bind_iommu_did(&mut self, did: u16) -> Result<(), DmaDomainError> {
        match self.iommu_domain {
            None => {
                self.iommu_domain = Some(did);
                Ok(())
            }
            Some(bound) if bound == did => Ok(()),
            Some(_) => Err(DmaDomainError::InvalidState(
                "domain already bound to a different IOMMU domain id",
            )),
        }
    }
}

/// Typed errors of the `DmaDomain` surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // some variants are produced only by later steps
pub enum DmaDomainError {
    /// The presented cap is not a valid creation authority.
    NoAuthority,
    /// The resolved cap's CDT node is invalid.
    CdtInvalid,
    /// A CSpace-layer check failed.
    CapSpace(&'static str),
    /// A registry table is full.
    RegistryFull(&'static str),
    /// Malformed syscall argument.
    InvalidArgument(&'static str),
    /// The object is in a state that does not allow the requested op.
    InvalidState(&'static str),
    /// A hardware or backend step is not compiled or not supported.
    UnsupportedBackend(&'static str),
    /// A requested action is not yet implemented in this phase.
    NotImplemented,
}

impl DmaDomainError {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoAuthority => "no DMA-domain creation authority",
            Self::CdtInvalid => "capability CDT node invalid",
            Self::CapSpace(msg) => msg,
            Self::RegistryFull(msg) => msg,
            Self::InvalidArgument(msg) => msg,
            Self::InvalidState(msg) => msg,
            Self::UnsupportedBackend(msg) => msg,
            Self::NotImplemented => "not implemented in this phase",
        }
    }

    /// Map a typed [`DmaDomainError`] to an ABI return code.
    pub const fn as_return_code(self) -> u64 {
        use crate::syscall;
        match self {
            Self::UnsupportedBackend(_) | Self::NotImplemented => syscall::SYS_ERR_DMA_UNSUPPORTED,
            Self::NoAuthority
            | Self::CdtInvalid
            | Self::CapSpace(_)
            | Self::RegistryFull(_)
            | Self::InvalidArgument(_)
            | Self::InvalidState(_) => syscall::SYS_ERR_DMA_DENIED,
        }
    }
}
