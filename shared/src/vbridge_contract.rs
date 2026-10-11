//! VB1 — the `vbridge` guest↔`vmm` frozen wire contract (v1).
//!
//! Single source of truth for the framed protocol spoken between the
//! in-guest `vbridge` userland daemon (the connector) and the Ring-3
//! `vmm` driver domain (the accepter) over a reliable ordered stream —
//! the AF_VSOCK-over-virtio-vsock binding (roadmap R-31-1/R-31-2). Per
//! DQ-LDD-1's recorded disposition the wire is a versioned contract
//! frozen at R0.12, never a `vmm`-private protocol; the normative text
//! is `kernel/docs/VBRIDGE-CONTRACT.md` (RATIFIED — merge `e1887bf`).
//! Both ends treat the peer as hostile (EN-03, R-LDD-4): typed errors,
//! no silent success, no raw pointers.
//!
//! `no_std`-clean and dependency-free so the `vmm` crate and the guest's
//! `vbridge` (x86_64-unknown-linux-musl) include this file verbatim.
//! Freeze status: frozen at v1, window [1,1] — R0.12 (Phase 40.2, `docs/ring0/ABI-FREEZE-1.0.md` §7).

// ── Binding (§2) ─────────────────────────────────────────────────────

/// The vsock port `vbridge` connects to on the host side.
pub const VB_VSOCK_PORT: u32 = 1024;
/// Host (`vmm`) context id.
pub const VB_VSOCK_HOST_CID: u32 = 2;
/// Guest (`vbridge`) context id.
pub const VB_VSOCK_GUEST_CID: u32 = 3;

// ── Frame layout (§2): 16-byte LE header + len payload bytes ─────────

/// Frame magic — the wire bytes `b"VB1\0"`. A header whose first word
/// differs is not VB1: `VB_ERR_MALFORMED` then close.
pub const VB_MAGIC: u32 = u32::from_le_bytes(*b"VB1\0");

/// The only version this file defines.
pub const VB_VERSION: u16 = 1;
/// Inclusive version window this implementation accepts. Widening a
/// bound is a contract revision, never a silent edit.
pub const VB_VERSION_MIN: u16 = 1;
pub const VB_VERSION_MAX: u16 = 1;
/// Feature bits defined at v1 — none; HELLO_ACK features are the
/// request ∩ this mask (unknown bits masked, never granted).
pub const VB_FEATURES_V1: u32 = 0;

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

// ── Classes (§5) — op spaces are per-class ───────────────────────────

/// Session/control class: lifecycle, function registry, keepalive, ERR.
pub const VB_CLASS_CTL: u16 = 0;
/// Function class: the fh-routed request/response envelope.
pub const VB_CLASS_FUNC: u16 = 1;
/// Every other class value is reserved (per-family classes may be
/// allocated by a later contract revision); unknown class is
/// `VB_ERR_UNKNOWN_CLASS`.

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

// ── Codec — total over the wire space ────────────────────────────────

/// Decoded frame header (`magic` is consumed by `decode_header`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VbHeader {
    /// Payload byte count (header excluded), ≤ `VB_MAX_PAYLOAD`.
    pub len: u32,
    /// Message class (`VB_CLASS_*`).
    pub class: u16,
    /// Per-class opcode (`VB_OP_*`).
    pub op: u16,
    /// Request correlation tag.
    pub tag: u32,
}

/// Serialize a header little-endian. Caller bounds `len` — encode is a
/// pure byte copy; `decode_header` is where the wire is trusted.
pub fn encode_header(h: &VbHeader) -> [u8; VB_HDR_LEN] {
    let mut out = [0u8; VB_HDR_LEN];
    out[0..4].copy_from_slice(&VB_MAGIC.to_le_bytes());
    out[4..8].copy_from_slice(&h.len.to_le_bytes());
    out[8..10].copy_from_slice(&h.class.to_le_bytes());
    out[10..12].copy_from_slice(&h.op.to_le_bytes());
    out[12..16].copy_from_slice(&h.tag.to_le_bytes());
    out
}

/// Parse a header. Total: every byte pattern either decodes or returns
/// the ERR code §6 names (`VB_ERR_MALFORMED` on bad magic,
/// `VB_ERR_OVERSIZE` past the payload bound).
pub fn decode_header(buf: &[u8; VB_HDR_LEN]) -> Result<VbHeader, u32> {
    if u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) != VB_MAGIC {
        return Err(VB_ERR_MALFORMED);
    }
    let len = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
    if len > VB_MAX_PAYLOAD {
        return Err(VB_ERR_OVERSIZE);
    }
    Ok(VbHeader {
        len,
        class: u16::from_le_bytes([buf[8], buf[9]]),
        op: u16::from_le_bytes([buf[10], buf[11]]),
        tag: u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]),
    })
}

