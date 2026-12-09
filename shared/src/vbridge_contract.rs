//! VB1 `vbridge` contract — Lane 5 Wave-6 subset recreation.
//!
//! The full contract (`vbridge_contract.rs` on
//! `origin/alpha/l5-linux-bridge`) is owned by Lane 5 Wave-3
//! (`orch/lane5-vbcontract`, still in review) and is NOT present at the
//! `origin/solo-integration` tip this branch bases on. This file
//! recreates ONLY the constants the Wave-6 decision core needs, with
//! values verified verbatim against the alpha source for union-merge:
//!
//! * `VB_VERSION_MIN` / `VB_VERSION_MAX` = 1 / 1 (frozen window [1,1]).
//! * `VB_CLASS_CTL` = 0 (session/control class).
//! * `VB_CLASS_FUNC` = 1 (fh-routed function envelope class).
//! * `VB_FUNC_CLASS_BLK` = 1 (block-function family).
//! * `VB_FUNC_CLASS_NET` = 2 (net-function family).
//!
//! Union-merge note: when Wave-3 lands its full contract file, this
//! subset is superseded by it — every value here equals the alpha
//! value, so the merge is a pure superset with no value conflicts.
//! (Case per task: BOTH `shared/src/vbridge_contract.rs` and
//! `shared/src/vb_frame_bounds.rs` are missing at tip; this file covers
//! the former. `vb_frame_bounds.rs` is NOT recreated: the decision
//! core needs no frame-bounds constants, so the path is left for
//! Wave-5 (`orch/lane5-vbframe`) with nothing to conflict.)
//!
//! `no_std`-clean and dependency-free, like the alpha source.

/// The only version this contract defines.
pub const VB_VERSION: u16 = 1;
/// Inclusive version window this implementation accepts. Widening a
/// bound is a contract revision, never a silent edit. Frozen at v1,
/// window [1,1].
pub const VB_VERSION_MIN: u16 = 1;
/// Inclusive version window upper bound (see [`VB_VERSION_MIN`]).
pub const VB_VERSION_MAX: u16 = 1;

/// Session/control class: lifecycle, function registry, keepalive, ERR.
pub const VB_CLASS_CTL: u16 = 0;
/// Function class: the fh-routed request/response envelope.
pub const VB_CLASS_FUNC: u16 = 1;

/// Block-function family — payload spec lands Phase 33.
pub const VB_FUNC_CLASS_BLK: u16 = 1;
/// Net-function family — payload spec lands Phase 34.
pub const VB_FUNC_CLASS_NET: u16 = 2;
