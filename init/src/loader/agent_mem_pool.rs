//! ADR-0005 agent-memory pool — carved-capacity side of the grant budget.
//!
//! The kernel's probe-and-stop carve (`kernel/src/cap/space.rs`) may fill
//! fewer than [`AGENT_MEM_UNTYPED_SLOTS`] on small hosts; `mem_grant_in_band`
//! must refuse declarations larger than the **carved** pool, not the ABI
//! maximum alone. Pure helpers here are mounted by the host harness.

use veridian_shared::syscall_abi::{AGENT_MEM_POOL_BYTES, AGENT_MEM_SLOT_BYTES};

/// Whether `grant_bytes` fits inside a host's carved agent-memory pool.
///
/// `carved_slots` is the count of populated entries in
/// [`AGENT_MEM_UNTYPED_SLOTS`] (prefix — the kernel never carves holes).
pub fn grant_bytes_fit_carved_pool(grant_bytes: u64, carved_slots: usize) -> bool {
    let carved_bytes = carved_slots as u64 * AGENT_MEM_SLOT_BYTES;
    grant_bytes <= carved_bytes && grant_bytes <= AGENT_MEM_POOL_BYTES
}