/// The closed v1 op space: every (class, op) the negotiated version 1
/// defines. Membership tests are total — anything outside this table is
/// a typed ERR, never a panic and never a drop.
pub const VB_OPS_V1: &[(u16, u16)] = &[
    (VB_CLASS_CTL, VB_OP_HELLO),
    (VB_CLASS_CTL, VB_OP_HELLO_ACK),
    (VB_CLASS_CTL, VB_OP_EXPORT),
    (VB_CLASS_CTL, VB_OP_EXPORT_ACK),
    (VB_CLASS_CTL, VB_OP_ATTACH),
    (VB_CLASS_CTL, VB_OP_ATTACH_ACK),
    (VB_CLASS_CTL, VB_OP_DETACH),
    (VB_CLASS_CTL, VB_OP_DETACH_ACK),
    (VB_CLASS_CTL, VB_OP_BYE),
    (VB_CLASS_CTL, VB_OP_BYE_ACK),
    (VB_CLASS_CTL, VB_OP_ERR),
    (VB_CLASS_CTL, VB_OP_PING),
    (VB_CLASS_CTL, VB_OP_PONG),
    (VB_CLASS_FUNC, VB_OP_FUNC_REQ),
    (VB_CLASS_FUNC, VB_OP_FUNC_RESP),
];

/// Whether `class` is allocated at v1 (`VB_ERR_UNKNOWN_CLASS` when not).
pub const fn class_known(class: u16) -> bool {
    class == VB_CLASS_CTL || class == VB_CLASS_FUNC
}

/// Whether `(class, op)` is in `VB_OPS_V1`. Total over u16².
pub const fn op_known(class: u16, op: u16) -> bool {
    let mut i = 0;
    while i < VB_OPS_V1.len() {
        if VB_OPS_V1[i].0 == class && VB_OPS_V1[i].1 == op {
            return true;
        }
        i += 1;
    }
    false
}

/// Minimum payload bytes an op's fixed prefix requires (`Some`), or
/// `None` for an undefined (class, op) — the caller maps that to
/// `VB_ERR_UNKNOWN_OP`. Variable tails bound at `VB_MAX_PAYLOAD` plus
/// their own field caps (`VB_NAME_MAX`, `VB_ERR_DETAIL_MAX`).
pub const fn op_min_payload(class: u16, op: u16) -> Option<u32> {
    Some(match (class, op) {
        (VB_CLASS_CTL, VB_OP_HELLO) => 8,
        (VB_CLASS_CTL, VB_OP_HELLO_ACK) => 12,
        (VB_CLASS_CTL, VB_OP_EXPORT) => 4,
        (VB_CLASS_CTL, VB_OP_EXPORT_ACK) => 4,
        (VB_CLASS_CTL, VB_OP_ATTACH) => 4,
        (VB_CLASS_CTL, VB_OP_ATTACH_ACK) => 4,
        (VB_CLASS_CTL, VB_OP_DETACH) => 4,
        (VB_CLASS_CTL, VB_OP_DETACH_ACK) => 0,
        (VB_CLASS_CTL, VB_OP_BYE) => 4,
        (VB_CLASS_CTL, VB_OP_BYE_ACK) => 0,
        (VB_CLASS_CTL, VB_OP_ERR) => 8,
        (VB_CLASS_CTL, VB_OP_PING) => 8,
        (VB_CLASS_CTL, VB_OP_PONG) => 8,
        (VB_CLASS_FUNC, VB_OP_FUNC_REQ) => 8,
        (VB_CLASS_FUNC, VB_OP_FUNC_RESP) => 8,
        _ => return None,
    })
}

/// Full inbound frame validation after `decode_header`: class/op must
/// be defined and the declared payload must meet the op's minimum.
/// Returns the §6 ERR code on failure — validation never panics.
pub const fn validate_frame(h: &VbHeader) -> Result<(), u32> {
    if !class_known(h.class) {
        return Err(VB_ERR_UNKNOWN_CLASS);
    }
    match op_min_payload(h.class, h.op) {
        None => Err(VB_ERR_UNKNOWN_OP),
        Some(min) => {
            if h.len < min {
                Err(VB_ERR_MALFORMED)
            } else {
                Ok(())
            }
        }
    }
}

/// HELLO version negotiation: the greatest version inside both windows.
/// `None` is answered `VB_ERR_UNSUPPORTED_VERSION` + close — an unknown
/// version is a typed refusal, never a silent fallback.
pub const fn negotiate_version(peer_min: u16, peer_max: u16) -> Option<u16> {
    // corr-w25-shared (F-SHR-1): an inverted peer window is empty
    // too — refuse it like spawn_negotiate_version's F-PMINT-4 gate
    // rather than bind below the peer's declared floor.
    if peer_min > peer_max || peer_max < VB_VERSION_MIN || peer_min > VB_VERSION_MAX {
        return None;
    }
    if peer_max < VB_VERSION_MAX {
        Some(peer_max)
    } else {
        Some(VB_VERSION_MAX)
    }
}

/// HELLO feature negotiation: the offered set ∩ what v1 defines.
/// Unknown bits are masked — never granted, never fatal.
pub const fn negotiate_features(offered: u32) -> u32 {
    offered & VB_FEATURES_V1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ops_table_is_self_consistent() {
        for &(class, op) in VB_OPS_V1 {
            assert!(class_known(class));
            assert!(op_known(class, op));
            assert!(op_min_payload(class, op).is_some());
        }
    }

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
    fn negotiate_is_typed_never_silent() {
        assert_eq!(negotiate_version(1, 1), Some(1));
        assert_eq!(negotiate_version(0, 4), Some(1));
        assert_eq!(negotiate_version(2, 9), None);
        assert_eq!(negotiate_version(0, 0), None);
        assert_eq!(negotiate_features(u32::MAX), 0);
    }
}
