//! # libveridian
//!
//! The VeridianOS base userland library (`no_std`).
//! This crate provides safe wrappers around the microkernel IPC and capability mechanisms.

#![no_std]
#![feature(alloc_error_handler)]

pub mod allocator;
// Allocation-free decimal formatting (alloc_error_handler + last-ditch
// diagnostics). Own file so host tests can mount it without the
// global-allocator/alloc-error-handler attributes.
pub mod dec;
pub mod syscalls;
pub mod types;

// Re-export common structs and constants
pub use types::*;
pub use veridian_shared::syscall_abi::*;
pub mod ipc;
