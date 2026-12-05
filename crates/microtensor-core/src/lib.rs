#![cfg_attr(not(feature = "std"), no_std)]

#[cfg(feature = "std")]
extern crate std;

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod api;
pub mod backends;
pub mod dispatch;
pub mod error;
pub mod features;
pub mod kernel;
pub mod kernels;
pub mod quant;
pub mod smoke;

pub use crate::smoke::run_microtensor_core_smoke;

pub use crate::api::{BackendKind, KernelKind};
pub use crate::dispatch::{DispatchDecision, DispatchPolicy};
pub use crate::error::{MicroTensorError, MicroTensorResult};
pub use crate::features::PlatformFeatures;
pub use crate::kernel::KernelInfo;
