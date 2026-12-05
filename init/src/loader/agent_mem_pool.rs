//! ADR-0005 agent-memory pool — carved-capacity side of the grant budget.
//!
//! The kernel's probe-and-stop carve (`kernel/src/cap/space.rs`) may fill
//! fewer than [`AGENT_MEM_UNTYPED_SLOTS`] on small hosts. When the carved
//! slot count is known (host tests, a future boot handoff), refuse
//! declarations larger than the carved prefix — not the ABI table length
//! alone. Live init still validates the ABI ceiling in `mem_grant_in_band`;
//! runtime carve bounds are enforced fail-closed in `provision_domain_grant`.

use veridian_shared::syscall_abi::{AGENT_MEM_POOL_BYTES, AGENT_MEM_SLOT_BYTES};

/// Whether `grant_bytes` fits inside a host's carved agent-memory pool.
///
/// `carved_slots` is the count of populated entries in
/// [`AGENT_MEM_UNTYPED_SLOTS`] (prefix — the kernel never carves holes).
#[allow(dead_code)] // mounted by host harness; init wires carved count when kernel publishes it
pub fn grant_bytes_fit_carved_pool(grant_bytes: u64, carved_slots: usize) -> bool {
    let carved_bytes = carved_slots as u64 * AGENT_MEM_SLOT_BYTES;
    grant_bytes <= carved_bytes && grant_bytes <= AGENT_MEM_POOL_BYTES
}
