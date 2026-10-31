//! # libveridian
//! 
//! The VeridianOS base userland library (`no_std`).
//! This crate provides safe wrappers around the microkernel IPC and capability mechanisms.

#![no_std]
#![feature(alloc_error_handler)]

pub mod allocator;
pub mod syscalls;
pub mod types;

// Re-export common structs and constants
pub use veridian_shared::syscall_abi::*;
pub use types::*;
pub mod ipc;  
 