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
//! `no_std`-clean and dependency-free (the crate root already declares
//! `#![no_std]`); every validator is `const fn` so table bounds and
//! static asserts can reuse them.

use crate::vbridge_contract::{
    VB_ERR_DETAIL_MAX, VB_HDR_LEN, VB_MAX_FRAME, VB_MAX_INFLIGHT, VB_MAX_PAYLOAD, VB_NAME_MAX,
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
    // dispatchable kind — and the variable-tail cross-field gap
    // no single validator catches (deferred-codec responsibility,
    // ADR-0016; pinned here so it cannot be mistaken for covered).

    use crate::vb_decide::{
        VB_FUNC_OUTSTANDING_CAP, VbDispatchOp, VbOpError, check_op_payload, op_min_payload,
    };
    use crate::vbridge_contract::{VB_CLASS_CTL, VB_OP_ERR, VB_OP_EXPORT, VB_OP_HELLO};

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
    fn variable_tail_caps_fit_payload_but_cross_field_fit_is_unchecked() {
        // Largest legitimate EXPORT / ERR payloads (fixed prefix +
        // capped tail) sit far inside the payload bound.
        let export_min = op_min_payload(VB_CLASS_CTL, VB_OP_EXPORT).unwrap();
        let err_min = op_min_payload(VB_CLASS_CTL, VB_OP_ERR).unwrap();
        assert_eq!(export_min + VB_NAME_MAX, 36);
        assert_eq!(err_min + VB_ERR_DETAIL_MAX, 264);
        assert_eq!(check_payload_len(export_min + VB_NAME_MAX), Ok(()));
        assert_eq!(check_payload_len(err_min + VB_ERR_DETAIL_MAX), Ok(()));
        // GAP PIN (not a pass claim): a max-length name/detail
        // declared inside a minimum-length payload passes every
        // individual validator — no pure check here or in
        // vb_decide verifies the tail fits the payload carrying
        // it. The deferred codec / future call site must compose
        // `prefix + tail_len <= payload_len`; until then this
        // cross-field refusal does not exist.
        assert_eq!(check_name_len(VB_NAME_MAX), Ok(()));
        assert_eq!(
            check_op_payload(VB_CLASS_CTL, VB_OP_EXPORT, export_min),
            Ok(())
        );
        assert!(export_min < VB_NAME_MAX, "name cannot fit min payload");
        assert_eq!(check_err_detail_len(VB_ERR_DETAIL_MAX), Ok(()));
        assert_eq!(check_op_payload(VB_CLASS_CTL, VB_OP_ERR, err_min), Ok(()));
        assert!(err_min < VB_ERR_DETAIL_MAX, "detail cannot fit min payload");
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
