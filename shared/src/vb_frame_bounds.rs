//! Pure static validators over the VB1 §2 frame/size/count bounds.
//!
//! PORT (`orch/lane5-vbframe`): total, allocation-free predicates over
//! *lengths only* — no buffers, no parsing, no I/O. Each check names
//! its bound on failure with a distinct [`VbBoundErr`] variant, so a
//! caller (and the typed ERR surface) can tell the bounds apart without
//! inspecting a payload. The bounds themselves live in
//! [`crate::vbridge_contract`]; this module only reads them.
//!
//! Codec, wire/session machine, and guest daemon stay deferred per
//! ADR-0016 — this module never touches bytes on any wire.
//!
//! # For the future codec implementer
//!
//! When the ADR-0016 codec lands and can read a frame header plus
//! the declared tail length off the wire (EXPORT `name_len`, ERR
//! detail length, FUNC opaque args/body length; `0` for
//! fixed-layout ops), call [`check_op_frame_lengths`] **once**,
//! before dispatch, with `(class, op, payload_len, tail_len)`.
//! That is the whole length-validation step: do not re-compose
//! the individual checks at the call site. `class` must be passed
//! explicitly because op numerics overlap per class by design.
//!
//! Refusal precedence inside that call (first refusal wins, each
//! layer kept distinct in [`VbFrameLenErr`] for §6 ERR mapping):
//! 1. §5 op-space — unknown class, unknown op, payload below the
//!    op's fixed-prefix minimum;
//! 2. §2 payload bound — oversize;
//! 3. tail cap, EXPORT/ERR only — an over-cap tail reports the
//!    cap even if it also would not fit;
//! 4. cross-field fit — `prefix + tail_len <= payload_len`, for
//!    every op (trailing slack past prefix + tail is allowed).
//!
//! §6 ERR mapping for the caller: `Op(UnknownClass)` →
//! `VB_ERR_UNKNOWN_CLASS`, `Op(UnknownOp)` → `VB_ERR_UNKNOWN_OP`,
//! `Op(PayloadBelowMin)` → `VB_ERR_MALFORMED`,
//! `Bound(PayloadOversize)` → `VB_ERR_OVERSIZE` (then close, per
//! §2), and `Bound(NameOversize)` / `Bound(ErrDetailOversize)` /
//! `Bound(TailExceedsPayload)` → `VB_ERR_MALFORMED` (the contract's
//! "field past its bound" case). The contract
//! ([`crate::vbridge_contract`]) states each length rule separately
//! and no precedence for combined violations; the order above is
//! the definition, recorded in that module's header as well. Note
//! the consequence: oversize combined with an unknown class/op
//! reports the op-space refusal first, not oversize-close.
//!
//! What stays deferred: reading `name_len`/detail (or any field)
//! from actual wire bytes, framing, and the session machine —
//! all ADR-0016. Until then nothing calls the composed entry:
//! `vb_decide::dispatch` carries no lengths at all (its
//! EXPORT/ERR variants hold no `name_len`/detail), so there is
//! no existing call site to wire, and dispatch semantics are
//! unchanged by anything in this module. The narrower
//! [`check_export_name_fit`]/[`check_err_detail_fit`] helpers
//! remain for a caller that already knows it holds an EXPORT or
//! ERR frame; new code should prefer the single entry above.
//!
//! `no_std`-clean and dependency-free (the crate root already declares
//! `#![no_std]`); every validator is `const fn` so table bounds and
//! static asserts can reuse them.

use crate::vb_decide::{VbOpError, check_op_payload, op_min_payload};
use crate::vbridge_contract::{
    VB_CLASS_CTL, VB_ERR_DETAIL_MAX, VB_ERR_INFLIGHT_FULL, VB_ERR_MALFORMED, VB_ERR_OVERSIZE,
    VB_ERR_UNKNOWN_CLASS, VB_ERR_UNKNOWN_OP, VB_HDR_LEN, VB_MAX_FRAME, VB_MAX_INFLIGHT,
    VB_MAX_PAYLOAD, VB_NAME_MAX, VB_OP_ERR, VB_OP_EXPORT,
};

/// Compile-time pin: the frame bound is exactly header + max payload.
const _: () = assert!(VB_MAX_FRAME == VB_HDR_LEN + VB_MAX_PAYLOAD as usize);

/// Which §2 bound a length check failed against. One variant per bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VbBoundErr {
    /// `detail.len() > VB_ERR_DETAIL_MAX`.
    ErrDetailOversize,
    /// Payload `len > VB_MAX_PAYLOAD`.
    PayloadOversize,
    /// Whole-frame bytes `> VB_MAX_FRAME`.
    FrameOversize,
    /// `name_len > VB_NAME_MAX`.
    NameOversize,
    /// Outstanding-tag count `> VB_MAX_INFLIGHT`.
    InflightFull,
    /// Declared variable tail does not fit the payload carrying it:
    /// `prefix_len + tail_len > payload_len` (cross-field; no single
    /// length bound above can see this).
    TailExceedsPayload,
}

