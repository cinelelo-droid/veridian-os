//! # Phase 5 / C4 — Component Manifest Host Test Harness
//!
//! Standalone host test crate that re-exports the kernel's `component` modules
//! under the original sandbox crate names, so the 141+ sandbox test files can
//! run with minimal adaptation.
//!
//! ## Architecture
//!
//! The kernel's `kernel/src/component/` module tree is included via `#[path]`
//! as `crate::component`, so all `crate::component::*::` references in the
//! kernel source resolve correctly. Sandbox crate name facades are `pub use`
//! re-exports. The `test_support` module (std-only in the sandbox) is included
//! as a top-level module.
//!
//! ## Why standalone workspace + neutral CWD
//!
//! The kernel crate uses `build-std` for `no_std` targets. Host tests need
//! `std`, so this crate has its own `[workspace]` and tests are run from a
//! neutral CWD (outside the repo) to avoid inheriting `.cargo/config.toml`'s
//! `build-std` setting (R12).

#![allow(dead_code)]
#![allow(unused_imports)]
#![allow(clippy::all)]

// Include the kernel's component module tree. All submodule paths resolve
// relative to the kernel source directory.
#[path = "../../../src/component/mod.rs"]
pub mod component;

// Test support module (std-only, ported from sandbox test-support crate).
#[path = "test_support/mod.rs"]
pub mod test_support;

// Host facade for the kernel `cap` types referenced by the host-visible
// consumer surface (REV-01/REV-10 made `SpawnedComponent.cspace_root` an
// `ObjectHandle`; the spawn path's `cap::space` uses are
// `target_os = "none"`-gated and never reach this stub). Mirrors
// kernel/src/cap/capability.rs.
pub mod cap {
    pub mod capability {
        /// Mirror of `kernel::cap::capability::ObjectHandle`: 1-based
        /// registry index plus the generation stamped at allocation.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct ObjectHandle {
            pub id: u64,
            pub generation: u32,
        }
    }
}

// S7 (Phase 6): consumer fuzz harness (totality on random inputs).
pub mod consumer_fuzz;

// ─── Sandbox crate name facades ───

pub mod component_manifest_types {
    pub use crate::component::types::*;
}

pub mod component_manifest_parse {
    pub use crate::component::parse::*;
}

pub mod component_manifest_validate {
    pub use crate::component::validate::*;
}

pub mod component_manifest_canonical {
    pub use crate::component::canonical::*;
}

pub mod component_manifest_policy_model {
    pub use crate::component::policy::*;
}

pub mod component_manifest_lifecycle_model {
    pub use crate::component::lifecycle::*;
}

pub mod component_manifest_update_assessment {
    pub use crate::component::update_assessment::*;
}

pub mod component_manifest_test_support {
    pub use crate::test_support::*;
}
