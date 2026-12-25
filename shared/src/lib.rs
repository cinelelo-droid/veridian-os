//! # VeridianOS Shared Types
//!
//! Common data structures shared between the UEFI bootloader and the microkernel.
//! This crate is `no_std` to be usable in both environments.

#![no_std]

pub mod assist_contract;
pub mod assist_toolcall;
pub mod boot_file;
pub mod boot_info;
pub mod component_abi;
pub mod console_contract;
pub mod d3_contract;
pub mod d3_session;
pub mod ddenv;
pub mod door_contract;
pub mod g3_contract;
pub mod inventory;
pub mod kernel_window;
pub mod ldd_app_contract;
pub mod netd_contract;
pub mod pm_pack;
pub mod r05_vm_policy;
pub mod r06_iommu_policy;
pub mod run_exit_duty;
pub mod sched_gate;
pub mod slot_layout;
pub mod spawn_contract;
pub mod syscall_abi;
pub mod vbridge_contract;

pub use boot_info::BootInfo;
