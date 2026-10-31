//! Phase 5 C1 campaign host-test harness.
#![allow(dead_code)]
#![allow(unused_imports)]
#![allow(clippy::all)]

pub mod platform;

// Common test helpers (re-rooted, included by #[path] via physical module)
pub mod common;

#[cfg(test)]
mod sandbox_tests;
