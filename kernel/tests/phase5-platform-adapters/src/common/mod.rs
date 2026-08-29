//! Common test helpers (re-rooted from sandbox tests/common/mod.rs).
#![allow(dead_code)]
#![allow(unused_imports)]
#![allow(clippy::all)]

#[path = "../../tests_src/common/mod.rs"]
mod common_inner;
pub use common_inner::*;
