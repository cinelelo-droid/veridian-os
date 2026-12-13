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
//!
//! PORT (`orch2/lane5-bridge2`, from `origin/alpha/l5-linux-bridge`
//! tip `efd2a227491ef6bcb11a641bd5a8dd2efc2147fe`): section audit of
//! that file against this one. Already present here: the version
//! window, classes, function classes, frame bounds, and the §6 ERR
//! taxonomy. Ported by this lane (the next missing constants-only
//! section, §2 transport binding and framing): the vsock binding
//! triple, the frame magic, the v1 features mask, and the
//! unattributable-tag value — values and docs verbatim from alpha,
//! constants only (no codec parses anything with them). Still missing
//! after this lane, deliberately not ported here: the §5 CTL/FUNC op
//! codes and §5.1 BYE reasons (constants, but the next tranche), and
//! the alpha Codec section (`VbHeader`, header encode/decode, the op
//! table and its validators, negotiation functions), which exceeds
//! the constants boundary — it is a wire/codec decision surface, and
//! this line already carries pure decision cores in
//! `vb_decide`/`vb_frame_bounds`; duplicating a codec here would
//! decide wire behaviour the ADR-0016 deferral keeps closed. The
//! alpha file's bare single-value version constant is intentionally
//! NOT ported: the canonical window below is [`VB_VERSION_MIN`] /
//! [`VB_VERSION_MAX`], and no bare name may be reintroduced.
//!
//! PORT (`orch2/lane5-bridge3`, from `origin/alpha/l5-linux-bridge`
//! tip `efd2a227491ef6bcb11a641bd5a8dd2efc2147fe`): the next
//! constants-only tranche named as still missing above — §5 CTL/FUNC
//! op codes and §5.1 BYE reasons, values and docs verbatim from
//! alpha. Constants only: the alpha codec section (header type,
//! header encode/decode, the closed op table and its membership
//! validators, negotiation functions) stays deferred per ADR-0016,
//! exactly as the bridge2 note records.
//!
//! NOTE (`orch2/lane5-bridge4`): the pure §5 membership and
//! minimum-payload validators over the constants above have since
//! landed in `vb_decide` (integer codes and payload lengths in,
//! typed refusal out — no bytes touched, so the ADR-0016 boundary
//! still holds). The codec itself — the header type, header
//! encode/decode, the op-table constant and header-typed validation
//! — remains deferred, exactly as recorded above.
//!
//! NOTE (`orch2/lane5-bridge5` completeness audit): every public
//! item of the alpha file has now been classified against this line.
//! Landed here and in `vb_decide`/`vb_frame_bounds`: all constants
//! above (the bare single-value version name stays intentionally
//! absent; the window pair is canonical), the §5 membership and
//! minimum-payload validators, version negotiation (typed form),
//! and — ported by this lane as the last portable-pure remainder —
//! feature negotiation ([`crate::vb_decide::negotiate_features`],
//! a pure mask over [`VB_FEATURES_V1`]). Still deferred by name,
//! pinned host-side in `r_l5_bridge`: the header type, the header
//! encode and decode entry points, the closed op-table constant,
//! and the header-typed frame validator (its length-taking twin
//! landed in wave 4). No portable-pure alpha item remains unlanded.
//!
//! NOTE (wave 47, lane 5): length validation now has one composed
//! pure entry point, [`crate::vb_frame_bounds::check_op_frame_lengths`]
//! — `(class, op, payload_len, tail_len)` in, typed refusal out, no
//! bytes touched, so the ADR-0016 boundary still holds and nothing
//! calls it until the codec can read declared lengths off the wire.
//! This file stays the single source of the length constants
//! (`VB_HDR_LEN`, `VB_MAX_PAYLOAD`, `VB_MAX_FRAME`, `VB_NAME_MAX`,
//! `VB_ERR_DETAIL_MAX`, `VB_MAX_INFLIGHT`); `vb_frame_bounds` only
//! reads them, and its EXPORT/ERR prefix lengths (4/8) are the §5
//! minima of the layouts documented on `VB_OP_EXPORT`/`VB_OP_ERR`
//! below, pinned equal in its tests. The contract states each
//! length rule separately and no precedence for a frame violating
//! several at once; the composed validator defines that order
//! (first refusal wins): §5 op-space (unknown class, unknown op,
//! payload below the op minimum), then §2 payload oversize, then
//! the EXPORT/ERR tail cap, then cross-field tail fit
//! (`prefix + tail_len <= payload_len`, trailing slack allowed).
//! §6 mapping of its refusals: unknown class/op and below-minimum
//! map to `VB_ERR_UNKNOWN_CLASS` / `VB_ERR_UNKNOWN_OP` /
//! `VB_ERR_MALFORMED`; payload oversize maps to `VB_ERR_OVERSIZE`
//! (then close, per §2); tail over its cap and tail-not-fitting
//! are the "field past its bound" case of `VB_ERR_MALFORMED`. One
//! consequence to keep in view: a frame that is both oversize and
//! unknown class/op reports the op-space refusal first, not
//! oversize-close — reversing that is a contract revision, not a
//! silent validator edit. The validator enforces minimum, bound,
//! cap and fit only; exact fixed-layout lengths, reserved fields
//! and echo checks remain codec work under ADR-0016.