/// ERR optional-detail length check: `len <= VB_ERR_DETAIL_MAX`.
pub const fn check_err_detail_len(len: u32) -> Result<(), VbBoundErr> {
    if len > VB_ERR_DETAIL_MAX {
        Err(VbBoundErr::ErrDetailOversize)
    } else {
        Ok(())
    }
}

/// Payload length check: `len <= VB_MAX_PAYLOAD`.
pub const fn check_payload_len(len: u32) -> Result<(), VbBoundErr> {
    if len > VB_MAX_PAYLOAD {
        Err(VbBoundErr::PayloadOversize)
    } else {
        Ok(())
    }
}

/// Whole-frame size check: `size <= VB_MAX_FRAME` (header + payload).
pub const fn check_frame_size(size: usize) -> Result<(), VbBoundErr> {
    if size > VB_MAX_FRAME {
        Err(VbBoundErr::FrameOversize)
    } else {
        Ok(())
    }
}

/// EXPORT name length check: `len <= VB_NAME_MAX`.
pub const fn check_name_len(len: u32) -> Result<(), VbBoundErr> {
    if len > VB_NAME_MAX {
        Err(VbBoundErr::NameOversize)
    } else {
        Ok(())
    }
}

/// Outstanding request-tag count check: `count <= VB_MAX_INFLIGHT`.
pub const fn check_inflight(count: u32) -> Result<(), VbBoundErr> {
    if count > VB_MAX_INFLIGHT {
        Err(VbBoundErr::InflightFull)
    } else {
        Ok(())
    }
}

// ── Cross-field tail fit (wave 47, lane 5) ────────────────────────
//
// The single-length checks above cannot see a declared variable tail
// that overruns the payload carrying it: a 32-byte EXPORT name inside
// a 4-byte payload passes `check_name_len`, `check_payload_len` and
// the §5 minimum alike. The validators below close that gap as pure
// length arithmetic — still no bytes, no parsing, no codec (ADR-0016
// unchanged); a future codec/call site composes them with the §2
// bounds here and `vb_decide::check_op_payload` (§5 minimum).

/// EXPORT fixed prefix: `{func_class:u16, name_len:u16}` before
/// `name[name_len]` (contract layout on `VB_OP_EXPORT`).
pub const VB_EXPORT_PREFIX_LEN: u32 = 4;

/// ERR fixed prefix: `{code:u32, orig_class:u16, orig_op:u16}` before
/// `detail[..]` (contract layout on `VB_OP_ERR`).
pub const VB_ERR_PREFIX_LEN: u32 = 8;

/// Cross-field fit: the declared tail fits the payload carrying it,
/// `prefix_len + tail_len <= payload_len`. Overflow-safe for any
/// `u32` inputs (no addition is performed). This checks fit only —
/// tail caps ([`check_name_len`]/[`check_err_detail_len`]), the
/// payload bound ([`check_payload_len`]) and the §5 minimum stay
/// their own checks, to be composed by the caller.
pub const fn check_tail_fit(
    prefix_len: u32,
    tail_len: u32,
    payload_len: u32,
) -> Result<(), VbBoundErr> {
    if prefix_len > payload_len || tail_len > payload_len - prefix_len {
        Err(VbBoundErr::TailExceedsPayload)
    } else {
        Ok(())
    }
}

/// EXPORT composition: name cap (§2) then cross-field fit against
/// the payload. Cap refusal wins, so an over-cap name is reported
/// as [`VbBoundErr::NameOversize`] even if it also would not fit.
pub const fn check_export_name_fit(name_len: u32, payload_len: u32) -> Result<(), VbBoundErr> {
    match check_name_len(name_len) {
        Ok(()) => check_tail_fit(VB_EXPORT_PREFIX_LEN, name_len, payload_len),
        Err(e) => Err(e),
    }
}

/// ERR composition: detail cap (§2) then cross-field fit against
/// the payload. Cap refusal wins, as above.
pub const fn check_err_detail_fit(detail_len: u32, payload_len: u32) -> Result<(), VbBoundErr> {
    match check_err_detail_len(detail_len) {
        Ok(()) => check_tail_fit(VB_ERR_PREFIX_LEN, detail_len, payload_len),
        Err(e) => Err(e),
    }
}

// ── Composed single-entry frame-length validator (wave 47) ───────
//
// No existing call site knows both a declared tail length and the
// payload length: `vb_decide::dispatch` variants for EXPORT/ERR
// carry no lengths at all, and the codec that would parse
// `name_len`/`detail` off the wire stays deferred (ADR-0016). So
// instead of wiring the fit checks into a call site that does not
// exist, this is the one entry a future codec calls once it holds
// `(class, op, payload_len, tail_len)` — still pure lengths, no
// bytes read, no dispatch semantics decided here.

/// Which layer of [`check_op_frame_lengths`] refused: the §5
/// op-space checks or a §2 length bound. Kept distinct so the
/// caller can map each to its §6 ERR code without re-deriving it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VbFrameLenErr {
    /// §5 refusal: unknown class, unknown op, or payload below
    /// the op's fixed-prefix minimum.
    Op(VbOpError),
    /// §2 refusal: payload oversize, tail over its cap, or a
    /// declared tail that does not fit the payload.
    Bound(VbBoundErr),
}

