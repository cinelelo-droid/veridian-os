//! Bounded strict-profile parser for component manifests (schema v1.0 and v2.0).
//!
//! # Guarantees
//!
//! - `#![no_std]` without `alloc`
//! - `#![forbid(unsafe_code)]`
//! - No external TOML/serde crates
//! - Fail-closed on unknown fields, duplicate keys, and unsupported syntax
//! - Successful parse is **not** authorization
//!
//! # Version dispatch
//!
//! - [`parse_manifest`] / [`parse_manifest_default`] are **V1-only**; source
//!   declaring `manifest_version = "2.0"` is rejected.
//! - [`parse_manifest_document`] / [`parse_manifest_document_default`] dispatch
//!   on the first statement and return a [`ParsedSourceManifest`] (`V1`, `V2`,
//!   or `V3`).
//!   There is no silent version fallback.
//!
//! Schema V2 adds bounded `provided_services` / `required_dependencies` arrays;
//! Schema V3 adds the bounded `capability_requests` array.
//! Parsing preserves order and duplicates and performs **no** semantic
//! validation (duplicates / self-dependency) — that is the CM-4A validator's job.

// ported: no_std inherited from kernel crate
#![forbid(unsafe_code)]

mod error;
mod limits;
mod parser;

pub use error::{ParseError, ParseErrorDetail, ParseErrorKind, SourceField, SourceLocation};
pub use limits::{
    ParseLimits, DEFAULT_MAX_LINE_BYTES, DEFAULT_MAX_SOURCE_BYTES, DEFAULT_MAX_STATEMENTS,
    HARD_MAX_LINE_BYTES, HARD_MAX_SOURCE_BYTES, HARD_MAX_STATEMENTS,
};
pub use parser::{
    parse_manifest, parse_manifest_default, parse_manifest_document,
    parse_manifest_document_default,
};

// Re-export source types for convenience.
pub use crate::component::types::{
    ParsedSourceManifest, SourceManifest, SourceManifestV2, SourceManifestV3,
};
