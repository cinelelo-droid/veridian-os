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

#![forbid(unsafe_code)]

pub mod authority;
pub mod broker;
pub mod error;
pub mod lifecycle;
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
pub use registry::{DriverFactory, DriverRegistry, HardwareSignature};
pub use resource::ResourceBundle;
pub use session::{DriverInstance, DriverSession};

use crate::platform::device_tree::DeviceTree;

/// Broker-level platform manifest: the bounded static device tree
/// (unchanged alias from the sandbox).
pub type PlatformManifest = DeviceTree<512>;
