//! Pure wire codec for VFS IPC messages (blocker B2 groundwork).
//!
//! This module is the landed *core* for the future guest IPC transport:
//! it encodes and decodes one VFS request as a sequence of fixed-size
//! frames, each frame being exactly [`WIRE_FRAME_WORDS`] `u64` words
//! ([`WIRE_FRAME_BYTES`] bytes) — the largest unit the init syscall IPC
//! can move in one send. Frame 0 carries the header (opcode, request
//! id, pid, handle id, and two opaque per-opcode `u64` auxiliaries);
//! the path bytes follow, chunked across as many further frames as
//! needed, zero-padded to a whole frame.
//!
//! # Scope (deliberately bounded)
//!
//! - Pure functions over byte buffers: no syscall, no allocation, and
//!   no `VfsTransport` implementation against the kernel. A future
//!   guest transport slices the encoded buffer into frames, converts
//!   each with [`frame_to_words`], sends it over the endpoint, and
//!   feeds the reassembled bytes to [`decode_request`].
//! - Raw pointers never cross the wire. `PathRef`/`BufferRef` address
//!   fields are *replaced* by inline path bytes; buffer lengths and
//!   seek offsets travel as plain scalars in `aux0`/`aux1` (for `Seek`,
//!   `aux0` is the `i64` offset bit-cast to `u64` and `aux1` the
//!   `SeekWhence` discriminant; for `Read`/`Write`, `aux0` is the byte
//!   count). The codec does not interpret the auxiliaries.
//! - One path per message in the v1 encoding ([`encode_request`]).
//!   An additive second-path frame kind ([`encode_request_two_path`])
//!   carries a second path (e.g. `Rename`'s target) after the first
//!   path's frames; v1 single-path bytes are unchanged (see below).
//!
//! # Wire format (all integers little-endian)
//!
//! Frame 0 (64 bytes):
//!
//! | Offset | Size | Field                          |
//! |--------|------|--------------------------------|
//! | 0      | 4    | magic [`WIRE_MAGIC`]           |
//! | 4      | 2    | ABI version ([`VFS_ABI_VERSION`]) |
//! | 6      | 2    | opcode ([`VfsOpcode`] raw)     |
//! | 8      | 4    | flags (must be zero in v1)     |
//! | 12     | 4    | reserved (must be zero)        |
//! | 16     | 8    | request_id                     |
//! | 24     | 8    | pid                            |
//! | 32     | 8    | handle id ([`VfsHandle`] raw)  |
//! | 40     | 8    | aux0 (per-opcode scalar)       |
//! | 48     | 8    | aux1 (per-opcode scalar)       |
//! | 56     | 4    | path_len (0..=[`WIRE_MAX_PATH_LEN`]) |
//! | 60     | 4    | frame_count (whole message)    |
//!
//! Path bytes occupy `[64, 64 + path_len)`; every padding byte after
//! the path up to the frame boundary must be zero on decode (the same
//! anti-leak rule as `VfsDirEntry::validate`).
//!
//! # Second-path frame kind (additive)
//!
//! [`encode_request_two_path`] appends one second-path section after
//! the first path's frames. Frame 0 is identical to the v1 frame
//! except `frame_count` (offset 60) counts the whole message,
//! second-path section included — so a decoder distinguishes the two
//! encodings by comparing `frame_count` against the frame count
//! implied by `path_len` alone. The section starts with a header
//! frame (the second-path frame kind, magic
//! [`WIRE_SECOND_PATH_MAGIC`]): `second_path_len` (`u32`) at offset
//! 4, this section's frame count (`u32`, header frame included) at
//! offset 8, reserved zero bytes at offsets 12..64, followed by the
//! second-path bytes zero-padded to a whole frame. A v1 message has
//! no such section and decodes with `second_path == None`; a
//! two-path message decodes with `second_path == Some(..)` (possibly
//! the empty slice). [`encode_request`] output is byte-identical to
//! the pre-second-path v1 encoding.
//!
//! # Decode guarantees
//!
//! [`decode_request`] is allocation-free: the returned paths borrow
//! the caller's input. Every length taken from the wire (`path_len`,
//! `second_path_len`, both frame counts) is bounds-checked with
//! checked arithmetic *before*
//! any slicing, and the input length must equal the encoded length
//! exactly — truncated buffers and trailing garbage are both errors.
//! Hostile lengths therefore cannot cause out-of-bounds reads,
//! arithmetic overflow, or oversized allocations (there are none).

use crate::error::{VfsError, VfsResult};
use crate::ipc::{is_supported_abi_version, validate_message_flags, VfsOpcode, VFS_ABI_VERSION};
use crate::path::VFS_MAX_PATH_LEN;
use crate::types::{ProcessId, VfsHandle};

/// Words per wire frame: the init syscall IPC ceiling (`send_words`
/// rejects more than 8 words per send).
pub const WIRE_FRAME_WORDS: usize = 8;
/// Bytes per wire frame (`WIRE_FRAME_WORDS` little-endian `u64`s).
pub const WIRE_FRAME_BYTES: usize = WIRE_FRAME_WORDS * 8;
/// Frame-0 magic: the ASCII bytes `VFS1` read little-endian.
pub const WIRE_MAGIC: u32 = 0x3153_4656;
/// Maximum path length a wire message may carry, in bytes. Mirrors
/// [`VFS_MAX_PATH_LEN`] so a decoded path always fits the crate's
/// fixed-size path buffers.
pub const WIRE_MAX_PATH_LEN: usize = VFS_MAX_PATH_LEN;
/// Header-frame magic of the second-path section: the ASCII bytes
/// `VFS5` read little-endian. This marks the (only) second-path
/// frame kind; it never appears in a v1 single-path message.
pub const WIRE_SECOND_PATH_MAGIC: u32 = 0x3553_4656;

