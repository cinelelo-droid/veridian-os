#![no_std]
#![forbid(unsafe_code)]

pub mod error;
pub mod layout;
pub mod multi;
pub mod paged;
pub mod planner;
pub mod ring;
pub mod storage;

pub mod ring3_adapter;
pub mod ring3_static_buffers_smoke;
pub mod veridianos_ring3_kv_entry;

#[cfg(test)]
mod r1_regression_tests;
#[cfg(test)]
mod r2_regression_tests;
#[cfg(test)]
mod r3_regression_tests;
