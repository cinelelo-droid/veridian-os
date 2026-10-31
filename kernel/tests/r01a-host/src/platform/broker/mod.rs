//! Host-test mirror of the kernel Device Broker port (Phase 2, S6).
//! Same discipline as `src/platform/mod.rs`: production sources by `#[path]`,
//! `#![forbid(unsafe_code)]` restated, sandbox tests mounted as a child module
//! so `pub(super)` visibility matches the sandbox's inline-test arrangement.

#![forbid(unsafe_code)]
#![allow(dead_code)]

#[path = "../../../../../src/platform/broker/authority.rs"]
pub mod authority;
#[path = "../../../../../src/platform/broker/broker.rs"]
pub mod broker;
#[path = "../../../../../src/platform/broker/error.rs"]
pub mod error;
#[path = "../../../../../src/platform/broker/lifecycle.rs"]
pub mod lifecycle;
#[path = "../../../../../src/platform/broker/policy.rs"]
pub mod policy;
#[path = "../../../../../src/platform/broker/registry.rs"]
pub mod registry;
#[path = "../../../../../src/platform/broker/resource.rs"]
pub mod resource;
#[path = "../../../../../src/platform/broker/session.rs"]
pub mod session;

#[cfg(test)]
mod tests;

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

/// Same alias as kernel/src/platform/broker/mod.rs.
pub type PlatformManifest = DeviceTree<512>;
