//! VB1 — version window, classes, function classes, and the §6 error
//! taxonomy of the frozen `vbridge` guest↔`vmm` wire contract (v1).
//!
//! PORT (`orch/lane5-vbver`, from `origin/alpha/l5-linux-bridge`):
//! values verbatim from `shared/src/vbridge_contract.rs` on that branch
//! (tip `efd2a227491ef6bcb11a641bd5a8dd2efc2147fe`; bytes unchanged since
//! `dd71ad8b494da47e7507a75267351daea3786e9d`). This lane ports the
//! minimal constants slice only: the frozen version window
//! (`VB_VERSION_MIN`/`VB_VERSION_MAX`), the class codes
//! (`VB_CLASS_CTL`/`VB_CLASS_FUNC`), the v1 function-class allocations
//! (`VB_FUNC_CLASS_BLK`/`VB_FUNC_CLASS_NET`), and — so the Chief
//! Architect can union-merge with the pending `orch/lane5-vbcontract`
//! branch — the §6 error-code block recreated with identical values
//! (that branch is NOT merged at this base: `origin/solo-integration`
//! tip `048a2d3e6`; this file was absent here, which is Case A of the
//! lane brief). Only constants land here — no codec, no op tables, no
//! wire, no session machine, no guest. The rest of the contract stays
//! deferred per ADR-0016 (Wave-2 ruling: LDD guest daemon + vbridge wire
//! stay deferred until the Native Alpha path boots).
//!
//! `no_std`-clean and dependency-free, like the origin file (the crate
//! root already declares `#![no_std]`; nothing is imported here).

// ── Version window (§1) — frozen at v1, window [1,1] ────────────────

/// Inclusive version window this implementation accepts. Widening a
/// bound is a contract revision, never a silent edit.
pub const VB_VERSION_MIN: u16 = 1;
pub const VB_VERSION_MAX: u16 = 1;

// ── Classes (§5) — op spaces are per-class ───────────────────────────

/// Session/control class: lifecycle, function registry, keepalive, ERR.
pub const VB_CLASS_CTL: u16 = 0;
/// Function class: the fh-routed request/response envelope.
pub const VB_CLASS_FUNC: u16 = 1;

// ── Function classes (§4) — reserved allocations ─────────────────────

/// Block-function family — payload spec lands Phase 33.
pub const VB_FUNC_CLASS_BLK: u16 = 1;
/// Net-function family — payload spec lands Phase 34.
pub const VB_FUNC_CLASS_NET: u16 = 2;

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

// ── ERR taxonomy (§6) — closed space, contiguous 1..=VB_ERR_COUNT ────

/// Frame/payload fails to parse: bad magic, `len` below the op's
/// minimum, field past its bound, nonzero reserved, bad echo.
pub const VB_ERR_MALFORMED: u32 = 1;
/// HELLO windows admit no common version — ERR then close; an unknown
/// version is never silently absorbed.
pub const VB_ERR_UNSUPPORTED_VERSION: u32 = 2;
/// `class` undefined at the negotiated version.
pub const VB_ERR_UNKNOWN_CLASS: u32 = 3;
/// `op` undefined for the (class, version) pair — a reserved
/// `func_class` EXPORT included.
pub const VB_ERR_UNKNOWN_OP: u32 = 4;
/// Legal op, illegal state: pre-HELLO traffic, second HELLO, post-BYE
/// ops, FUNC_REQ before ATTACH_ACK, direction violation, tag reuse.
pub const VB_ERR_BAD_STATE: u32 = 5;
/// Declared `len > VB_MAX_PAYLOAD` — ERR then close.
pub const VB_ERR_OVERSIZE: u32 = 6;
/// ATTACH to an unknown export-id; FUNC_REQ/DETACH on a dead fh.
pub const VB_ERR_FUNCTION_UNKNOWN: u32 = 7;
/// The function declines a new attachment.
pub const VB_ERR_FUNCTION_BUSY: u32 = 8;
/// Response-class frame whose tag matches no in-flight request.
pub const VB_ERR_REQ_UNKNOWN: u32 = 9;
/// Request arriving past `VB_MAX_INFLIGHT`.
pub const VB_ERR_INFLIGHT_FULL: u32 = 10;
/// Internal peer fault as a typed error — the catch-all so nothing is
/// silent; also the local-surface code for epoch-abandoned requests.
pub const VB_ERR_FAULT: u32 = 11;
/// Closed code space: valid codes are exactly `1..=VB_ERR_COUNT`.
pub const VB_ERR_COUNT: u32 = 11;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn err_space_is_closed_and_contiguous() {
        let codes = [
            VB_ERR_MALFORMED,
            VB_ERR_UNSUPPORTED_VERSION,
            VB_ERR_UNKNOWN_CLASS,
            VB_ERR_UNKNOWN_OP,
            VB_ERR_BAD_STATE,
            VB_ERR_OVERSIZE,
            VB_ERR_FUNCTION_UNKNOWN,
            VB_ERR_FUNCTION_BUSY,
            VB_ERR_REQ_UNKNOWN,
            VB_ERR_INFLIGHT_FULL,
            VB_ERR_FAULT,
        ];
        assert_eq!(codes.len() as u32, VB_ERR_COUNT);
        for (i, c) in codes.iter().enumerate() {
            assert_eq!(*c, i as u32 + 1);
        }
    }

    #[test]
    fn frozen_v1_window_classes_and_families_are_literal() {
        // the frozen window is exactly [1,1]
        assert_eq!(VB_VERSION_MIN, 1);
        assert_eq!(VB_VERSION_MAX, 1);
        assert!(VB_VERSION_MIN <= VB_VERSION_MAX);
        // the two class codes
        assert_eq!(VB_CLASS_CTL, 0);
        assert_eq!(VB_CLASS_FUNC, 1);
        // the two v1 function-class allocations
        assert_eq!(VB_FUNC_CLASS_BLK, 1);
        assert_eq!(VB_FUNC_CLASS_NET, 2);
    }
}
