#![no_std]

pub mod error;
pub mod ipc;
// V0.R3 staged-import shell: HandleDelivery* items are pub(crate) in security.rs
// and consumed by server.rs (a later stage in the SAME crate). Until server.rs is
// added, those items are unused, so a MODULE-SCOPED (not crate-level) dead_code
// allowance is applied. This narrow allowance is removed in the full state.
#[allow(dead_code)]
pub mod security;
pub mod types;
