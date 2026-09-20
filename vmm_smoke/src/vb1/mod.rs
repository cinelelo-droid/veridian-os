//! Phase 31.5 — the VB1 codec harness (PLAN-PHASE31 row 31.5, P31-R7).
//!
//! The `vmm`-side session machine (`session`, the accepter A of
//! `kernel/docs/VBRIDGE-CONTRACT.md` §1) plus a mirrored connector-side
//! test double (`connector`, the guest `vbridge` role C), both pinned
//! against the frozen `shared/src/vbridge_contract.rs` — mounted
//! verbatim as `contract` below, so the harness can never drift on a
//! value (the contract's single-source-of-truth rule is mechanical,
//! not procedural).
//!
//! `codec` holds the shared decode/emit/tag machinery both ends use;
//! `pipe` the in-process byte-stream pair the round-trip and fuzz legs
//! ride (§2's stream abstraction — reliable, ordered, full-duplex;
//! the AF_VSOCK-over-virtio-vsock binding itself is K-parked).
//!
//! Everything is `no_std` domain code with no allocation: all tables
//! are fixed-capacity — the contract's bounded-everything rule
//! (`VB_MAX_INFLIGHT`, `VB_NAME_MAX`, `VB_ERR_DETAIL_MAX`, the closed
//! op/ERR spaces) is enforced with named ERR codes, never a panic and
//! never a silent drop (EN-03, §7). Dormant-compiled in `vmm_smoke`
//! like `boot/`; host pins `r31_5` mount this tree verbatim.

#[path = "../../../shared/src/vbridge_contract.rs"]
pub mod contract;

pub mod codec;
pub mod connector;
pub mod pipe;
pub mod session;
