//! # VeridianOS Shared Types
//!
//! Common data structures shared between the UEFI bootloader and the microkernel.
//! This crate is `no_std` to be usable in both environments.

#![no_std]

pub mod boot_info;
pub mod component_abi;
pub mod d3_contract;
pub mod g3_contract;
pub mod netd_contract;
/// Draft GCP-EXEC extension payload schemas (lane 05 proposal; never
/// enabled by default — see `docs/phase-11_5-gcp-exec-proposal.md`).
#[cfg(feature = "gcp-exec")]
pub mod gcp_exec;
pub mod r05_vm_policy;
pub mod r06_iommu_policy;
pub mod slot_layout;
pub mod syscall_abi;
pub mod virtio_irq_wait;

pub use boot_info::BootInfo;