/// Validate every length a frame declares, in one call:
/// `(class, op)` identity, `payload_len`, and `tail_len` — the
/// declared variable-tail length beyond the op's fixed prefix
/// (EXPORT `name_len`, ERR detail length, FUNC opaque args/body
/// length; `0` for fixed-layout ops).
///
/// `class` is explicit because op numerics overlap per class by
/// design (`(FUNC, 0x0001)` is FUNC_REQ, `(CTL, 0x0001)` HELLO),
/// so a bare op cannot identify the layout being validated.
///
/// Precedence (first refusal wins, documented and pinned):
/// 1. §5 op-space ([`check_op_payload`]): unknown class, then
///    unknown op, then payload below the fixed-prefix minimum.
/// 2. §2 payload bound ([`check_payload_len`]): oversize.
/// 3. Tail cap, EXPORT/ERR only ([`check_name_len`] /
///    [`check_err_detail_len`]): an over-cap tail is reported as
///    the cap even if it also would not fit.
/// 4. Cross-field fit ([`check_tail_fit`] with the op's minimum
///    as prefix): `min + tail_len <= payload_len`. Applies to
///    every op, so a nonzero declared tail on a fixed-layout op
///    must still fit; trailing slack past prefix + tail is
///    allowed, as the composed window already permits payloads
///    above the minimum.
///
/// Valid inputs under the individual checks stay valid here; the
/// only newly refused shapes are the cross-field ones no single
/// check could see. Overflow-safe for any `u32` inputs.
pub const fn check_op_frame_lengths(
    class: u16,
    op: u16,
    payload_len: u32,
    tail_len: u32,
) -> Result<(), VbFrameLenErr> {
    if let Err(e) = check_op_payload(class, op, payload_len) {
        return Err(VbFrameLenErr::Op(e));
    }
    if let Err(e) = check_payload_len(payload_len) {
        return Err(VbFrameLenErr::Bound(e));
    }
    // Step 1 passed, so the op is defined and has a minimum.
    let prefix_len = match op_min_payload(class, op) {
        Some(min) => min,
        None => return Err(VbFrameLenErr::Op(VbOpError::UnknownOp)),
    };
    if class == VB_CLASS_CTL && op == VB_OP_EXPORT {
        if let Err(e) = check_name_len(tail_len) {
            return Err(VbFrameLenErr::Bound(e));
        }
    } else if class == VB_CLASS_CTL && op == VB_OP_ERR {
        if let Err(e) = check_err_detail_len(tail_len) {
            return Err(VbFrameLenErr::Bound(e));
        }
    }
    match check_tail_fit(prefix_len, tail_len, payload_len) {
        Ok(()) => Ok(()),
        Err(e) => Err(VbFrameLenErr::Bound(e)),
    }
}

// ── §6 ERR mapping (wave 47, lane 5) ──────────────────────────────
//
// The mapping below was previously documented only in prose (module
// header here and in `vbridge_contract`); a future codec would have
// had to re-derive it at the call site, with nothing stopping drift.
// These pure functions are that mapping, exhaustive by construction:
// no wildcard arm, so a new refusal variant fails compilation until
// its §6 code is decided. Dispatch is untouched — it carries no
// lengths and never produces these errors.

/// §6 ERR code for a §5 op-space refusal.
pub const fn vb_op_error_code(e: VbOpError) -> u32 {
    match e {
        VbOpError::UnknownClass => VB_ERR_UNKNOWN_CLASS,
        VbOpError::UnknownOp => VB_ERR_UNKNOWN_OP,
        // `len` below the op's minimum: the contract's parse-failure
        // case.
        VbOpError::PayloadBelowMin => VB_ERR_MALFORMED,
    }
}

/// §6 ERR code for a §2 bound refusal. Covers every [`VbBoundErr`],
/// including the two [`check_op_frame_lengths`] never produces
/// (`FrameOversize`, `InflightFull`) so callers of the individual
/// checks map through the same table.
pub const fn vb_bound_err_code(e: VbBoundErr) -> u32 {
    match e {
        // Declared `len > VB_MAX_PAYLOAD`: ERR then close (§2).
        VbBoundErr::PayloadOversize => VB_ERR_OVERSIZE,
        // Whole frame past header + max payload is the same §2
        // oversize refusal.
        VbBoundErr::FrameOversize => VB_ERR_OVERSIZE,
        // "Field past its bound" (§6 `VB_ERR_MALFORMED`).
        VbBoundErr::NameOversize => VB_ERR_MALFORMED,
        VbBoundErr::ErrDetailOversize => VB_ERR_MALFORMED,
        VbBoundErr::TailExceedsPayload => VB_ERR_MALFORMED,
        // Past `VB_MAX_INFLIGHT`: a typed refusal, never a drop.
        VbBoundErr::InflightFull => VB_ERR_INFLIGHT_FULL,
    }
}