/// A request to encode. `path` borrows the caller's bytes; nothing is
/// copied until [`encode_request`] runs. `aux0`/`aux1` are opaque
/// per-opcode scalars (see the module docs); raw pointers must never
/// be placed in them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WireRequest<'a> {
    pub opcode: VfsOpcode,
    pub request_id: u64,
    pub pid: ProcessId,
    pub handle: VfsHandle,
    pub aux0: u64,
    pub aux1: u64,
    pub path: &'a [u8],
}

/// A decoded request. `path` (and `second_path`, when present)
/// borrow the input buffer passed to [`decode_request`]; decoding
/// performs no allocation. `second_path` is `None` for a v1
/// single-path message and `Some(..)` — possibly empty — for a
/// two-path message encoded with [`encode_request_two_path`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedWireRequest<'a> {
    pub opcode: VfsOpcode,
    pub request_id: u64,
    pub pid: ProcessId,
    pub handle: VfsHandle,
    pub aux0: u64,
    pub aux1: u64,
    pub path: &'a [u8],
    pub second_path: Option<&'a [u8]>,
}

/// Exact encoded length, in bytes, for a `path_len`-byte path:
/// the 64-byte header frame plus the path padded to whole frames.
/// Returns `None` on arithmetic overflow instead of wrapping.
pub const fn encoded_len(path_len: usize) -> Option<usize> {
    let padded = match path_len.checked_add(WIRE_FRAME_BYTES - 1) {
        Some(v) => v / WIRE_FRAME_BYTES * WIRE_FRAME_BYTES,
        None => return None,
    };
    WIRE_FRAME_BYTES.checked_add(padded)
}

/// Number of 8-word frames in a message with a `path_len`-byte path,
/// or `None` if the length overflows.
pub const fn frame_count_for_path_len(path_len: usize) -> Option<usize> {
    match encoded_len(path_len) {
        Some(bytes) => Some(bytes / WIRE_FRAME_BYTES),
        None => None,
    }
}

/// Exact encoded length of a second-path section carrying a
/// `second_path_len`-byte second path: one header frame plus the
/// path padded to whole frames. `None` on overflow.
pub const fn second_path_encoded_len(second_path_len: usize) -> Option<usize> {
    let padded = match second_path_len.checked_add(WIRE_FRAME_BYTES - 1) {
        Some(v) => v / WIRE_FRAME_BYTES * WIRE_FRAME_BYTES,
        None => return None,
    };
    WIRE_FRAME_BYTES.checked_add(padded)
}

/// Exact encoded length, in bytes, of a two-path message, or `None`
/// on arithmetic overflow.
pub const fn encoded_len_two_path(path_len: usize, second_path_len: usize) -> Option<usize> {
    match encoded_len(path_len) {
        Some(first) => match second_path_encoded_len(second_path_len) {
            Some(second) => first.checked_add(second),
            None => None,
        },
        None => None,
    }
}

/// Number of 8-word frames in a two-path message, or `None` if a
/// length overflows.
pub const fn frame_count_for_two_path(path_len: usize, second_path_len: usize) -> Option<usize> {
    match encoded_len_two_path(path_len, second_path_len) {
        Some(bytes) => Some(bytes / WIRE_FRAME_BYTES),
        None => None,
    }
}

