//! # VeridianOS Shared Types
//!
//! Common data structures shared between the UEFI bootloader and the microkernel.
//! This crate is `no_std` to be usable in both environments.

#![no_std]

pub mod boot_file;
pub mod boot_info;
pub mod component_abi;
pub mod g3_contract;
pub mod kernel_window;
pub mod pte_audit;
pub mod syscall_abi;

pub use boot_info::BootInfo;
