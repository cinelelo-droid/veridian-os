//! Host mirror of `kernel/src/syscall/` — module contents live in this
//! file because `#[path]` mounts must resolve through a directory that
//! exists on disk (Linux resolves `..` per-component through the VFS; an
//! inline `mod syscall` pseudo-dir does not exist and every mount failed).
#[path = "../../../../src/syscall/abi.rs"]
pub mod abi;
pub use abi::*;

/// Lane 15 (`sec-syscall-ipc`): the production syscall-input-validation
/// helpers, mounted by path. `pub(super)` items stay visible to the
/// sibling test module below (both are children of `syscall`).
#[path = "../../../../src/syscall/helpers.rs"]
pub mod helpers;

/// Lane 15: negative / fuzz-style tests over the production validation
/// layer (helpers + mm::usercopy + cap::space).
#[cfg(test)]
#[path = "../sec15_syscall_ipc.rs"]
pub mod sec15_syscall_ipc;

/// Lane 12: dispatch-argument narrowing pins — the R0.5 VM-family arms
/// must `try_from` raw u64 register args, never `as`-truncate them.
#[cfg(test)]
#[path = "../lane12_syscall_dispatch.rs"]
pub mod lane12_syscall_dispatch;