/// §6 ERR code for a composed-validator refusal — the single
/// mapping a future codec applies to [`check_op_frame_lengths`]
/// failures before answering ERR.
pub const fn vb_frame_len_err_code(e: VbFrameLenErr) -> u32 {
    match e {
        VbFrameLenErr::Op(op) => vb_op_error_code(op),
        VbFrameLenErr::Bound(bound) => vb_bound_err_code(bound),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frozen_bounds_are_literal() {
        // Drift pins: the ported values verbatim from
        // `origin/alpha/l5-linux-bridge` (`dd71ad8b4`, zero drift).
        assert_eq!(VB_HDR_LEN, 16);
        assert_eq!(VB_MAX_PAYLOAD, 64 * 1024);
        assert_eq!(VB_MAX_FRAME, 16 + 64 * 1024);
        assert_eq!(VB_NAME_MAX, 32);
        assert_eq!(VB_ERR_DETAIL_MAX, 256);
        assert_eq!(VB_MAX_INFLIGHT, 64);
    }

    #[test]
    fn err_detail_bound_pins() {
        assert_eq!(check_err_detail_len(0), Ok(()));
        assert_eq!(check_err_detail_len(VB_ERR_DETAIL_MAX), Ok(()));
        assert_eq!(
            check_err_detail_len(VB_ERR_DETAIL_MAX + 1),
            Err(VbBoundErr::ErrDetailOversize)
        );
    }

    #[test]
    fn payload_bound_pins() {
        assert_eq!(check_payload_len(0), Ok(()));
        assert_eq!(check_payload_len(VB_MAX_PAYLOAD), Ok(()));
        assert_eq!(
            check_payload_len(VB_MAX_PAYLOAD + 1),
            Err(VbBoundErr::PayloadOversize)
        );
    }

    #[test]
    fn frame_bound_pins() {
        assert_eq!(check_frame_size(0), Ok(()));
        assert_eq!(check_frame_size(VB_MAX_FRAME), Ok(()));
        assert_eq!(
            check_frame_size(VB_MAX_FRAME + 1),
            Err(VbBoundErr::FrameOversize)
        );
    }

    #[test]
    fn name_bound_pins() {
        assert_eq!(check_name_len(0), Ok(()));
        assert_eq!(check_name_len(VB_NAME_MAX), Ok(()));
        assert_eq!(
            check_name_len(VB_NAME_MAX + 1),
            Err(VbBoundErr::NameOversize)
        );
    }

    #[test]
    fn inflight_bound_pins() {
        assert_eq!(check_inflight(0), Ok(()));
        assert_eq!(check_inflight(VB_MAX_INFLIGHT), Ok(()));
        assert_eq!(
            check_inflight(VB_MAX_INFLIGHT + 1),
            Err(VbBoundErr::InflightFull)
        );
    }

    // ── Wave 47 (lane 5): §2 × §5 length-validator composition ──
    //
    // `vb_decide::check_op_payload` owns only the §5 minimum and
    // documents that oversize stays here, to be composed at the
    // future call site. That composition contract was unpinned:
    // nothing proved the accepted window is exactly
    // `[op_min_payload, VB_MAX_PAYLOAD]`, nor that the op check
    // alone does NOT refuse oversize. These tests pin the composed
    // window over every known (class, op) — HELLO plus every
    // dispatchable kind — and the variable-tail cross-field fit
    // no single validator catches, now closed by `check_tail_fit`
    // and its EXPORT/ERR wrappers above (still pure lengths;
    // codec stays deferred per ADR-0016).

    use crate::vb_decide::{
        VB_FUNC_OUTSTANDING_CAP, VbDispatchOp, VbOpError, check_op_payload, op_min_payload,
    };
    use crate::vbridge_contract::{
        VB_CLASS_CTL, VB_CLASS_FUNC, VB_OP_DETACH_ACK, VB_OP_ERR, VB_OP_EXPORT, VB_OP_FUNC_REQ,
        VB_OP_HELLO, VB_OP_PING,
    };

    #[test]
    fn composed_length_window_is_exactly_min_to_max_payload_every_known_op() {
        // HELLO owns the session path, not dispatch, but its §5
        // minimum composes with the same §2 bounds.
        let mut pairs = [(VB_CLASS_CTL, VB_OP_HELLO); 15];
        for (i, op) in VbDispatchOp::ALL.iter().enumerate() {
            pairs[i + 1] = (op.class(), op.op());
        }
        for (class, op) in pairs {
            let min = op_min_payload(class, op).expect("known op has a minimum");
            assert!(min <= VB_MAX_PAYLOAD, "min {min} exceeds payload bound");
            // Both window edges pass all three composed checks.
            for len in [min, VB_MAX_PAYLOAD] {
                assert_eq!(check_op_payload(class, op, len), Ok(()));
                assert_eq!(check_payload_len(len), Ok(()));
                assert_eq!(check_frame_size(VB_HDR_LEN + len as usize), Ok(()));
            }
            // One below the minimum: §5 refuses, §2 bounds pass —
            // the refusal is the op check's alone.
            if min > 0 {
                assert_eq!(
                    check_op_payload(class, op, min - 1),
                    Err(VbOpError::PayloadBelowMin)
                );
                assert_eq!(check_payload_len(min - 1), Ok(()));
                assert_eq!(check_frame_size(VB_HDR_LEN + (min - 1) as usize), Ok(()));
            }
            // One past the payload bound: the op check alone still
            // passes (it owns no upper bound — composition is
            // mandatory), while both §2 checks refuse typed.
            let over = VB_MAX_PAYLOAD + 1;
            assert_eq!(check_op_payload(class, op, over), Ok(()));
            assert_eq!(check_payload_len(over), Err(VbBoundErr::PayloadOversize));
            assert_eq!(
                check_frame_size(VB_HDR_LEN + over as usize),
                Err(VbBoundErr::FrameOversize)
            );
        }
    }

    #[test]
    fn type_maxima_refused_by_bounds_not_by_op_check() {
        // A forged u32::MAX payload length satisfies every §5
        // minimum; only the §2 bound refuses it. Same shape at
        // every other bound's type maximum, each with its own
        // distinct variant.
        assert_eq!(
            check_op_payload(VB_CLASS_CTL, VB_OP_HELLO, u32::MAX),
            Ok(())
        );
        assert_eq!(
            check_payload_len(u32::MAX),
            Err(VbBoundErr::PayloadOversize)
        );
        assert_eq!(check_frame_size(usize::MAX), Err(VbBoundErr::FrameOversize));
        assert_eq!(
            check_err_detail_len(u32::MAX),
            Err(VbBoundErr::ErrDetailOversize)
        );
        assert_eq!(check_name_len(u32::MAX), Err(VbBoundErr::NameOversize));
        assert_eq!(check_inflight(u32::MAX), Err(VbBoundErr::InflightFull));
    }

    #[test]
    fn variable_tail_cross_field_fit_now_refused() {
        // Largest legitimate EXPORT / ERR payloads (fixed prefix +
        // capped tail) sit far inside the payload bound. The fixed
        // prefixes are exactly the §5 minima (tail may be empty).
        let export_min = op_min_payload(VB_CLASS_CTL, VB_OP_EXPORT).unwrap();
        let err_min = op_min_payload(VB_CLASS_CTL, VB_OP_ERR).unwrap();
        assert_eq!(VB_EXPORT_PREFIX_LEN, export_min);
        assert_eq!(VB_ERR_PREFIX_LEN, err_min);
        assert_eq!(export_min + VB_NAME_MAX, 36);
        assert_eq!(err_min + VB_ERR_DETAIL_MAX, 264);
        assert_eq!(check_payload_len(export_min + VB_NAME_MAX), Ok(()));
        assert_eq!(check_payload_len(err_min + VB_ERR_DETAIL_MAX), Ok(()));
        // A max-length name/detail declared inside a minimum-length
        // payload still passes every individual validator (§2 caps,
        // §5 minimum) — but the cross-field fit check now refuses
        // it typed, closing the gap this test previously pinned.
        assert_eq!(check_name_len(VB_NAME_MAX), Ok(()));
        assert_eq!(
            check_op_payload(VB_CLASS_CTL, VB_OP_EXPORT, export_min),
            Ok(())
        );
        assert_eq!(
            check_export_name_fit(VB_NAME_MAX, export_min),
            Err(VbBoundErr::TailExceedsPayload)
        );
        assert_eq!(check_err_detail_len(VB_ERR_DETAIL_MAX), Ok(()));
        assert_eq!(check_op_payload(VB_CLASS_CTL, VB_OP_ERR, err_min), Ok(()));
        assert_eq!(
            check_err_detail_fit(VB_ERR_DETAIL_MAX, err_min),
            Err(VbBoundErr::TailExceedsPayload)
        );
        // Fully composed (§5 min + §2 payload bound + fit) the
        // largest legitimate payloads pass every check.
        for (op, payload) in [
            (VB_OP_EXPORT, export_min + VB_NAME_MAX),
            (VB_OP_ERR, err_min + VB_ERR_DETAIL_MAX),
        ] {
            assert_eq!(check_op_payload(VB_CLASS_CTL, op, payload), Ok(()));
            assert_eq!(check_payload_len(payload), Ok(()));
        }
        assert_eq!(
            check_export_name_fit(VB_NAME_MAX, export_min + VB_NAME_MAX),
            Ok(())
        );
        assert_eq!(
            check_err_detail_fit(VB_ERR_DETAIL_MAX, err_min + VB_ERR_DETAIL_MAX),
            Ok(())
        );
    }

    #[test]
    fn tail_fit_boundaries_exact_one_over_zero_and_overflow() {
        // Exact fit passes; one byte over refuses typed.
        assert_eq!(check_tail_fit(4, 32, 36), Ok(()));
        assert_eq!(
            check_tail_fit(4, 32, 35),
            Err(VbBoundErr::TailExceedsPayload)
        );
        assert_eq!(
            check_tail_fit(4, 33, 36),
            Err(VbBoundErr::TailExceedsPayload)
        );
        // Zero tail: payload need only carry the prefix.
        assert_eq!(check_tail_fit(4, 0, 4), Ok(()));
        assert_eq!(check_tail_fit(0, 0, 0), Ok(()));
        assert_eq!(check_tail_fit(4, 0, 3), Err(VbBoundErr::TailExceedsPayload));
        // Prefix alone overrunning the payload refuses even with
        // an empty tail; trailing slack beyond the tail is fine
        // (fit is a floor on payload length, not equality).
        assert_eq!(check_tail_fit(4, 1, 64), Ok(()));
        // Type maxima: no overflow, always a typed refusal unless
        // the payload genuinely carries prefix + tail.
        assert_eq!(check_tail_fit(u32::MAX, 0, u32::MAX), Ok(()));
        assert_eq!(
            check_tail_fit(u32::MAX, 1, u32::MAX),
            Err(VbBoundErr::TailExceedsPayload)
        );
        assert_eq!(
            check_tail_fit(4, u32::MAX, u32::MAX),
            Err(VbBoundErr::TailExceedsPayload)
        );
        assert_eq!(check_tail_fit(0, u32::MAX, u32::MAX), Ok(()));
    }

    #[test]
    fn tail_fit_wrappers_cap_precedence_and_boundaries() {
        // EXPORT: exact fit / one over / zero name.
        assert_eq!(check_export_name_fit(32, 36), Ok(()));
        assert_eq!(
            check_export_name_fit(32, 35),
            Err(VbBoundErr::TailExceedsPayload)
        );
        assert_eq!(check_export_name_fit(0, VB_EXPORT_PREFIX_LEN), Ok(()));
        assert_eq!(
            check_export_name_fit(0, VB_EXPORT_PREFIX_LEN - 1),
            Err(VbBoundErr::TailExceedsPayload)
        );
        // Over-cap name reports the cap, even in a payload that
        // could carry it and in one that could not.
        assert_eq!(
            check_export_name_fit(VB_NAME_MAX + 1, 4096),
            Err(VbBoundErr::NameOversize)
        );
        assert_eq!(
            check_export_name_fit(u32::MAX, 4),
            Err(VbBoundErr::NameOversize)
        );
        // ERR: exact fit / one over / zero detail / cap precedence.
        assert_eq!(check_err_detail_fit(256, 264), Ok(()));
        assert_eq!(
            check_err_detail_fit(256, 263),
            Err(VbBoundErr::TailExceedsPayload)
        );
        assert_eq!(check_err_detail_fit(0, VB_ERR_PREFIX_LEN), Ok(()));
        assert_eq!(
            check_err_detail_fit(0, VB_ERR_PREFIX_LEN - 1),
            Err(VbBoundErr::TailExceedsPayload)
        );
        assert_eq!(
            check_err_detail_fit(VB_ERR_DETAIL_MAX + 1, 4096),
            Err(VbBoundErr::ErrDetailOversize)
        );
        // Fit alone does not enforce the payload bound: a fitting
        // tail in an oversize payload passes here and is refused
        // by check_payload_len in composition.
        assert_eq!(check_export_name_fit(32, VB_MAX_PAYLOAD + 1), Ok(()));
        assert_eq!(
            check_payload_len(VB_MAX_PAYLOAD + 1),
            Err(VbBoundErr::PayloadOversize)
        );
    }

    #[test]
    fn op_frame_lengths_window_every_known_op() {
        // The composed entry accepts exactly the window the
        // individual checks accept (tail 0): [min, VB_MAX_PAYLOAD]
        // for HELLO plus every dispatchable kind, with typed
        // refusals on both sides.
        let mut pairs = [(VB_CLASS_CTL, VB_OP_HELLO); 15];
        for (i, op) in VbDispatchOp::ALL.iter().enumerate() {
            pairs[i + 1] = (op.class(), op.op());
        }
        for (class, op) in pairs {
            let min = op_min_payload(class, op).expect("known op has a minimum");
            assert_eq!(check_op_frame_lengths(class, op, min, 0), Ok(()));
            assert_eq!(check_op_frame_lengths(class, op, VB_MAX_PAYLOAD, 0), Ok(()));
            if min > 0 {
                assert_eq!(
                    check_op_frame_lengths(class, op, min - 1, 0),
                    Err(VbFrameLenErr::Op(VbOpError::PayloadBelowMin))
                );
            }
            assert_eq!(
                check_op_frame_lengths(class, op, VB_MAX_PAYLOAD + 1, 0),
                Err(VbFrameLenErr::Bound(VbBoundErr::PayloadOversize))
            );
            assert_eq!(
                check_op_frame_lengths(class, op, u32::MAX, 0),
                Err(VbFrameLenErr::Bound(VbBoundErr::PayloadOversize))
            );
        }
        // §5 identity refusals beat §2 oversize: an undefined
        // (class, op) is reported as such even with a forged
        // oversize payload and tail.
        assert_eq!(
            check_op_frame_lengths(0xFFFF, VB_OP_HELLO, u32::MAX, u32::MAX),
            Err(VbFrameLenErr::Op(VbOpError::UnknownClass))
        );
        assert_eq!(
            check_op_frame_lengths(VB_CLASS_FUNC, VB_OP_EXPORT, u32::MAX, u32::MAX),
            Err(VbFrameLenErr::Op(VbOpError::UnknownOp))
        );
    }

    #[test]
    fn op_frame_lengths_export_err_tail_families() {
        // EXPORT: exact fit / one short / zero name at minimum.
        assert_eq!(
            check_op_frame_lengths(VB_CLASS_CTL, VB_OP_EXPORT, 36, VB_NAME_MAX),
            Ok(())
        );
        assert_eq!(
            check_op_frame_lengths(VB_CLASS_CTL, VB_OP_EXPORT, 35, VB_NAME_MAX),
            Err(VbFrameLenErr::Bound(VbBoundErr::TailExceedsPayload))
        );
        assert_eq!(
            check_op_frame_lengths(VB_CLASS_CTL, VB_OP_EXPORT, VB_EXPORT_PREFIX_LEN, 0),
            Ok(())
        );
        // Cap beats fit; §5 minimum and §2 oversize both beat cap.
        assert_eq!(
            check_op_frame_lengths(VB_CLASS_CTL, VB_OP_EXPORT, 4096, VB_NAME_MAX + 1),
            Err(VbFrameLenErr::Bound(VbBoundErr::NameOversize))
        );
        assert_eq!(
            check_op_frame_lengths(
                VB_CLASS_CTL,
                VB_OP_EXPORT,
                VB_EXPORT_PREFIX_LEN - 1,
                VB_NAME_MAX + 1
            ),
            Err(VbFrameLenErr::Op(VbOpError::PayloadBelowMin))
        );
        assert_eq!(
            check_op_frame_lengths(
                VB_CLASS_CTL,
                VB_OP_EXPORT,
                VB_MAX_PAYLOAD + 1,
                VB_NAME_MAX + 1
            ),
            Err(VbFrameLenErr::Bound(VbBoundErr::PayloadOversize))
        );
        // ERR: same family shape at its own prefix/cap.
        assert_eq!(
            check_op_frame_lengths(VB_CLASS_CTL, VB_OP_ERR, 264, VB_ERR_DETAIL_MAX),
            Ok(())
        );
        assert_eq!(
            check_op_frame_lengths(VB_CLASS_CTL, VB_OP_ERR, 263, VB_ERR_DETAIL_MAX),
            Err(VbFrameLenErr::Bound(VbBoundErr::TailExceedsPayload))
        );
        assert_eq!(
            check_op_frame_lengths(VB_CLASS_CTL, VB_OP_ERR, VB_ERR_PREFIX_LEN, 0),
            Ok(())
        );
        assert_eq!(
            check_op_frame_lengths(VB_CLASS_CTL, VB_OP_ERR, 4096, VB_ERR_DETAIL_MAX + 1),
            Err(VbFrameLenErr::Bound(VbBoundErr::ErrDetailOversize))
        );
    }

    #[test]
    fn op_frame_lengths_fixed_and_opaque_tail_families() {
        // Fixed-layout op: a declared nonzero tail must still
        // fit past the prefix; slack beyond it is allowed.
        assert_eq!(
            check_op_frame_lengths(VB_CLASS_CTL, VB_OP_PING, 8, 1),
            Err(VbFrameLenErr::Bound(VbBoundErr::TailExceedsPayload))
        );
        assert_eq!(
            check_op_frame_lengths(VB_CLASS_CTL, VB_OP_PING, 9, 1),
            Ok(())
        );
        assert_eq!(
            check_op_frame_lengths(VB_CLASS_CTL, VB_OP_PING, VB_MAX_PAYLOAD, u32::MAX),
            Err(VbFrameLenErr::Bound(VbBoundErr::TailExceedsPayload))
        );
        // Zero-minimum op: empty payload with empty tail is the
        // exact fit; any declared tail needs payload to carry it.
        assert_eq!(
            check_op_frame_lengths(VB_CLASS_CTL, VB_OP_DETACH_ACK, 0, 0),
            Ok(())
        );
        assert_eq!(
            check_op_frame_lengths(VB_CLASS_CTL, VB_OP_DETACH_ACK, 0, 1),
            Err(VbFrameLenErr::Bound(VbBoundErr::TailExceedsPayload))
        );
        assert_eq!(
            check_op_frame_lengths(VB_CLASS_CTL, VB_OP_DETACH_ACK, 1, 1),
            Ok(())
        );
        // FUNC opaque args: no cap beyond the payload bound, but
        // the declared args length must fit past the 8-byte
        // envelope prefix, up to the full payload window.
        assert_eq!(
            check_op_frame_lengths(VB_CLASS_FUNC, VB_OP_FUNC_REQ, 108, 100),
            Ok(())
        );
        assert_eq!(
            check_op_frame_lengths(VB_CLASS_FUNC, VB_OP_FUNC_REQ, 107, 100),
            Err(VbFrameLenErr::Bound(VbBoundErr::TailExceedsPayload))
        );
        assert_eq!(
            check_op_frame_lengths(
                VB_CLASS_FUNC,
                VB_OP_FUNC_REQ,
                VB_MAX_PAYLOAD,
                VB_MAX_PAYLOAD - 8
            ),
            Ok(())
        );
        // Const-evaluable like every other validator here.
        const CHECK: Result<(), VbFrameLenErr> =
            check_op_frame_lengths(VB_CLASS_CTL, VB_OP_EXPORT, 36, 32);
        assert_eq!(CHECK, Ok(()));
    }

    #[test]
    fn section6_err_mapping_is_exhaustive_over_every_variant() {
        use crate::vbridge_contract::VB_ERR_COUNT;
        // Every VbOpError variant (3) and every VbBoundErr variant
        // (6), each pinned to its documented §6 code. The match in
        // the mapping functions has no wildcard, so a new variant
        // cannot compile unmapped; this table pins the values.
        let op_table = [
            (VbOpError::UnknownClass, VB_ERR_UNKNOWN_CLASS),
            (VbOpError::UnknownOp, VB_ERR_UNKNOWN_OP),
            (VbOpError::PayloadBelowMin, VB_ERR_MALFORMED),
        ];
        for (e, code) in op_table {
            assert_eq!(vb_op_error_code(e), code);
            assert_eq!(vb_frame_len_err_code(VbFrameLenErr::Op(e)), code);
            assert!((1..=VB_ERR_COUNT).contains(&code));
        }
        let bound_table = [
            (VbBoundErr::PayloadOversize, VB_ERR_OVERSIZE),
            (VbBoundErr::FrameOversize, VB_ERR_OVERSIZE),
            (VbBoundErr::NameOversize, VB_ERR_MALFORMED),
            (VbBoundErr::ErrDetailOversize, VB_ERR_MALFORMED),
            (VbBoundErr::TailExceedsPayload, VB_ERR_MALFORMED),
            (VbBoundErr::InflightFull, VB_ERR_INFLIGHT_FULL),
        ];
        for (e, code) in bound_table {
            assert_eq!(vb_bound_err_code(e), code);
            assert_eq!(vb_frame_len_err_code(VbFrameLenErr::Bound(e)), code);
            assert!((1..=VB_ERR_COUNT).contains(&code));
        }
        // Const-evaluable like every other validator here.
        const CODE: u32 =
            vb_frame_len_err_code(VbFrameLenErr::Bound(VbBoundErr::TailExceedsPayload));
        assert_eq!(CODE, VB_ERR_MALFORMED);
    }

    #[test]
    fn section6_codes_of_composed_validator_refusals() {
        // End to end: each refusal layer of check_op_frame_lengths
        // answers with its §6 code.
        let code = |class, op, payload, tail| {
            vb_frame_len_err_code(check_op_frame_lengths(class, op, payload, tail).unwrap_err())
        };
        // Unknown class / unknown op / below minimum.
        assert_eq!(code(0x7777, VB_OP_PING, 8, 0), VB_ERR_UNKNOWN_CLASS);
        assert_eq!(code(VB_CLASS_CTL, 0x7777, 8, 0), VB_ERR_UNKNOWN_OP);
        assert_eq!(code(VB_CLASS_CTL, VB_OP_EXPORT, 3, 0), VB_ERR_MALFORMED);
        // Payload oversize (known op, at/above minimum).
        assert_eq!(
            code(VB_CLASS_CTL, VB_OP_PING, VB_MAX_PAYLOAD + 1, 0),
            VB_ERR_OVERSIZE
        );
        // Tail over cap, and tail within cap but not fitting.
        assert_eq!(
            code(VB_CLASS_CTL, VB_OP_EXPORT, 36, VB_NAME_MAX + 1),
            VB_ERR_MALFORMED
        );
        assert_eq!(code(VB_CLASS_CTL, VB_OP_EXPORT, 4, 32), VB_ERR_MALFORMED);
        assert_eq!(
            code(VB_CLASS_CTL, VB_OP_ERR, 8, VB_ERR_DETAIL_MAX),
            VB_ERR_MALFORMED
        );
    }

    #[test]
    fn inflight_contract_ceiling_is_looser_than_impl_correlation_cap() {
        // §2 sender ceiling (64) vs this implementation's FUNC
        // outstanding cap (8): dispatch refuses at the stricter
        // cap long before the contract bound, and check_inflight
        // alone would still accept counts dispatch never holds.
        assert_eq!(VB_FUNC_OUTSTANDING_CAP, 8);
        assert!((VB_FUNC_OUTSTANDING_CAP as u32) < VB_MAX_INFLIGHT);
        assert_eq!(check_inflight(VB_FUNC_OUTSTANDING_CAP as u32), Ok(()));
        assert_eq!(check_inflight(VB_FUNC_OUTSTANDING_CAP as u32 + 1), Ok(()));
        assert_eq!(check_inflight(VB_MAX_INFLIGHT), Ok(()));
        assert_eq!(
            check_inflight(VB_MAX_INFLIGHT + 1),
            Err(VbBoundErr::InflightFull)
        );
    }
}