fn put_u16(out: &mut [u8], off: usize, v: u16) {
    out[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

fn put_u32(out: &mut [u8], off: usize, v: u32) {
    out[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn put_u64(out: &mut [u8], off: usize, v: u64) {
    out[off..off + 8].copy_from_slice(&v.to_le_bytes());
}

fn get_u16(input: &[u8], off: usize) -> u16 {
    let mut b = [0u8; 2];
    b.copy_from_slice(&input[off..off + 2]);
    u16::from_le_bytes(b)
}

fn get_u32(input: &[u8], off: usize) -> u32 {
    let mut b = [0u8; 4];
    b.copy_from_slice(&input[off..off + 4]);
    u32::from_le_bytes(b)
}

fn get_u64(input: &[u8], off: usize) -> u64 {
    let mut b = [0u8; 8];
    b.copy_from_slice(&input[off..off + 8]);
    u64::from_le_bytes(b)
}

/// Encode `req` into `out` as a sequence of whole frames and return
/// the number of bytes written (always a multiple of
/// [`WIRE_FRAME_BYTES`]). `out` may be larger than needed; only the
/// encoded prefix is touched. All validation (path length, output
/// capacity) happens before any byte is written, so a failed call
/// leaves `out` unmodified.
///
/// This is the v1 single-path encoding: its output is byte-identical
/// to every earlier v1 encoder's. Use [`encode_request_two_path`]
/// for a message carrying a second path.
///
/// Errors: `PathTooLong` if `req.path` exceeds
/// [`WIRE_MAX_PATH_LEN`]; `InvalidMessageSize` if `out` is too small.
pub fn encode_request(out: &mut [u8], req: &WireRequest<'_>) -> VfsResult<usize> {
    encode_request_inner(out, req, None)
}

/// Encode `req` plus a `second_path` (e.g. a `Rename` target) into
/// `out`, using the additive second-path frame kind described in
/// the module docs. Same write-nothing-on-failure and output rules
/// as [`encode_request`]. The codec does not restrict which opcode
/// may carry a second path; that pairing is the caller's contract.
///
/// Errors: `PathTooLong` if either path exceeds
/// [`WIRE_MAX_PATH_LEN`]; `InvalidMessageSize` if `out` is too small.
pub fn encode_request_two_path(
    out: &mut [u8],
    req: &WireRequest<'_>,
    second_path: &[u8],
) -> VfsResult<usize> {
    encode_request_inner(out, req, Some(second_path))
}

fn encode_request_inner(
    out: &mut [u8],
    req: &WireRequest<'_>,
    second_path: Option<&[u8]>,
) -> VfsResult<usize> {
    if req.path.len() > WIRE_MAX_PATH_LEN {
        return Err(VfsError::PathTooLong);
    }
    if let Some(second) = second_path {
        if second.len() > WIRE_MAX_PATH_LEN {
            return Err(VfsError::PathTooLong);
        }
    }
    let total = match second_path {
        Some(second) => {
            encoded_len_two_path(req.path.len(), second.len()).ok_or(VfsError::PathTooLong)?
        }
        None => encoded_len(req.path.len()).ok_or(VfsError::PathTooLong)?,
    };
    if out.len() < total {
        return Err(VfsError::InvalidMessageSize);
    }
    // Zero the whole message first so padding bytes are deterministic
    // and no stale caller data leaks onto the wire.
    for b in &mut out[..total] {
        *b = 0;
    }
    let frames = total / WIRE_FRAME_BYTES;
    put_u32(out, 0, WIRE_MAGIC);
    put_u16(out, 4, VFS_ABI_VERSION);
    put_u16(out, 6, req.opcode.raw());
    put_u32(out, 8, 0); // flags: none defined in v1
    put_u32(out, 12, 0); // reserved
    put_u64(out, 16, req.request_id);
    put_u64(out, 24, req.pid.raw());
    put_u64(out, 32, req.handle.raw());
    put_u64(out, 40, req.aux0);
    put_u64(out, 48, req.aux1);
    put_u32(out, 56, req.path.len() as u32);
    put_u32(out, 60, frames as u32);
    out[WIRE_FRAME_BYTES..WIRE_FRAME_BYTES + req.path.len()].copy_from_slice(req.path);
    if let Some(second) = second_path {
        let second_start = encoded_len(req.path.len()).ok_or(VfsError::PathTooLong)?;
        let second_frames =
            second_path_encoded_len(second.len()).ok_or(VfsError::PathTooLong)? / WIRE_FRAME_BYTES;
        put_u32(out, second_start, WIRE_SECOND_PATH_MAGIC);
        put_u32(out, second_start + 4, second.len() as u32);
        put_u32(out, second_start + 8, second_frames as u32);
        // Offsets 12..64 of the section header stay zero (reserved).
        out[second_start + WIRE_FRAME_BYTES..second_start + WIRE_FRAME_BYTES + second.len()]
            .copy_from_slice(second);
    }
    Ok(total)
}

/// Decode one message from `input`, which must contain exactly one
/// encoded message (see the module docs for the format and the
/// bounds-checking guarantees). Allocation-free: the returned paths
/// borrow `input`. A v1 single-path message decodes exactly as it
/// did before the second-path frame kind existed (with
/// `second_path == None`); a two-path message carries
/// `second_path == Some(..)`.
pub fn decode_request(input: &[u8]) -> VfsResult<DecodedWireRequest<'_>> {
    if input.len() < WIRE_FRAME_BYTES || !input.len().is_multiple_of(WIRE_FRAME_BYTES) {
        return Err(VfsError::InvalidMessageSize);
    }
    if get_u32(input, 0) != WIRE_MAGIC {
        return Err(VfsError::InvalidInput);
    }
    let abi_version = get_u16(input, 4);
    if !is_supported_abi_version(abi_version) {
        return Err(VfsError::InvalidAbiVersion);
    }
    let opcode = VfsOpcode::from_raw(get_u16(input, 6)).ok_or(VfsError::InvalidOpcode)?;
    validate_message_flags(get_u32(input, 8))?;
    if get_u32(input, 12) != 0 {
        return Err(VfsError::InvalidReservedField);
    }
    let path_len = get_u32(input, 56) as usize;
    if path_len > WIRE_MAX_PATH_LEN {
        return Err(VfsError::PathTooLong);
    }
    // Checked length derivation before any slicing: the wire
    // frame_count either matches the length implied by path_len
    // alone (v1 single-path) or exceeds it by exactly one
    // second-path section (two-path); the input must hold exactly
    // that many bytes. Hostile second-path lengths are refused by
    // the same cap, frame-count, and exact-length checks, in that
    // order, before any second-path slicing.
    let single_frames = frame_count_for_path_len(path_len).ok_or(VfsError::PathTooLong)?;
    let wire_frames = get_u32(input, 60) as usize;
    if wire_frames < single_frames {
        return Err(VfsError::InvalidMessageSize);
    }
    let second_start = single_frames * WIRE_FRAME_BYTES;
    let path_end = WIRE_FRAME_BYTES + path_len;
    let second_path = if wire_frames == single_frames {
        let expected_bytes = single_frames * WIRE_FRAME_BYTES;
        if input.len() != expected_bytes {
            return Err(VfsError::InvalidMessageSize);
        }
        if input[path_end..expected_bytes].iter().any(|&b| b != 0) {
            return Err(VfsError::InvalidInput);
        }
        None
    } else {
        // The second-path header frame must be present in full
        // before any of its fields are read.
        if input.len() < second_start + WIRE_FRAME_BYTES {
            return Err(VfsError::InvalidMessageSize);
        }
        if get_u32(input, second_start) != WIRE_SECOND_PATH_MAGIC {
            return Err(VfsError::InvalidInput);
        }
        let second_len = get_u32(input, second_start + 4) as usize;
        if second_len > WIRE_MAX_PATH_LEN {
            return Err(VfsError::PathTooLong);
        }
        let second_frames =
            (second_path_encoded_len(second_len).ok_or(VfsError::PathTooLong)?) / WIRE_FRAME_BYTES;
        if get_u32(input, second_start + 8) as usize != second_frames
            || wire_frames != single_frames + second_frames
        {
            return Err(VfsError::InvalidMessageSize);
        }
        let expected_bytes = wire_frames * WIRE_FRAME_BYTES;
        if input.len() != expected_bytes {
            return Err(VfsError::InvalidMessageSize);
        }
        if input[second_start + 12..second_start + WIRE_FRAME_BYTES]
            .iter()
            .any(|&b| b != 0)
        {
            return Err(VfsError::InvalidReservedField);
        }
        if input[path_end..second_start].iter().any(|&b| b != 0) {
            return Err(VfsError::InvalidInput);
        }
        let second_end = second_start + WIRE_FRAME_BYTES + second_len;
        if input[second_end..expected_bytes].iter().any(|&b| b != 0) {
            return Err(VfsError::InvalidInput);
        }
        Some(&input[second_start + WIRE_FRAME_BYTES..second_end])
    };
    Ok(DecodedWireRequest {
        opcode,
        request_id: get_u64(input, 16),
        pid: ProcessId::new(get_u64(input, 24)),
        handle: VfsHandle::new(get_u64(input, 32)),
        aux0: get_u64(input, 40),
        aux1: get_u64(input, 48),
        path: &input[WIRE_FRAME_BYTES..path_end],
        second_path,
    })
}

/// Convert one 64-byte frame to its 8 little-endian words — the unit
/// a guest transport hands to the syscall IPC. Explicit endian
/// conversion (never a transmute) keeps this portable. `frame` must
/// be exactly [`WIRE_FRAME_BYTES`] long.
pub fn frame_to_words(frame: &[u8]) -> VfsResult<[u64; WIRE_FRAME_WORDS]> {
    if frame.len() != WIRE_FRAME_BYTES {
        return Err(VfsError::InvalidMessageSize);
    }
    let mut words = [0u64; WIRE_FRAME_WORDS];
    for (i, w) in words.iter_mut().enumerate() {
        *w = get_u64(frame, i * 8);
    }
    Ok(words)
}

/// Convert 8 words back to a 64-byte frame in `out` (which may be
/// larger than one frame; only the first 64 bytes are touched).
pub fn words_to_frame(words: &[u64; WIRE_FRAME_WORDS], out: &mut [u8]) -> VfsResult<()> {
    if out.len() < WIRE_FRAME_BYTES {
        return Err(VfsError::InvalidMessageSize);
    }
    for (i, w) in words.iter().enumerate() {
        put_u64(out, i * 8, *w);
    }
    Ok(())
}

#[cfg(test)]
extern crate std;

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    fn sample(path: &[u8]) -> WireRequest<'_> {
        WireRequest {
            opcode: VfsOpcode::Open,
            request_id: 0x1122_3344_5566_7788,
            pid: ProcessId::new(1),
            handle: VfsHandle::new(0xAABB_CCDD_EEFF_0011),
            aux0: 0xDEAD_BEEF,
            aux1: 42,
            path,
        }
    }

    fn encode_ok(req: &WireRequest<'_>) -> Vec<u8> {
        let mut buf = std::vec![0xEEu8; encoded_len(req.path.len()).unwrap()];
        let n = encode_request(&mut buf, req).unwrap();
        assert_eq!(n, buf.len());
        buf
    }

    fn assert_round_trip(req: &WireRequest<'_>) {
        let buf = encode_ok(req);
        let dec = decode_request(&buf).unwrap();
        assert_eq!(dec.opcode, req.opcode);
        assert_eq!(dec.request_id, req.request_id);
        assert_eq!(dec.pid, req.pid);
        assert_eq!(dec.handle, req.handle);
        assert_eq!(dec.aux0, req.aux0);
        assert_eq!(dec.aux1, req.aux1);
        assert_eq!(dec.path, req.path);
        assert_eq!(dec.second_path, None);
    }

    fn encode_two_ok(req: &WireRequest<'_>, second_path: &[u8]) -> Vec<u8> {
        let mut buf =
            std::vec![0xEEu8; encoded_len_two_path(req.path.len(), second_path.len()).unwrap()];
        let n = encode_request_two_path(&mut buf, req, second_path).unwrap();
        assert_eq!(n, buf.len());
        buf
    }

    fn assert_two_path_round_trip(req: &WireRequest<'_>, second_path: &[u8]) {
        let buf = encode_two_ok(req, second_path);
        let dec = decode_request(&buf).unwrap();
        assert_eq!(dec.opcode, req.opcode);
        assert_eq!(dec.request_id, req.request_id);
        assert_eq!(dec.pid, req.pid);
        assert_eq!(dec.handle, req.handle);
        assert_eq!(dec.aux0, req.aux0);
        assert_eq!(dec.aux1, req.aux1);
        assert_eq!(dec.path, req.path);
        assert_eq!(dec.second_path, Some(second_path));
    }

    #[test]
    fn round_trip_empty_and_short_paths() {
        assert_round_trip(&sample(b""));
        assert_round_trip(&sample(b"/"));
        assert_round_trip(&sample(b"/etc/hostname"));
    }

    #[test]
    fn round_trip_frame_boundary_paths() {
        // 64 path bytes fill exactly one data frame; 65 spills over.
        assert_round_trip(&sample(&[b'a'; 64]));
        let mut p65 = std::vec![b'b'; 65];
        p65[64] = b'z';
        assert_round_trip(&sample(&p65));
    }

    #[test]
    fn round_trip_max_path_and_all_opcodes() {
        let max = std::vec![b'x'; WIRE_MAX_PATH_LEN];
        assert_round_trip(&sample(&max));
        assert_eq!(encoded_len(WIRE_MAX_PATH_LEN), Some(4160));
        assert_eq!(frame_count_for_path_len(WIRE_MAX_PATH_LEN), Some(65));
        for op in [
            VfsOpcode::Open,
            VfsOpcode::Close,
            VfsOpcode::Read,
            VfsOpcode::Seek,
            VfsOpcode::AcknowledgeHandleClaim,
        ] {
            let mut r = sample(b"/f");
            r.opcode = op;
            assert_round_trip(&r);
        }
        // Seek-shaped auxiliaries: negative offset bit-cast + whence.
        let mut seek = sample(b"");
        seek.opcode = VfsOpcode::Seek;
        seek.aux0 = (-4096i64) as u64;
        seek.aux1 = 2;
        assert_round_trip(&seek);
    }

    #[test]
    fn every_truncation_is_rejected() {
        let buf = encode_ok(&sample(b"/some/path.txt"));
        assert_eq!(buf.len(), 128);
        for cut in 0..buf.len() {
            assert_eq!(
                decode_request(&buf[..cut]),
                Err(VfsError::InvalidMessageSize),
                "prefix of {cut} bytes must be rejected"
            );
        }
        // Trailing garbage (a whole extra frame, or a partial one)
        // is rejected just like truncation.
        let mut extra = buf.clone();
        extra.extend_from_slice(&[0u8; WIRE_FRAME_BYTES]);
        assert_eq!(decode_request(&extra), Err(VfsError::InvalidMessageSize));
        let mut partial = buf.clone();
        partial.push(0);
        assert_eq!(decode_request(&partial), Err(VfsError::InvalidMessageSize));
        assert_eq!(decode_request(&[]), Err(VfsError::InvalidMessageSize));
    }

    #[test]
    fn hostile_lengths_are_bounds_checked() {
        let mut buf = encode_ok(&sample(b"/f"));
        // path_len claims past the cap, including the u32 extreme:
        // rejected before any slicing or size arithmetic on it.
        for hostile in [4097u32, 1_000_000, u32::MAX] {
            let mut m = buf.clone();
            m[56..60].copy_from_slice(&hostile.to_le_bytes());
            assert_eq!(decode_request(&m), Err(VfsError::PathTooLong));
        }
        // frame_count disagreeing with path_len (both directions).
        for hostile in [0u32, 1, 3, 9999, u32::MAX] {
            let mut m = buf.clone();
            m[60..64].copy_from_slice(&hostile.to_le_bytes());
            assert_eq!(decode_request(&m), Err(VfsError::InvalidMessageSize));
        }
        // path_len shrunk below the real payload leaves non-zero
        // "padding" behind and is rejected.
        buf[56..60].copy_from_slice(&1u32.to_le_bytes());
        assert_eq!(decode_request(&buf), Err(VfsError::InvalidInput));
        // Length helpers overflow to None, never wrap.
        assert_eq!(encoded_len(usize::MAX), None);
        assert_eq!(frame_count_for_path_len(usize::MAX), None);
        assert_eq!(encoded_len(WIRE_MAX_PATH_LEN + 1), Some(4224));
    }

    #[test]
    fn hostile_header_fields_are_rejected() {
        let good = encode_ok(&sample(b"/f"));
        let cases: &[(usize, [u8; 4], VfsError)] = &[
            (0, [0xFF, 0, 0, 0], VfsError::InvalidInput), // magic
            (4, [99, 0, 0, 0], VfsError::InvalidAbiVersion),
            (6, [0, 0, 0, 0], VfsError::InvalidOpcode),
            (6, [99, 0, 0, 0], VfsError::InvalidOpcode),
            (8, [1, 0, 0, 0], VfsError::InvalidFlags),
            (12, [1, 0, 0, 0], VfsError::InvalidReservedField),
        ];
        for &(off, bytes, err) in cases {
            let mut m = good.clone();
            m[off..off + 4].copy_from_slice(&bytes);
            assert_eq!(decode_request(&m), Err(err), "offset {off}");
        }
        // Non-zero padding after the path (anti-leak rule).
        let mut m = encode_ok(&sample(b"/f"));
        m[64 + 2] = 0xAA;
        assert_eq!(decode_request(&m), Err(VfsError::InvalidInput));
    }

    #[test]
    fn encode_failures_write_nothing() {
        // Oversize path.
        let big = std::vec![b'y'; WIRE_MAX_PATH_LEN + 1];
        let mut out = [0xEEu8; 128];
        assert_eq!(
            encode_request(&mut out, &sample(&big)),
            Err(VfsError::PathTooLong)
        );
        assert!(out.iter().all(|&b| b == 0xEE));
        // Undersized output buffer.
        let mut small = [0xEEu8; 64];
        assert_eq!(
            encode_request(&mut small, &sample(b"/needs/a/second/frame")),
            Err(VfsError::InvalidMessageSize)
        );
        assert!(small.iter().all(|&b| b == 0xEE));
    }

    #[test]
    fn word_frames_round_trip_and_reassemble() {
        let req = sample(b"/word/frame/path");
        let buf = encode_ok(&req);
        // Every frame converts to exactly 8 words and back, byte-exact.
        let mut rebuilt = Vec::new();
        for frame in buf.chunks(WIRE_FRAME_BYTES) {
            assert_eq!(frame.len(), WIRE_FRAME_BYTES);
            let words = frame_to_words(frame).unwrap();
            assert_eq!(words.len(), WIRE_FRAME_WORDS);
            assert!(words.len() <= 8);
            let mut back = [0u8; WIRE_FRAME_BYTES];
            words_to_frame(&words, &mut back).unwrap();
            assert_eq!(&back, frame);
            rebuilt.extend_from_slice(&back);
        }
        assert_eq!(rebuilt, buf);
        assert_eq!(decode_request(&rebuilt).unwrap().path, req.path);
        // Little-endian spot check: word 0 packs magic + abi + opcode.
        let w0 = frame_to_words(&buf[..64]).unwrap()[0];
        assert_eq!(w0 & 0xFFFF_FFFF, WIRE_MAGIC as u64);
        assert_eq!((w0 >> 32) & 0xFFFF, VFS_ABI_VERSION as u64);
        assert_eq!((w0 >> 48) & 0xFFFF, VfsOpcode::Open.raw() as u64);
        // Wrong-sized frames are rejected both ways.
        assert_eq!(
            frame_to_words(&buf[..63]),
            Err(VfsError::InvalidMessageSize)
        );
        assert_eq!(
            words_to_frame(&[0u64; 8], &mut [0u8; 63]),
            Err(VfsError::InvalidMessageSize)
        );
    }

    #[test]
    fn mutated_buffers_never_panic() {
        let good = encode_ok(&sample(b"/some/path.txt"));
        for i in 0..good.len() {
            let mut m = good.clone();
            m[i] = 0xFF;
            let _ = decode_request(&m);
            let mut m = good.clone();
            m[i] = 0x00;
            let _ = decode_request(&m);
        }
    }

    #[test]
    fn hostile_consistent_length_pair_short_input_rejected() {
        // `path_len` and `frame_count` agree with each other (max path,
        // 65 frames) but the buffer holds far fewer bytes: the
        // exact-length check must refuse it. This pair never reaches
        // the `PathTooLong` cap check, unlike the mismatched mutations
        // in `hostile_lengths_are_bounds_checked`.
        let mut short = encode_ok(&sample(b"/f"));
        short[56..60].copy_from_slice(&(WIRE_MAX_PATH_LEN as u32).to_le_bytes());
        short[60..64].copy_from_slice(&65u32.to_le_bytes());
        assert_eq!(decode_request(&short), Err(VfsError::InvalidMessageSize));
        // One frame short of a maximal message is likewise rejected.
        let max = encode_ok(&sample(&[b'x'; WIRE_MAX_PATH_LEN]));
        assert_eq!(max.len(), 4160);
        assert_eq!(
            decode_request(&max[..max.len() - WIRE_FRAME_BYTES]),
            Err(VfsError::InvalidMessageSize)
        );
        // Cap+1 with a consistent frame_count is PathTooLong (cap
        // check fires before any size derivation from the length).
        let mut over = short.clone();
        over[56..60].copy_from_slice(&((WIRE_MAX_PATH_LEN + 1) as u32).to_le_bytes());
        over[60..64].copy_from_slice(&66u32.to_le_bytes());
        assert_eq!(decode_request(&over), Err(VfsError::PathTooLong));
    }

    #[test]
    fn padding_last_byte_and_length_helper_boundaries() {
        // Nonzero final padding byte: a 65-byte path pads the message
        // to 192 bytes, so the last byte is padding, not path.
        let mut buf = encode_ok(&sample(&[b'b'; 65]));
        assert_eq!(buf.len(), 192);
        let last = buf.len() - 1;
        buf[last] = 0xFF;
        assert_eq!(decode_request(&buf), Err(VfsError::InvalidInput));
        // Length helpers are exact at zero and overflow to `None`
        // (never a wrap) at and just below the `usize` ceiling.
        assert_eq!(encoded_len(0), Some(64));
        assert_eq!(frame_count_for_path_len(0), Some(1));
        assert_eq!(encoded_len(usize::MAX - 63), None);
        assert_eq!(frame_count_for_path_len(usize::MAX - 64), None);
        // Wrong-sized word frames: empty and oversize inputs refuse
        // instead of slicing out of bounds.
        assert_eq!(frame_to_words(&[]), Err(VfsError::InvalidMessageSize));
        assert_eq!(
            frame_to_words(&[0u8; 65]),
            Err(VfsError::InvalidMessageSize)
        );
    }

    #[test]
    fn v1_single_path_bytes_are_pinned() {
        // A hand-built pre-second-path v1 message for `sample(b"/f")`:
        // every field is written from the documented v1 layout with
        // literals, never via the encoder under test. Both directions
        // are pinned: the encoder must reproduce these bytes exactly,
        // and the decoder must accept them with `second_path == None`.
        let mut golden = std::vec![0u8; 128];
        golden[0..4].copy_from_slice(&WIRE_MAGIC.to_le_bytes());
        golden[4..6].copy_from_slice(&1u16.to_le_bytes()); // ABI version 1
        golden[6..8].copy_from_slice(&1u16.to_le_bytes()); // Open = 1
        // flags (8..12) and reserved (12..16) stay zero.
        golden[16..24].copy_from_slice(&0x1122_3344_5566_7788u64.to_le_bytes());
        golden[24..32].copy_from_slice(&1u64.to_le_bytes()); // pid
        golden[32..40].copy_from_slice(&0xAABB_CCDD_EEFF_0011u64.to_le_bytes());
        golden[40..48].copy_from_slice(&0xDEAD_BEEFu64.to_le_bytes()); // aux0
        golden[48..56].copy_from_slice(&42u64.to_le_bytes()); // aux1
        golden[56..60].copy_from_slice(&2u32.to_le_bytes()); // path_len
        golden[60..64].copy_from_slice(&2u32.to_le_bytes()); // frame_count
        golden[64] = b'/';
        golden[65] = b'f';
        assert_eq!(encode_ok(&sample(b"/f")), golden);
        let dec = decode_request(&golden).unwrap();
        assert_eq!(dec.opcode, VfsOpcode::Open);
        assert_eq!(dec.request_id, 0x1122_3344_5566_7788);
        assert_eq!(dec.pid, ProcessId::new(1));
        assert_eq!(dec.handle, VfsHandle::new(0xAABB_CCDD_EEFF_0011));
        assert_eq!(dec.aux0, 0xDEAD_BEEF);
        assert_eq!(dec.aux1, 42);
        assert_eq!(dec.path, b"/f");
        assert_eq!(dec.second_path, None);
    }

    #[test]
    fn two_path_round_trips() {
        assert_two_path_round_trip(&sample(b""), b"");
        assert_two_path_round_trip(&sample(b"/old"), b"/new");
        assert_two_path_round_trip(&sample(b"/"), b"/x");
        // Frame-boundary shapes on both paths.
        assert_two_path_round_trip(&sample(&[b'a'; 64]), &[b'b'; 65]);
        assert_two_path_round_trip(&sample(&[b'a'; 65]), &[b'b'; 64]);
        let max = std::vec![b'x'; WIRE_MAX_PATH_LEN];
        assert_two_path_round_trip(&sample(&max), &max);
        assert_eq!(
            encoded_len_two_path(WIRE_MAX_PATH_LEN, WIRE_MAX_PATH_LEN),
            Some(8320)
        );
        assert_eq!(
            frame_count_for_two_path(WIRE_MAX_PATH_LEN, WIRE_MAX_PATH_LEN),
            Some(130)
        );
        assert_eq!(encoded_len_two_path(0, 0), Some(128));
        assert_eq!(second_path_encoded_len(0), Some(64));
        assert_eq!(encoded_len_two_path(usize::MAX, 0), None);
        assert_eq!(encoded_len_two_path(0, usize::MAX), None);
        assert_eq!(frame_count_for_two_path(usize::MAX - 63, 0), None);
        // Rename-shaped request: opcode is carried verbatim.
        let mut rename = sample(b"/old/path");
        rename.opcode = VfsOpcode::Rename;
        assert_two_path_round_trip(&rename, b"/new/path");
        // The two-path frame 0 differs from v1 only in frame_count,
        // and the section header is the codec-native frame kind.
        let two = encode_two_ok(&sample(b"/f"), b"/g");
        let one = encode_ok(&sample(b"/f"));
        assert_eq!(two.len(), 256);
        assert_eq!(&two[..56], &one[..56]);
        assert_eq!(&two[56..60], &[2u8, 0, 0, 0]);
        assert_eq!(&two[60..64], &[4u8, 0, 0, 0]);
        assert_eq!(&two[64..128], &one[64..128]);
        assert_eq!(&two[128..132], &WIRE_SECOND_PATH_MAGIC.to_le_bytes());
        assert_eq!(&two[132..136], &[2u8, 0, 0, 0]);
        assert_eq!(&two[136..140], &[2u8, 0, 0, 0]);
        assert!(two[140..192].iter().all(|&b| b == 0));
        assert_eq!(&two[192..194], b"/g");
    }

    #[test]
    fn hostile_second_path_lengths_are_bounds_checked() {
        // sample(b"/f") is 128 bytes (2 frames); its second-path
        // section header starts at offset 128 in a two-path message.
        let good = encode_two_ok(&sample(b"/f"), b"/g");
        assert_eq!(good.len(), 256);
        // second_path_len past the cap, including the u32 extreme:
        // refused before any frame derivation from it.
        for hostile in [4097u32, 1_000_000, u32::MAX] {
            let mut m = good.clone();
            m[132..136].copy_from_slice(&hostile.to_le_bytes());
            assert_eq!(decode_request(&m), Err(VfsError::PathTooLong));
        }
        // Section frame_count disagreeing with second_path_len.
        for hostile in [0u32, 1, 3, 9999, u32::MAX] {
            let mut m = good.clone();
            m[136..140].copy_from_slice(&hostile.to_le_bytes());
            assert_eq!(decode_request(&m), Err(VfsError::InvalidMessageSize));
        }
        // Whole-message frame_count disagreeing with the sum of the
        // single-path and section frame counts (both directions).
        for hostile in [0u32, 2, 3, 5, 9999, u32::MAX] {
            let mut m = good.clone();
            m[60..64].copy_from_slice(&hostile.to_le_bytes());
            assert_eq!(
                decode_request(&m),
                Err(VfsError::InvalidMessageSize),
                "frames {hostile}"
            );
        }
        // second_path_len shrunk within the same padded frame leaves
        // non-zero "padding" behind and is rejected.
        let mut shrunk = encode_two_ok(&sample(b"/f"), b"/longer-target");
        shrunk[132..136].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(decode_request(&shrunk), Err(VfsError::InvalidInput));
    }

    #[test]
    fn hostile_consistent_second_pair_short_input_rejected() {
        // second_path_len, section frame_count, and the whole-message
        // frame_count all agree (max second path: 65 section frames,
        // 67 total) but the buffer holds far fewer bytes: the
        // exact-length check must refuse it.
        let mut short = encode_two_ok(&sample(b"/f"), b"/g");
        short[132..136].copy_from_slice(&(WIRE_MAX_PATH_LEN as u32).to_le_bytes());
        short[136..140].copy_from_slice(&65u32.to_le_bytes());
        short[60..64].copy_from_slice(&67u32.to_le_bytes());
        assert_eq!(decode_request(&short), Err(VfsError::InvalidMessageSize));
        // Every truncation of a two-path message is rejected, and a
        // trailing extra frame is rejected just like truncation.
        let good = encode_two_ok(&sample(b"/some/path"), b"/other/path");
        for cut in 0..good.len() {
            assert_eq!(
                decode_request(&good[..cut]),
                Err(VfsError::InvalidMessageSize),
                "prefix of {cut} bytes must be rejected"
            );
        }
        let mut extra = good.clone();
        extra.extend_from_slice(&[0u8; WIRE_FRAME_BYTES]);
        assert_eq!(decode_request(&extra), Err(VfsError::InvalidMessageSize));
    }

    #[test]
    fn hostile_second_path_header_fields_are_rejected() {
        let good = encode_two_ok(&sample(b"/f"), b"/g");
        // Bad section magic.
        let mut m = good.clone();
        m[128] = 0xFF;
        assert_eq!(decode_request(&m), Err(VfsError::InvalidInput));
        // Non-zero reserved bytes in the section header frame.
        let mut m = good.clone();
        m[128 + 12] = 1;
        assert_eq!(decode_request(&m), Err(VfsError::InvalidReservedField));
        let mut m = good.clone();
        m[128 + 63] = 0xAA;
        assert_eq!(decode_request(&m), Err(VfsError::InvalidReservedField));
        // Non-zero first-path padding (before the section starts).
        let mut m = good.clone();
        m[64 + 2] = 0xAA;
        assert_eq!(decode_request(&m), Err(VfsError::InvalidInput));
        // Non-zero second-path padding, including the final byte.
        let mut m = good.clone();
        let last = m.len() - 1;
        m[last] = 0xFF;
        assert_eq!(decode_request(&m), Err(VfsError::InvalidInput));
        // A v1 message whose frame_count alone claims a second
        // section that is not there is a typed size error, not a read
        // past the end.
        let mut lying = encode_ok(&sample(b"/f"));
        lying[60..64].copy_from_slice(&3u32.to_le_bytes());
        assert_eq!(decode_request(&lying), Err(VfsError::InvalidMessageSize));
        // A garbage frame where the section header must be.
        let mut garbage = encode_ok(&sample(b"/f"));
        garbage.extend_from_slice(&[0xFFu8; WIRE_FRAME_BYTES]);
        garbage.extend_from_slice(&[0u8; WIRE_FRAME_BYTES]);
        garbage[60..64].copy_from_slice(&4u32.to_le_bytes());
        assert_eq!(decode_request(&garbage), Err(VfsError::InvalidInput));
    }

    #[test]
    fn encode_two_path_failures_write_nothing() {
        // Oversize second path.
        let big = std::vec![b'y'; WIRE_MAX_PATH_LEN + 1];
        let mut out = [0xEEu8; 512];
        assert_eq!(
            encode_request_two_path(&mut out, &sample(b"/f"), &big),
            Err(VfsError::PathTooLong)
        );
        assert!(out.iter().all(|&b| b == 0xEE));
        // Oversize first path.
        assert_eq!(
            encode_request_two_path(&mut out, &sample(&big), b"/g"),
            Err(VfsError::PathTooLong)
        );
        assert!(out.iter().all(|&b| b == 0xEE));
        // Undersized output buffer (one frame short of the total).
        let mut small = [0xEEu8; 192];
        assert_eq!(
            encode_request_two_path(&mut small, &sample(b"/f"), b"/g"),
            Err(VfsError::InvalidMessageSize)
        );
        assert!(small.iter().all(|&b| b == 0xEE));
    }

    #[test]
    fn mutated_two_path_buffers_never_panic() {
        let good = encode_two_ok(&sample(b"/some/path"), b"/other/path");
        for i in 0..good.len() {
            let mut m = good.clone();
            m[i] = 0xFF;
            let _ = decode_request(&m);
            let mut m = good.clone();
            m[i] = 0x00;
            let _ = decode_request(&m);
        }
    }
}
