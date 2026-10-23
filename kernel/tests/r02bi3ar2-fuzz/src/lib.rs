//! Host-only facade for libFuzzer fuzzing of the R2 packed epoch-state-cause
//! CAS authority (`bootstrap_slot.rs`).
//!
//! The production module depends only on `core` and on
//! `crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId`. This facade
//! re-exports that model and includes the production sources by path, so the
//! fuzz targets exercise the exact same classifiers and CAS logic as the
//! kernel — not a rewritten copy.

// no_std for the libFuzzer targets; std under `cargo test` because the
// #[path]-mounted production madt.rs carries a #[cfg(test)] module that uses
// `std::vec!` / `std::vec::Vec` (the kernel never compiles that module on
// host itself — r01a-host and this facade are its only test hosts).
#![cfg_attr(not(test), no_std)]

// Re-export the logical CPU model the production slot resolves against.
pub mod arch {
    pub mod x86_64 {
        pub mod smp_bootstrap_model {
            pub use crate::r02b_model::*;
        }
    }
}

#[path = "../../../src/arch/x86_64/smp_bootstrap_model.rs"]
pub mod r02b_model;

// Production R2 packed-word CAS authority (single atomic word, no_std core-only).
#[path = "../../../src/arch/x86_64/bootstrap_slot.rs"]
pub mod r02bi2_slot;

// Production ACPI MADT parser/normalizer (core + heapless only, no crate:: refs)
// and the frozen-topology model it feeds (smp_bootstrap_model.rs). Included by
// path so the fuzz target exercises the exact production sources, not a copy.
#[path = "../../../src/acpi/madt.rs"]
pub mod acpi_madt;