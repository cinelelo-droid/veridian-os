//! VB1 §6 error taxonomy — the frozen v1 contract's closed error space.
//!
//! PORT (`orch/lane5-vbcontract`, from `origin/alpha/l5-linux-bridge`):
//! values verbatim from `shared/src/vbridge_contract.rs` on that branch
//! (tip `efd2a2274916efbc11a641bd5a8dd2efc2147fe`; bytes unchanged since
//! `dd71ad8b494da47e7507a75267351daea3786e9d`). Only the §6 constants
//! land here — no codec, no wire, no guest. The rest of the contract
//! (frame layout, op tables, codec, session machine) stays deferred per
//! the Wave-2 ruling: LDD guest daemon + vbridge wire stay deferred.
//!
//! `no_std`-clean and dependency-free, like the origin file (the crate
//! root already declares `#![no_std]`; nothing is imported here).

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
}
