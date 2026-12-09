//! Host-harness shim for the production Guest Control Protocol modules.
//!
//! The kernel declares `guest_control` in `kernel/src/guest_control/mod.rs`
//! with `pub mod wire; pub mod state;` plus a `#[cfg(test)]` fuzz harness.
//! This shim mounts only wire + state by `#[path]` so the r01a-host suite
//! exercises the production validation code without importing the kernel
//! fuzz harness (1M-iteration) into every full-suite run.

#[path = "../../../../src/guest_control/state.rs"]
pub mod state;
#[path = "../../../../src/guest_control/wire.rs"]
pub mod wire;
