//! VB1 §2 frame/size/count bounds — the frozen v1 contract's static limits.
//!
//! PORT (`orch/lane5-vbframe`, from `origin/alpha/l5-linux-bridge`):
//! values verbatim from `shared/src/vbridge_contract.rs` on that branch
//! (tip `efd2a2274`; file bytes unchanged since `dd71ad8b4` — verified by
//! `git diff dd71ad8b4 origin/alpha/l5-linux-bridge --
//! shared/src/vbridge_contract.rs`, empty: zero drift). Only the §2
//! size/count bounds land here — no codec, no wire, no session machine,
//! no guest (all deferred per ADR-0016).
//!
//! UNION-MERGE NOTE: `shared/src/vbridge_contract.rs` is absent at this
//! base (`origin/solo-integration` tip `5c84aa81c`) — Case B of the lane
//! brief — because the sibling lanes are still in review, NOT merged:
//! `orch/lane5-vbcontract` ports only the §6 error codes, and
//! `orch/lane5-vbver` (Case A recreate) ports the version window,
//! classes, function classes, plus the §6 block. This file claims a
//! disjoint slice (the §2 bounds), so the three-way union is the full
//! §1+§2+§5+§6 constant surface with no overlapping items to conflict
//! on. The pure validators over these bounds live in
//! [`crate::vb_frame_bounds`].
//!
//! `no_std`-clean and dependency-free, like the origin file (the crate
//! root already declares `#![no_std]`; nothing is imported here).

// ── Frame layout (§2): 16-byte LE header + len payload bytes ─────────

/// Header size in bytes: {magic:u32, len:u32, class:u16, op:u16,
/// tag:u32}.
pub const VB_HDR_LEN: usize = 16;
/// `len` counts payload bytes only; anything larger is
/// `VB_ERR_OVERSIZE` then close (no stream resync is defined).
pub const VB_MAX_PAYLOAD: u32 = 64 * 1024;
/// Largest accepted frame on the wire.
pub const VB_MAX_FRAME: usize = VB_HDR_LEN + VB_MAX_PAYLOAD as usize;
/// EXPORT name ceiling.
pub const VB_NAME_MAX: u32 = 32;
/// ERR optional-detail ceiling.
pub const VB_ERR_DETAIL_MAX: u32 = 256;
/// Outstanding request-tags a sender may hold; past this a request is
/// `VB_ERR_INFLIGHT_FULL`, never a drop.
pub const VB_MAX_INFLIGHT: u32 = 64;
