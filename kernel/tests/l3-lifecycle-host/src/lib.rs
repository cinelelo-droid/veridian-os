//! Lane L3 host battery — the pm process table's *executable* lifecycle
//! (spawn -> exit -> reap, kill -> reap) plus the SYS_CALL wrapper
//! register contract, mounted from the production sources.
//!
//! Why a second host crate: `kernel/tests/r01a-host` cannot compile on a
//! Windows/MSVC host at all — ten of its modules import
//! `std::os::unix::fs::PermissionsExt` (the exec-bit assertions), so
//! `cargo test` dies in `E0433/E0599` before a single pin runs. This
//! crate mounts only the sources the lifecycle contract needs, so the
//! state machine is executed on any host instead of being asserted as
//! source text.
//!
//! The mounts are the production files, by `#[path]` — no copies:
//!   * `shared/src/syscall_abi.rs`   — the exit-status classes/reasons
//!   * `shared/src/spawn_contract.rs` — the wire constants the row packs
//!   * `pm/src/proc_table.rs`        — the table the door records into
//!
//! The crate aliases itself as `veridian_shared` because the mounted
//! production sources name that path exactly as they do in the real
//! pm domain (the r01a-host precedent).
#![allow(dead_code)]

extern crate self as veridian_shared;

#[path = "../../../../shared/src/slot_layout.rs"]
pub mod slot_layout;

#[path = "../../../../shared/src/syscall_abi.rs"]
pub mod syscall_abi;

#[path = "../../../../shared/src/spawn_contract.rs"]
pub mod spawn_contract;

#[path = "../../../../pm/src/proc_table.rs"]
pub mod proc_table;

pub mod l3_lifecycle;
pub mod l3_ipc_call_wrappers;
