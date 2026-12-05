//! # Guest Control Protocol (Phase 5 port)
//!
//! Transport-neutral wire format and deterministic protocol state machines,
//! ported by adaptation from the sealed
//! `veridian-guest-control-proto-sandbox` @ `b82993ae`
//! (GCP-9R reproducible handoff evidence).
//!
//! ## Modules
//!
//! - [`wire`] — allocation-free bounded wire format (VGCP)
//! - [`state`] — deterministic protocol state machines

#![allow(dead_code)]
#![allow(unused_imports)]

pub mod wire;
pub mod state;

#[cfg(test)]
mod fuzz_harness;
