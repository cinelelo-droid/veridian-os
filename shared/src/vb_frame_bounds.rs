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
}
