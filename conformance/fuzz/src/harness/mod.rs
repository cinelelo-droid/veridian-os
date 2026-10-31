//! The five corpus harnesses of row 39.3 — one module per named
//! surface. Each exposes `run(input) -> String` (the corpus verdict
//! line), `run_corpus()` (replay + expected diff), `sweep(seed, iters)`
//! (deterministic structured-input generation — the guest_control
//! case families carried over), and a `#[cfg(test)]` gate.

pub mod d3_wire;
pub mod n1_vb_wire;
pub mod pci_cfg_write;
pub mod virtq_desc;
pub mod vsock_frames;
