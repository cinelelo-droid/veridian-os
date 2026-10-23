//! Lane 05 (linux-bridge) host-test harness for the GCP transport adapter.
//!
//! Re-hosts the production `kernel/src/guest_control/` modules by `#[path]`
//! so host tests exercise the exact shipped wire format, the deterministic
//! protocol state machines, and the transport-neutral adapter core
//! (`adapter.rs`) — no kernel stubs or forks.
//!
//! Compiling `wire`/`state` here also runs their in-crate `#[cfg(test)]`
//! suites unmodified under this harness.

#![allow(dead_code)]
#![allow(unused_imports)]
#![allow(clippy::all)]

// The directory is named on the inline module itself (resolved from this
// crate's src/ dir to kernel/src/guest_control/) rather than per-file paths
// of the form `../../../../src/guest_control/wire.rs`: those are resolved
// against the *non-existent* directory src/guest_control/, which Windows
// normalises lexically but POSIX hosts (Linux/WSL) reject with "couldn't find
// file". Same production files, portable on both.
#[path = "../../../src/guest_control"]
pub mod guest_control {
    pub mod wire;
    pub mod state;
    pub mod adapter;
}
