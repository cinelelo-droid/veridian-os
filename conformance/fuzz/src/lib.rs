//! Phase 39.3 — host-side fuzz harnesses over the Phase-7-era
//! hostile-input surfaces (ratified PLAN-PHASE39 row 39.3).
//!
//! The surfaces under test are PRODUCTION parsers compiled for the
//! host: the `shared/` wire contracts the LDD consumes, plus the pure
//! `core` device-model machinery in `vmm_smoke/src/virtio` and
//! `vmm_smoke/src/pt` mounted verbatim (the same `#[path]` mechanism
//! `kernel/tests/r01a-host` uses). Nothing here is a re-implementation
//! of the wire — the harnesses only drive the real entry points with
//! adversarial bytes and record the typed verdicts.
//!
//! Corpus layout and input encodings: `README.md` and each harness's
//! module docs. Verdicts land in `corpus/<harness>/expected.txt`;
//! a deviation — new error name, dropped invariant, panic — is a
//! FINDINGS.md row, never a silent fix (P39-R8).

#![forbid(unsafe_code)]

pub use veridian_shared::{d3_contract, d3_session, g3_contract, syscall_abi};

#[path = "../../../vmm_smoke/src/virtio/mod.rs"]
pub mod vmm_virtio;

#[path = "../../../vmm_smoke/src/pt/mod.rs"]
pub mod vmm_pt;

#[allow(dead_code)] // mounted production tree — we drive a narrower API surface than the host suite
#[path = "../../../vmm_smoke/src/vb1/mod.rs"]
pub mod vmm_vb1;

pub mod corpus;
pub mod harness;
pub mod host;
pub mod prng;
