//! Broker mirror for fuzz (see src/lib.rs header): production sources by
//! #[path], forbid(unsafe_code) restated.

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
#[path = "../../../../../src/platform/broker/registry.rs"]
pub mod registry;
#[path = "../../../../../src/platform/broker/resource.rs"]
pub mod resource;
#[path = "../../../../../src/platform/broker/session.rs"]
pub mod session;

pub use authority::{
    DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity,
    DmaDomainAuthority, DmaDomainGeneration, DmaDomainId, DmaDomainToken, MemoryDomainId,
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

/// Same alias as kernel/src/platform/broker/mod.rs.
pub type PlatformManifest = DeviceTree<512>;