// ── Binding (§2) — AF_VSOCK-over-virtio-vsock ────────────────────────

/// The vsock port `vbridge` connects to on the host side.
pub const VB_VSOCK_PORT: u32 = 1024;
/// Host (`vmm`) context id.
pub const VB_VSOCK_HOST_CID: u32 = 2;
/// Guest (`vbridge`) context id.
pub const VB_VSOCK_GUEST_CID: u32 = 3;

// ── Version window (§1) — frozen at v1, window [1,1] ────────────────

/// Frame magic — the wire bytes `b"VB1\0"`. A header whose first word
/// differs is not VB1: `VB_ERR_MALFORMED` then close.
pub const VB_MAGIC: u32 = u32::from_le_bytes(*b"VB1\0");

/// Inclusive version window this implementation accepts. Widening a
/// bound is a contract revision, never a silent edit.
pub const VB_VERSION_MIN: u16 = 1;
pub const VB_VERSION_MAX: u16 = 1;
/// Feature bits defined at v1 — none; HELLO_ACK features are the
/// request ∩ this mask (unknown bits masked, never granted).
pub const VB_FEATURES_V1: u32 = 0;

// ── Classes (§5) — op spaces are per-class ───────────────────────────

/// Session/control class: lifecycle, function registry, keepalive, ERR.
pub const VB_CLASS_CTL: u16 = 0;
/// Function class: the fh-routed request/response envelope.
pub const VB_CLASS_FUNC: u16 = 1;

// ── CTL ops (§5) ─────────────────────────────────────────────────────

/// C→A `{version_min:u16, version_max:u16, features:u32}` — opens the
/// session; the only legal pre-OPEN op. Answered by HELLO_ACK or
/// ERR(`VB_ERR_UNSUPPORTED_VERSION`) + close.
pub const VB_OP_HELLO: u16 = 0x0001;
/// A→C `{version:u16, reserved:u16=0, features:u32, epoch:u32}` — the
/// negotiated version, granted features, and A's session epoch.
pub const VB_OP_HELLO_ACK: u16 = 0x0002;
/// C→A `{func_class:u16, name_len:u16, name[name_len]}` — announce a
/// served function. Answered by EXPORT_ACK / ERR.
pub const VB_OP_EXPORT: u16 = 0x0003;
/// A→C `{export_id:u32}` (nonzero) — the epoch-scoped export id.
pub const VB_OP_EXPORT_ACK: u16 = 0x0004;
/// A→C `{export_id:u32}` — request an attachment. Answered by
/// ATTACH_ACK / ERR(`VB_ERR_FUNCTION_UNKNOWN` | `VB_ERR_FUNCTION_BUSY`).
pub const VB_OP_ATTACH: u16 = 0x0005;
/// C→A `{fh:u32}` (nonzero) — the epoch-scoped function handle.
pub const VB_OP_ATTACH_ACK: u16 = 0x0006;
/// Either direction `{fh:u32}` — close one attachment. Answered by
/// DETACH_ACK / ERR.
pub const VB_OP_DETACH: u16 = 0x0007;
/// Either direction `{}` — detach confirm; the tag confirms.
pub const VB_OP_DETACH_ACK: u16 = 0x0008;
/// Either direction `{reason:u32}` — orderly teardown; peer replies
/// BYE_ACK and both close.
pub const VB_OP_BYE: u16 = 0x0009;
/// Either direction `{}` — teardown confirm.
pub const VB_OP_BYE_ACK: u16 = 0x000A;
/// Either direction `{code:u32, orig_class:u16, orig_op:u16,
/// detail[≤VB_ERR_DETAIL_MAX]}` — the typed-error surface; header tag
/// echoes the offending frame's tag or `VB_TAG_NONE`.
pub const VB_OP_ERR: u16 = 0x000B;
/// Either direction `{nonce:u64}` — liveness. Answered by PONG.
pub const VB_OP_PING: u16 = 0x000C;
/// Either direction `{nonce:u64}` — echoes the PING tag + nonce.
pub const VB_OP_PONG: u16 = 0x000D;

