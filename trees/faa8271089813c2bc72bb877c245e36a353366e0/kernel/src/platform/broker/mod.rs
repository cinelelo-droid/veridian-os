//! # Device Broker (kernel port)
//!
//! Ported by adaptation (Path A) from the sealed sandbox crate
//! `device-broker-core` @ 143fb827235bb1b897205ffa5b93385bcb2f25f7
//! (PHASE2_SANDBOX_BASELINE), split from its single-file layout into kernel
//! file-conventional modules with NO semantic edits (per-file diffs in
//! `kernel/logs/phase2/adaptation-diffs/broker/`). Cross-sandbox type-level
//! dependencies are adapted into [`authority`] (MERGE-MAP M5/M7).
//!
//! Preserved invariants: `#![forbid(unsafe_code)]`, no_std, zero heap,
//! typestate-enforced device lifecycle (Unprovisioned -> Provisioned -> Bound
//! -> Active / Failed / Revoked), `DriverSession` Drop bomb requiring explicit
//! broker revocation, fail-closed authority binding.
//!
//! ## S6 — INV-SYM delivery surface (ARCH-DECISION-2 §2)
//!
//! Every device-facing resource reaches a provider — native OR
//! driver-domain — through exactly three broker calls:
//!
//! - [`DeviceBroker::deliver_mmio`] — lifecycle-gated, range-validated,
//!   globally non-overlapping [`MMIOGrant`] issuance (bounded per-device:
//!   [`resource::MAX_MMIO_GRANTS_PER_DEVICE`] grants — lane-08 added the
//!   second window for multi-BAR devices like QEMU virtio-blk whose
//!   MSI-X table lives outside the register BAR)
//! - [`DeviceBroker::deliver_irq`] — routing scoped to the device's
//!   DECLARED interrupt source in the platform manifest
//! - [`DeviceBroker::deliver_dma_domain`] — the single DMA authority
//!   issuance path (consumed by `provision_device`)
//!
//! Swapping a Linux driver-domain provider for a native component is a
//! manifest swap: both consume the same three calls, and the rest of the
//! system observes no change. **Any device-facing resource delivered
//! outside this interface is a violation.** The kernel's virtio handoff
//! (`virtio/handoff.rs::register_device`) accepts MMIO only as a
//! broker-issued `MMIOGrant` — never a raw physical address.
//!
//! ## S6 — CRIT-DECAY migration criterion (ARCH-DECISION-2 §3)
//!
//! A Linux-hosted function MUST migrate to native when ANY holds:
//! (a) it sits on a security-critical path whose authority the capability
//! model cannot mediate while hosted; (b) its VM-exit/IPC overhead
//! measurably violates a declared bound for a first-class deliverable;
//! (c) it is required for boot or recovery without Linux present; (d) a
//! native implementation passes the same conformance suite as the
//! driver-domain backend (the symmetry test), reducing migration to a
//! manifest swap. Without (d) migration is not authorized; with (d) it is
//! mechanical. Unwritten migration never happens.

#![forbid(unsafe_code)]

pub mod authority;
pub mod broker;
pub mod error;
pub mod lifecycle;
pub mod policy;
pub mod registry;
pub mod resource;
pub mod session;

pub use authority::{
    AuthorityRange, DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken,
    DeviceIdentity, DmaBufferKind, DmaDomainAuthority, DmaDomainGeneration, DmaDomainId,
    DmaDomainToken, DmaPermissions, IntegrationError, MemoryDomainId,
};
pub use broker::DeviceBroker;
pub use error::BrokerError;
pub use lifecycle::{
    ActiveState, BoundState, DeviceLifecycle, FailedState, ProvisionedState, RevokedState,
    UnprovisionedState,
};
pub use policy::{
    IommuAcsEvidence, IommuAssignmentInput, IommuAssignmentPolicy, IommuAssignmentReason,
    IommuAssignmentResult, IommuUnsafeCapabilities,
};
pub use registry::{DriverFactory, DriverRegistry, HardwareSignature};
pub use resource::{IRQGrant, MMIOGrant, ResourceBundle};
pub use session::{DriverInstance, DriverSession};

use crate::platform::device_tree::DeviceTree;

/// Broker-level platform manifest: the bounded static device tree
/// (unchanged alias from the sandbox).
pub type PlatformManifest = DeviceTree<512>;
