//! Host-test mirror of `virtio-test-support` @ 11b09fe3 (test-only helpers).
//!
//! Ported by adaptation (Path A) from the sealed
//! `veridian-virtio-core-sandbox` (PHASE2-SANDBOX-BASELINE §1.3). The sandbox
//! gates these modules behind its `std` feature; the host harness is a `std`
//! crate, so the gate is dropped here. `#![forbid(unsafe_code)]` is preserved.

#![forbid(unsafe_code)]
#![allow(dead_code)]

pub mod byte_memory;
pub mod recording_memory;

pub use byte_memory::{
    ByteMemory, ByteMemoryCell, ByteRegion, MemoryTraceEvent, ReadCall, WriteCall,
};
pub use recording_memory::{AllowedRegion, RecordingMemoryCell, ValidateCall};

pub use crate::virtio::core::VERSION as CORE_VERSION;

/// Test-support phase marker.
pub const PHASE: &str = "VIO-5-support";

/// Placeholder invariant ID list used by documentation cross-checks.
pub const DOCUMENTED_ENGINEERING_INVARIANTS: &[&str] = &["EN-01", "EN-02", "EN-04", "EN-05"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engineering_invariants_listed() {
        assert!(DOCUMENTED_ENGINEERING_INVARIANTS.contains(&"EN-01"));
        assert!(DOCUMENTED_ENGINEERING_INVARIANTS.contains(&"EN-05"));
    }
}