// ── FUNC ops (§5) ────────────────────────────────────────────────────

/// A→C `{fh:u32, func_op:u32, args…}` — `func_op`/`args` are owned by
/// the function family's spec, opaque to this contract.
pub const VB_OP_FUNC_REQ: u16 = 0x0001;
/// C→A `{fh:u32, status:u32, body…}` — echoes the REQ tag; `status` is
/// family-owned but mandatory (no silent success inside a RESP).
pub const VB_OP_FUNC_RESP: u16 = 0x0002;

// ── Function classes (§4) — reserved allocations ─────────────────────

/// Block-function family — payload spec lands Phase 33.
pub const VB_FUNC_CLASS_BLK: u16 = 1;
/// Net-function family — payload spec lands Phase 34.
pub const VB_FUNC_CLASS_NET: u16 = 2;

// ── BYE reasons (§5.1) — reserved set; unknowns are not errors ───────

/// Orderly shutdown.
pub const VB_BYE_SHUTDOWN: u32 = 0;
/// Peer-initiated reset.
pub const VB_BYE_RESET: u32 = 1;

// ── Frame layout (§2): 16-byte LE header + len payload bytes ─────────
//
// The constants in this section are validated (pure lengths only) by
// `crate::vb_frame_bounds`; see the wave-47 note in the module header
// for the composed entry point, refusal precedence and §6 mapping.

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
/// `tag` value for an ERR that cannot attribute a request; request ops
/// never carry it.
pub const VB_TAG_NONE: u32 = 0;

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

    #[test]
    fn s2_binding_magic_features_and_tag_are_literal() {
        // Binding (§2): vsock port and the host/guest context ids.
        assert_eq!(VB_VSOCK_PORT, 1024);
        assert_eq!(VB_VSOCK_HOST_CID, 2);
        assert_eq!(VB_VSOCK_GUEST_CID, 3);
        assert_ne!(VB_VSOCK_HOST_CID, VB_VSOCK_GUEST_CID);
        assert_ne!(VB_VSOCK_PORT, VB_VSOCK_HOST_CID);
        assert_ne!(VB_VSOCK_PORT, VB_VSOCK_GUEST_CID);
        // Frame magic is exactly the wire bytes `VB1\0` in LE order.
        assert_eq!(VB_MAGIC, u32::from_le_bytes(*b"VB1\0"));
        assert_eq!(VB_MAGIC.to_le_bytes(), *b"VB1\0");
        // v1 defines no feature bits: any offered set masks to none.
        assert_eq!(VB_FEATURES_V1, 0);
        assert_eq!(u32::MAX & VB_FEATURES_V1, 0);
        // The unattributable tag is reserved zero; request tags differ.
        assert_eq!(VB_TAG_NONE, 0);
    }

    #[test]
    fn s5_ctl_func_ops_and_bye_reasons_are_literal() {
        // CTL ops (§5): the closed contiguous block 0x0001..=0x000D.
        let ctl_ops = [
            VB_OP_HELLO,
            VB_OP_HELLO_ACK,
            VB_OP_EXPORT,
            VB_OP_EXPORT_ACK,
            VB_OP_ATTACH,
            VB_OP_ATTACH_ACK,
            VB_OP_DETACH,
            VB_OP_DETACH_ACK,
            VB_OP_BYE,
            VB_OP_BYE_ACK,
            VB_OP_ERR,
            VB_OP_PING,
            VB_OP_PONG,
        ];
        assert_eq!(ctl_ops.len(), 13);
        for (i, op) in ctl_ops.iter().enumerate() {
            assert_eq!(*op, i as u16 + 1);
        }
        // FUNC ops (§5): per-class space, numerically overlapping CTL.
        assert_eq!(VB_OP_FUNC_REQ, 0x0001);
        assert_eq!(VB_OP_FUNC_RESP, 0x0002);
        assert_eq!(VB_OP_FUNC_REQ, VB_OP_HELLO);
        assert_eq!(VB_OP_FUNC_RESP, VB_OP_HELLO_ACK);
        assert_ne!(VB_OP_FUNC_REQ, VB_OP_FUNC_RESP);
        // BYE reasons (§5.1): the reserved two-value set.
        assert_eq!(VB_BYE_SHUTDOWN, 0);
        assert_eq!(VB_BYE_RESET, 1);
        assert_ne!(VB_BYE_SHUTDOWN, VB_BYE_RESET);
    }
}
