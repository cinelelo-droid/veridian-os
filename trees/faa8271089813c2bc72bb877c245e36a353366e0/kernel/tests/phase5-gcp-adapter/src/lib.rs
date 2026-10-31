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

pub mod guest_control {
    #[path = "../../../../src/guest_control/wire.rs"]
    pub mod wire;
    #[path = "../../../../src/guest_control/state.rs"]
    pub mod state;
    #[path = "../../../../src/guest_control/adapter.rs"]
    pub mod adapter;
}
