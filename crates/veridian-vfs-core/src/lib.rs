#![no_std]

pub mod error;
pub mod fd_table;
pub mod fs_mock;
pub mod ipc;
pub mod memory;
pub mod mount;
pub mod namespace;
pub mod path;
// VFS-1A/VFS-1B staged-import shell: HandleDelivery* items are pub(crate) in security.rs
// and consumed by server.rs (a later stage in the SAME crate). Until server.rs is
// added, those items are unused, so a MODULE-SCOPED (not crate-level) dead_code
// allowance is applied. This narrow allowance is removed in VFS-1C.
#[allow(dead_code)]
pub mod security;
pub mod types;
