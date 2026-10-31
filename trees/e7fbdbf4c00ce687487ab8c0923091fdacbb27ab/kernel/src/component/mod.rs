//! # Component Manifest Subsystem (Phase 5 / C4)
//!
//! Declarative, hash-verified, fail-closed component manifest model ported from
//! the sealed `component-manifest-sandbox` @ `5d3c1a46`. Provides:
//!
//! - [`types`] — fundamental identity, version, architecture, and resource types
//! - [`parse`] — bounded strict-profile source parsing (CM-2A/CM-4B/CM-5B)
//! - [`validate`] — local validation for manifests, services, and capability requests
//! - [`canonical`] — canonical semantic models, binary encodings V1/V2/V3, SHA-256 fingerprints
//! - [`policy`] — policy-neutral capability-request projection (CM-5C)
//! - [`lifecycle`] — bounded revision identity and pure lifecycle transition model (CM-6A/B)
//! - [`update_assessment`] — canonical update assessment envelope (CM-6C)
//!
//! ## Architectural principle
//!
//! A manifest **declares** identity, provides, requires, resource requests, and
//! intended limits. It never grants privileges, creates capabilities, decides
//! authorization, or selects concrete hardware unilaterally.
//!
//! ```text
//! Manifest → Policy engine → Capability system → Component manager
//! ```
//!
//! The sandbox covers `Manifest → Policy engine`. The boot-time consumer
//! (to be added in a subsequent step) is the Component manager boundary that
//! bridges the declarative model to the kernel's capability system.
//!
//! ## Constraints
//!
//! - All production code is `#![no_std]` without `alloc` (inherited from kernel).
//! - `#![forbid(unsafe_code)]` enforced per submodules.
//! - Fixed-width integers for persistent types; no `usize` as wire/storage form.
//! - Bounded arrays only; no `Vec`, no `Box`, no heap growth.
//! - SHA-256 via `sha2` crate (`default-features = false`).

#![forbid(unsafe_code)]

pub mod types;
pub mod parse;
pub mod validate;
pub mod canonical;
pub mod policy;
pub mod lifecycle;
pub mod update_assessment;
pub mod validator;
pub mod consumer;
pub mod ustar;
pub mod collection;
