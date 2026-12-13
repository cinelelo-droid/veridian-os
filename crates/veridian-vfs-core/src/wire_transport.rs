//! Host-side loopback VFS transport over the pure wire codec (B2 step 3).
//!
//! [`WireLoopbackTransport`] implements [`VfsTransport`] by composing
//! [`crate::wire_codec`] with the existing typed surface: each typed
//! request is encoded with [`encode_request`], sliced into 8-word
//! frames with [`frame_to_words`] and reassembled with
//! [`words_to_frame`], decoded with [`decode_request`], rebuilt as a
//! typed request, and dispatched to the inner
//! [`InProcessVfsTransport`].  The typed reply is then encoded with
//! the reply framing defined in this module, pushed through the same
//! word-frame stage, decoded, rebuilt, and validated before it is
//! returned.  This proves the codec end-to-end inside one process.
//! Every frame crosses that word stage through a
//! [`WordFrameQueue`]: one 8-word send per frame into a FIFO,
//! one 8-word recv back out (the guest door granularity; see
//! [`WordFrameQueue::send_words`]).
//!
//! The transport is **host-side only**: it touches no syscall, no
//! guest endpoint, and no kernel path.  The guest transport it
//! prepares for does not exist yet, and the `init` guest-boot flags
//! (`GUEST_TRANSPORT_PRESENT` / `GUEST_SERVER_CONSTRUCTIBLE`) remain
//! `false`.
//!
//! The same module also hosts the transport-agnostic server entry
//! `serve_wire_request` (plus its bytes-in wrapper
//! `serve_wire_request_bytes`): decode a request frame, rebuild the
//! typed request through the shared reconstruction helpers, dispatch
//! to the per-op `VfsServer::handle_*` methods, and encode the reply
//! frame through the shared payload serializers.  It touches no
//! syscall either; frame assembly and the reply door stay with the
//! future guest entry loop.
//!
//! # Scope and limitations (codec v1)
//!
//! * Buffer *contents* cross the wire on the step-3 data plane: a
//!   transport-local chunked trailer ([`WIRE_DATA_MAGIC`]) appended
//!   after the codec message (request direction for `Write`, reply
//!   direction for `Read`), still sliced into 8-word frames.  The
//!   codec itself is unchanged (its `aux0` still carries only the
//!   `Read`/`Write` byte count); the trailer carries the bytes.  See
//!   [`encode_data`] for the format and checksum/length discipline.
//! * `PathRef`/`BufferRef` pointers are address-space tokens, not
//!   data.  Path *bytes* cross the wire inline (staged from mock
//!   memory exactly as `InProcessVfsTransport` stages them); the
//!   rebuilt typed request re-points at the original mock address so
//!   the inner transport re-resolves identically.
//! * `Rename`'s second path travels in the codec-native second-path
//!   frame kind ([`crate::wire_codec::encode_request_two_path`]),
//!   word-framed like every other frame; single-path messages keep
//!   the v1 encoding byte-for-byte.
//! * Requests that fail the typed gates (`VfsMessageHeader::validate`,
//!   opcode/payload-size match, reserved-field zero checks mirroring
//!   each request's `validate()`) are rejected at the wire stage with
//!   that typed error instead of being dispatched.  For every request
//!   that passes the typed `validate()`s, the reply through this
//!   transport is identical to direct dispatch.
//!
//! # Data plane (step 3)
//!
//! `Write`: the loopback snapshots the source bytes from mock memory
//! (after the same `validate_buffer_access` gate the inner transport
//! applies) and round-trips them through the chunked trailer; the
//! decoded bytes are proven byte-identical to the snapshot, and
//! only then is the request dispatched.  A data-plane decode
//! failure (truncation, hostile length/offset, checksum mismatch
//! from a mutated byte) is *refused*: the typed error reply is
//! returned and nothing is dispatched.
//!
//! `Read`: mock memory offers no readback of a writable region, so
//! the loopback sources the reply bytes by *peeking* — after the
//! same lookup/rights checks the inner read applies, it reads via
//! the driver at the current offset and immediately seeks back by
//! the peeked count, restoring the offset exactly.  The peeked bytes
//! round-trip through the chunked trailer (a decode failure is
//! refused the same way: typed error, offset untouched, nothing
//! dispatched) and the inner dispatch then delivers the identical
//! byte range.  Peek failures of any kind fall through to plain
//! dispatch, so canonical inner errors (bad handle, directory,
//! rights) stay byte-identical to direct dispatch.
//!
//! # Reply framing
//!
//! The codec defines only request framing, so this module defines the
//! reply mirror image (all integers little-endian).  Frame 0 (64
//! bytes): magic [`WIRE_REPLY_MAGIC`], ABI version, opcode, flags
//! (zero), reserved (zero), `request_id`, `pid`, result code (`i32`),
//! typed `payload_size`, actual `payload_len`, whole-message
//! `frame_count`, then 16 reserved zero bytes.  The serialized typed
//! payload follows, zero-padded to a whole frame; padding must be
//! zero on decode.  Decoding is bounds-checked before any slicing,
//! exactly like [`decode_request`]: truncated messages, trailing
//! garbage, hostile lengths, and unknown result codes are typed
//! errors, never panics.

use alloc::boxed::Box;
use alloc::collections::VecDeque;

use crate::error::{VfsError, VfsResult, VfsResultCode};
use crate::inprocess_transport::InProcessVfsTransport;
use crate::ipc::{
    is_supported_abi_version, validate_reply_flags, AcknowledgeHandleClaimRequest,
    AcknowledgeHandleClaimResponse, AcknowledgeHandleMoveRequest, AcknowledgeHandleMoveResponse,
    CancelHandleRequest, CancelHandleResponse, ClaimHandleRequest, ClaimHandleResponse,
    CloseRequest, CloseResponse, CreateRequest, CreateResponse, MkdirRequest, MkdirResponse,
    ObserveHandleMoveRequest, ObserveHandleMoveResponse, OfferHandleRequest, OfferHandleResponse,
    OpenRequest, OpenResponse, ReadDirRequest, ReadDirResponse, ReadRequest, ReadResponse,
    RenameRequest, RenameResponse, RmdirRequest, RmdirResponse, SeekRequest, SeekResponse,
    StatRequest, StatResponse, UnlinkRequest, UnlinkResponse, VfsDirEntry, VfsMessageHeader,
    VfsOpcode, VfsReplyHeader, WriteRequest, WriteResponse, VFS_ABI_VERSION, VFS_MAX_PAYLOAD_SIZE,
};
use crate::fs_mock::VFS_MOCK_MAX_FILE_SIZE;
use crate::memory::VFS_MAX_MOCK_REGION_SIZE;
use crate::mock_transport::VfsTransport;
use crate::path::VFS_MAX_PATH_LEN;
use crate::security::VfsRights;
use crate::server::VfsServer;
use crate::types::{
    BufferRef, FileMode, FileStat, FileType, OpenFlags, PathRef, ProcessId, SeekWhence, VfsHandle,
};
use crate::wire_codec::{
    decode_request, encode_request, encode_request_two_path, encoded_len_two_path,
    frame_to_words, words_to_frame, DecodedWireRequest, WireRequest, WIRE_FRAME_BYTES,
    WIRE_FRAME_WORDS, WIRE_MAX_PATH_LEN,
};

/// Frame-0 magic for reply messages: the ASCII bytes `VFS2` LE.
pub const WIRE_REPLY_MAGIC: u32 = 0x3253_4656;
/// Maximum serialized reply payload this framing carries, in bytes.
/// The largest typed payload (ReadDir, 84 bytes) fits comfortably;
/// anything larger is rejected before slicing.
pub const WIRE_REPLY_MAX_PAYLOAD: usize = 256;

const fn padded_len(n: usize) -> usize {
    n.wrapping_add(WIRE_FRAME_BYTES - 1) / WIRE_FRAME_BYTES * WIRE_FRAME_BYTES
}

/// Exact encoded length of a reply message with a `payload_len`-byte
/// payload, or `None` on overflow.
pub const fn reply_encoded_len(payload_len: usize) -> Option<usize> {
    WIRE_FRAME_BYTES.checked_add(padded_len(payload_len))
}

/// Largest request message the loopback stages: the codec maximum
/// two-path message (both paths at the cap).
pub const WIRE_REQUEST_BUF_BYTES: usize = 8320;
/// Largest reply message the loopback stages.
pub const WIRE_REPLY_BUF_BYTES: usize = 320;

const _: () = assert!(
    WIRE_REQUEST_BUF_BYTES >= encoded_len_two_path(WIRE_MAX_PATH_LEN, WIRE_MAX_PATH_LEN).unwrap()
);
const _: () = assert!(WIRE_REPLY_BUF_BYTES >= reply_encoded_len(WIRE_REPLY_MAX_PAYLOAD).unwrap());

/// Trailer/chunk-header magic for data-plane messages: the ASCII
/// bytes `VFS4` read little-endian.
pub const WIRE_DATA_MAGIC: u32 = 0x3453_4656;
/// Payload bytes carried by one data chunk (one payload frame).
pub const WIRE_DATA_CHUNK_PAYLOAD_MAX: usize = WIRE_FRAME_BYTES;
/// Maximum data-plane payload, in bytes.  Mirrors the mock-memory
/// region cap: a loopback buffer can never validly exceed one
/// region, so this bounds every staging buffer on the data plane.
/// This production bound stays 4096 even where test region
/// storage is enlarged (`cfg(test)`): an oversize but well-formed
/// write buffer is refused at staging with `FileTooLarge` (see
/// `send_write`), never truncated to fit.
pub const WIRE_DATA_MAX_LEN: usize = VFS_MAX_MOCK_REGION_SIZE;
/// Largest encoded data message the loopback stages: one trailer
/// header frame plus, per chunk, a header frame and a payload frame
/// (129 frames for a maximal payload).
pub const WIRE_DATA_BUF_BYTES: usize = 8256;

const _: () = assert!(WIRE_DATA_BUF_BYTES == data_encoded_len(WIRE_DATA_MAX_LEN).unwrap());

/// Exact encoded length of a data message carrying `payload_len`
/// bytes: one trailer header frame plus two frames (chunk header +
/// payload) per chunk, or `None` on overflow.
pub const fn data_encoded_len(payload_len: usize) -> Option<usize> {
    let chunks = match payload_len.checked_add(WIRE_DATA_CHUNK_PAYLOAD_MAX - 1) {
        Some(v) => v / WIRE_DATA_CHUNK_PAYLOAD_MAX,
        None => return None,
    };
    let frames = match chunks.checked_mul(2) {
        Some(v) => match v.checked_add(1) {
            Some(f) => f,
            None => return None,
        },
        None => return None,
    };
    frames.checked_mul(WIRE_FRAME_BYTES)
}

/// FNV-1a 32-bit checksum over `bytes`.  Corruption detection for
/// the loopback data plane only — not a security MAC.
fn fnv1a32(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811C_9DC5;
    for &b in bytes {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

/// Encode one data-plane message into `out` and return the number
/// of bytes written (always a whole number of frames).  Format (all
/// integers little-endian, every unit one 64-byte word frame):
///
/// * Trailer header frame: magic [`WIRE_DATA_MAGIC`], `total_len`
///   (`u32`), `chunk_count` (`u32`, `ceil(total_len / 64)`, zero for
///   an empty payload), `total_checksum` (FNV-1a 32 over all payload
///   bytes), then 48 reserved zero bytes.
/// * Per chunk `i`: a chunk header frame (magic, `offset` =
///   `i * 64`, `chunk_len` = payload bytes in this chunk,
///   `chunk_checksum` = FNV-1a 32 over those bytes, 48 reserved
///   zero bytes) followed by one payload frame holding the chunk
///   bytes, zero-padded to the frame boundary.
///
/// All validation (payload cap, output capacity) happens before any
/// byte is written, so a failed call leaves `out` unmodified.
/// Errors: `InvalidMessageSize` if `payload` exceeds
/// [`WIRE_DATA_MAX_LEN`] or `out` is too small.
pub fn encode_data(out: &mut [u8], payload: &[u8]) -> VfsResult<usize> {
    if payload.len() > WIRE_DATA_MAX_LEN {
        return Err(VfsError::InvalidMessageSize);
    }
    let total = data_encoded_len(payload.len()).ok_or(VfsError::InvalidMessageSize)?;
    if out.len() < total {
        return Err(VfsError::InvalidMessageSize);
    }
    let chunks = payload.len().div_ceil(WIRE_DATA_CHUNK_PAYLOAD_MAX);
    for b in &mut out[..total] {
        *b = 0;
    }
    put_u32(out, 0, WIRE_DATA_MAGIC);
    put_u32(out, 4, payload.len() as u32);
    put_u32(out, 8, chunks as u32);
    put_u32(out, 12, fnv1a32(payload));
    for i in 0..chunks {
        let base = WIRE_FRAME_BYTES + i * 2 * WIRE_FRAME_BYTES;
        let start = i * WIRE_DATA_CHUNK_PAYLOAD_MAX;
        let end = (start + WIRE_DATA_CHUNK_PAYLOAD_MAX).min(payload.len());
        put_u32(out, base, WIRE_DATA_MAGIC);
        put_u32(out, base + 4, start as u32);
        put_u32(out, base + 8, (end - start) as u32);
        put_u32(out, base + 12, fnv1a32(&payload[start..end]));
        out[base + WIRE_FRAME_BYTES..base + WIRE_FRAME_BYTES + (end - start)]
            .copy_from_slice(&payload[start..end]);
    }
    Ok(total)
}

/// Decode one data-plane message from `input` (which must contain
/// exactly one encoded message) into `out`, returning the payload
/// length written.  Every length/offset from the wire is
/// bounds-checked with checked arithmetic before any slicing, chunk
/// offsets/lengths must match their sequential positions, padding
/// and reserved bytes must be zero, and both the per-chunk and
/// whole-payload FNV-1a checksums must match — a byte mutated
/// mid-stream is therefore detected, never silently delivered.
/// Truncation, trailing garbage, and hostile lengths/offsets are
/// typed errors, never panics.  On error `out` may be partially
/// written and its contents are unspecified.
///
/// Errors: `InvalidMessageSize` for bad total length/frame or chunk
/// counts (including a wire `total_len` past [`WIRE_DATA_MAX_LEN`]
/// and an undersized `out`); `InvalidInput` for bad magic, wrong
/// chunk offset, non-zero padding, or checksum mismatch;
/// `InvalidReservedField` for non-zero reserved bytes.
// inline(always): the guest shell calls this from its copied
// `.shell.text` payload vspace, where init `.text` is not mapped.
#[inline(always)]
pub fn decode_data(input: &[u8], out: &mut [u8]) -> VfsResult<usize> {
    if input.len() < WIRE_FRAME_BYTES || !input.len().is_multiple_of(WIRE_FRAME_BYTES) {
        return Err(VfsError::InvalidMessageSize);
    }
    if get_u32(input, 0) != WIRE_DATA_MAGIC {
        return Err(VfsError::InvalidInput);
    }
    let total_len = get_u32(input, 4) as usize;
    if total_len > WIRE_DATA_MAX_LEN {
        return Err(VfsError::InvalidMessageSize);
    }
    let expected_bytes = data_encoded_len(total_len).ok_or(VfsError::InvalidMessageSize)?;
    let expected_chunks = total_len.div_ceil(WIRE_DATA_CHUNK_PAYLOAD_MAX);
    if get_u32(input, 8) as usize != expected_chunks || input.len() != expected_bytes {
        return Err(VfsError::InvalidMessageSize);
    }
    if out.len() < total_len {
        return Err(VfsError::InvalidMessageSize);
    }
    if input[16..64].iter().any(|&b| b != 0) {
        return Err(VfsError::InvalidReservedField);
    }
    let total_checksum = get_u32(input, 12);
    for i in 0..expected_chunks {
        let base = WIRE_FRAME_BYTES + i * 2 * WIRE_FRAME_BYTES;
        if get_u32(input, base) != WIRE_DATA_MAGIC {
            return Err(VfsError::InvalidInput);
        }
        if input[base + 16..base + 64].iter().any(|&b| b != 0) {
            return Err(VfsError::InvalidReservedField);
        }
        let offset = i * WIRE_DATA_CHUNK_PAYLOAD_MAX;
        if get_u32(input, base + 4) as usize != offset {
            return Err(VfsError::InvalidInput);
        }
        let chunk_len = get_u32(input, base + 8) as usize;
        let expected_len = (total_len - offset).min(WIRE_DATA_CHUNK_PAYLOAD_MAX);
        if chunk_len != expected_len {
            return Err(VfsError::InvalidMessageSize);
        }
        let payload_start = base + WIRE_FRAME_BYTES;
        let payload_end = payload_start + chunk_len;
        if input[payload_end..payload_start + WIRE_FRAME_BYTES]
            .iter()
            .any(|&b| b != 0)
        {
            return Err(VfsError::InvalidInput);
        }
        let chunk = &input[payload_start..payload_end];
        if fnv1a32(chunk) != get_u32(input, base + 12) {
            return Err(VfsError::InvalidInput);
        }
        out[offset..offset + chunk_len].copy_from_slice(chunk);
    }
    if fnv1a32(&out[..total_len]) != total_checksum {
        return Err(VfsError::InvalidInput);
    }
    Ok(total_len)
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

/// A decoded reply. `payload` borrows the caller's input buffer;
/// decoding performs no allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedWireReply<'a> {
    pub opcode: VfsOpcode,
    pub request_id: u64,
    pub pid: ProcessId,
    pub result: VfsResultCode,
    pub payload_size: u32,
    pub payload: &'a [u8],
}

/// Encode one reply into `out` (see the module docs for the format)
/// and return the number of bytes written.  All validation happens
/// before any byte is written, so a failed call leaves `out`
/// unmodified.  Errors: `InvalidMessageSize` if `payload` exceeds
/// [`WIRE_REPLY_MAX_PAYLOAD`] or `out` is too small.
pub fn encode_reply(
    out: &mut [u8],
    opcode: VfsOpcode,
    request_id: u64,
    pid: ProcessId,
    result: VfsResultCode,
    payload_size: u32,
    payload: &[u8],
) -> VfsResult<usize> {
    if payload.len() > WIRE_REPLY_MAX_PAYLOAD {
        return Err(VfsError::InvalidMessageSize);
    }
    let total = reply_encoded_len(payload.len()).ok_or(VfsError::InvalidMessageSize)?;
    if out.len() < total {
        return Err(VfsError::InvalidMessageSize);
    }
    for b in &mut out[..total] {
        *b = 0;
    }
    put_u32(out, 0, WIRE_REPLY_MAGIC);
    put_u16(out, 4, VFS_ABI_VERSION);
    put_u16(out, 6, opcode.raw());
    put_u32(out, 8, 0); // flags: none defined in v1
    put_u32(out, 12, 0); // reserved
    put_u64(out, 16, request_id);
    put_u64(out, 24, pid.raw());
    put_u32(out, 32, result.raw() as u32);
    put_u32(out, 36, payload_size);
    put_u32(out, 40, payload.len() as u32);
    put_u32(out, 44, (total / WIRE_FRAME_BYTES) as u32);
    out[WIRE_FRAME_BYTES..WIRE_FRAME_BYTES + payload.len()].copy_from_slice(payload);
    Ok(total)
}

/// Decode one reply message from `input`, which must contain exactly
/// one encoded reply.  Lengths from the wire are bounds-checked with
/// checked arithmetic before any slicing; truncation, trailing
/// garbage, and hostile lengths are typed errors, never panics.
// inline(always): see decode_data (shell payload vspace constraint).
#[inline(always)]
pub fn decode_reply(input: &[u8]) -> VfsResult<DecodedWireReply<'_>> {
    if input.len() < WIRE_FRAME_BYTES || !input.len().is_multiple_of(WIRE_FRAME_BYTES) {
        return Err(VfsError::InvalidMessageSize);
    }
    if get_u32(input, 0) != WIRE_REPLY_MAGIC {
        return Err(VfsError::InvalidInput);
    }
    let abi_version = get_u16(input, 4);
    if !is_supported_abi_version(abi_version) {
        return Err(VfsError::InvalidAbiVersion);
    }
    let opcode = VfsOpcode::from_raw(get_u16(input, 6)).ok_or(VfsError::InvalidOpcode)?;
    validate_reply_flags(get_u32(input, 8))?;
    if get_u32(input, 12) != 0 {
        return Err(VfsError::InvalidReservedField);
    }
    let result = VfsResultCode(get_u32(input, 32) as i32);
    if result.raw() > 0 || (result.is_err() && VfsError::from_result_code(result).is_none()) {
        return Err(VfsError::InvalidResultCode);
    }
    let payload_size = get_u32(input, 36);
    if payload_size > VFS_MAX_PAYLOAD_SIZE {
        return Err(VfsError::InvalidInput);
    }
    let payload_len = get_u32(input, 40) as usize;
    if payload_len > WIRE_REPLY_MAX_PAYLOAD {
        return Err(VfsError::InvalidMessageSize);
    }
    let expected_bytes = reply_encoded_len(payload_len).ok_or(VfsError::InvalidMessageSize)?;
    if get_u32(input, 44) as usize != expected_bytes / WIRE_FRAME_BYTES {
        return Err(VfsError::InvalidMessageSize);
    }
    if input.len() != expected_bytes {
        return Err(VfsError::InvalidMessageSize);
    }
    if input[48..64].iter().any(|&b| b != 0) {
        return Err(VfsError::InvalidReservedField);
    }
    let payload_end = WIRE_FRAME_BYTES + payload_len;
    if input[payload_end..expected_bytes].iter().any(|&b| b != 0) {
        return Err(VfsError::InvalidInput);
    }
    Ok(DecodedWireReply {
        opcode,
        request_id: get_u64(input, 16),
        pid: ProcessId::new(get_u64(input, 24)),
        result,
        payload_size,
        payload: &input[WIRE_FRAME_BYTES..payload_end],
    })
}

/// One-shot corruption applied to the next encoded reply in the
/// transport's word stage — a test-only fault injector proving that
/// hostile reply bytes surface as typed errors, never panics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireFault {
    /// Deliver only the first `n` bytes of the encoded reply.
    TruncateReply(usize),
    /// XOR the byte at `offset` (from the message start) with `xor`.
    CorruptReplyByte { offset: usize, xor: u8 },
    /// Replace the whole encoded reply with `0xFF` bytes.
    GarbageReply,
    /// Increment the encoded reply's `request_id` by one.
    WrongReplyRequestId,
}

/// One-shot corruption applied to the next data-plane message in
/// either direction (a `Write` request's data trailer or a `Read`
/// reply's data trailer) — a test-only fault injector proving that
/// mutated payload bytes are detected by the framing checksums and
/// refused with typed errors, never delivered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireDataFault {
    /// Deliver only the first `n` bytes of the encoded data message.
    TruncateData(usize),
    /// XOR the byte at `offset` (from the data message start) with
    /// `xor` — e.g. a payload byte mid-stream.
    CorruptDataByte { offset: usize, xor: u8 },
    /// Replace the whole encoded data message with `0xFF` bytes.
    GarbageData,
}

/// Host-side FIFO queue of whole 8-word wire frames: the mirror
/// of the guest door in `init/src/runtime.rs`, where one
/// `send_words` syscall carries at most 8 words (empty or over
/// 8 words returns `u64::MAX` without issuing the syscall) and
/// one `recv` lands in an 8-word output slot.  Every frame this
/// queue carries enters through `frame_to_words` (exactly 8
/// words per send) and leaves through `words_to_frame`, in
/// send order, so a `VfsClient` over the queue-backed loopback
/// exercises the same send/recv granularity the guest shell
/// will use.  Refusals are typed: a send that is not exactly
/// one whole frame is `InvalidMessageSize` and queues nothing
/// (the guest door never emits partial frames, so nothing is
/// padded short); a recv on an empty queue is `WouldBlock`
/// (the guest recv would block) and writes nothing.
#[derive(Debug, Clone, Default)]
pub struct WordFrameQueue {
    frames: VecDeque<[u64; WIRE_FRAME_WORDS]>,
    sent_frames: u64,
    received_frames: u64,
}

impl WordFrameQueue {
    /// An empty queue with zeroed counters.
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue one send of exactly 8 words.  Any other length —
    /// empty, partial, or over the guest 8-word ceiling — is
    /// `InvalidMessageSize`, queues nothing, counters untouched.
    pub fn send_words(&mut self, words: &[u64]) -> VfsResult<()> {
        if words.len() != WIRE_FRAME_WORDS {
            return Err(VfsError::InvalidMessageSize);
        }
        let mut frame = [0u64; WIRE_FRAME_WORDS];
        frame.copy_from_slice(words);
        self.frames.push_back(frame);
        self.sent_frames += 1;
        Ok(())
    }

    /// Dequeue the oldest queued send as its 8 words.
    /// `WouldBlock` when the queue is empty.
    pub fn recv_words(&mut self) -> VfsResult<[u64; WIRE_FRAME_WORDS]> {
        let frame = self.frames.pop_front().ok_or(VfsError::WouldBlock)?;
        self.received_frames += 1;
        Ok(frame)
    }

    /// Queue one whole 64-byte frame (`frame_to_words` + send).
    pub fn send_frame(&mut self, frame: &[u8]) -> VfsResult<()> {
        let words = frame_to_words(frame)?;
        self.send_words(&words)
    }

    /// Dequeue the oldest queued frame into `out` (recv +
    /// `words_to_frame`).  An undersized `out` is refused
    /// before anything is dequeued; an empty queue is
    /// `WouldBlock` and writes nothing.
    pub fn recv_frame(&mut self, out: &mut [u8]) -> VfsResult<()> {
        if out.len() < WIRE_FRAME_BYTES {
            return Err(VfsError::InvalidMessageSize);
        }
        let words = self.recv_words()?;
        words_to_frame(&words, out)
    }

    /// Push every frame in `buf` through the queue and back:
    /// all frames are sent first (one 8-word send each), then
    /// all are received in FIFO order into the same buffer.
    /// `buf.len()` must be a whole number of frames (guaranteed
    /// by the encoders); a partial trailing frame is refused
    /// before anything is sent.  On success the queue is back
    /// to its prior depth and `buf` is byte-identical.
    pub fn round_trip_frames(&mut self, buf: &mut [u8]) -> VfsResult<()> {
        if !buf.len().is_multiple_of(WIRE_FRAME_BYTES) {
            return Err(VfsError::InvalidMessageSize);
        }
        for frame in buf.chunks(WIRE_FRAME_BYTES) {
            self.send_frame(frame)?;
        }
        for frame in buf.chunks_mut(WIRE_FRAME_BYTES) {
            self.recv_frame(frame)?;
        }
        Ok(())
    }

    /// Frames currently queued (sent but not yet received).
    pub fn queued_frames(&self) -> usize {
        self.frames.len()
    }

    /// Whole frames accepted by send since construction.
    pub fn sent_frames(&self) -> u64 {
        self.sent_frames
    }

    /// Whole frames delivered by recv since construction.
    pub fn received_frames(&self) -> u64 {
        self.received_frames
    }
}

/// Owned copy of a decoded wire request (path bytes verified against
/// the bytes that were encoded, then only lengths are retained).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DecodedOwnedRequest {
    opcode: VfsOpcode,
    request_id: u64,
    pid: ProcessId,
    handle: VfsHandle,
    aux0: u64,
    aux1: u64,
    path_len: usize,
    second_path_len: Option<usize>,
}

/// Typed request gate applied before encoding: the header must pass
/// `VfsMessageHeader::validate`, carry this method's opcode, and
/// declare this type's exact payload size — the same conditions the
/// typed request `validate()`s enforce.
fn header_gate(header: &VfsMessageHeader, opcode: VfsOpcode, payload_size: u32) -> VfsResult<()> {
    header.validate()?;
    if header.opcode != opcode.raw() {
        return Err(VfsError::InvalidOpcode);
    }
    if header.payload_size != payload_size {
        return Err(VfsError::InvalidMessageSize);
    }
    Ok(())
}

/// Serialized payload length for `opcode`'s reply (see the payload
/// layouts in the `finish_*` helpers).
const fn expected_reply_payload_len(opcode: VfsOpcode) -> usize {
    match opcode {
        VfsOpcode::Open | VfsOpcode::Create => 8,
        VfsOpcode::Read | VfsOpcode::Write => 8,
        VfsOpcode::Seek => 8,
        VfsOpcode::Stat => 32,
        VfsOpcode::ReadDir => 88,
        VfsOpcode::OfferHandle => 8,
        VfsOpcode::ClaimHandle => 24,
        VfsOpcode::ObserveHandleMove => 24,
        VfsOpcode::Close
        | VfsOpcode::Mkdir
        | VfsOpcode::Unlink
        | VfsOpcode::Rename
        | VfsOpcode::Rmdir
        | VfsOpcode::CancelHandle
        | VfsOpcode::AcknowledgeHandleMove
        | VfsOpcode::AcknowledgeHandleClaim => 0,
    }
}

fn err_header(opcode: VfsOpcode, rid: u64, pid: ProcessId, err: VfsError) -> VfsReplyHeader {
    VfsReplyHeader::err(opcode, rid, pid, err)
}

fn err_open(req: &OpenRequest, err: VfsError) -> OpenResponse {
    OpenResponse {
        header: err_header(VfsOpcode::Open, req.header.request_id, req.header.pid, err),
        handle: VfsHandle::INVALID,
    }
}

fn err_close(req: &CloseRequest, err: VfsError) -> CloseResponse {
    CloseResponse {
        header: err_header(VfsOpcode::Close, req.header.request_id, req.header.pid, err),
    }
}

fn err_read(req: &ReadRequest, err: VfsError) -> ReadResponse {
    ReadResponse {
        header: err_header(VfsOpcode::Read, req.header.request_id, req.header.pid, err),
        bytes: 0,
    }
}

fn err_write(req: &WriteRequest, err: VfsError) -> WriteResponse {
    WriteResponse {
        header: err_header(VfsOpcode::Write, req.header.request_id, req.header.pid, err),
        bytes: 0,
    }
}

fn err_seek(req: &SeekRequest, err: VfsError) -> SeekResponse {
    SeekResponse {
        header: err_header(VfsOpcode::Seek, req.header.request_id, req.header.pid, err),
        offset: 0,
    }
}

fn err_stat(req: &StatRequest, err: VfsError) -> StatResponse {
    StatResponse {
        header: err_header(VfsOpcode::Stat, req.header.request_id, req.header.pid, err),
        stat: FileStat::new(FileType::Unknown, 0, FileMode::empty(), 0),
    }
}

fn err_readdir(req: &ReadDirRequest, err: VfsError) -> ReadDirResponse {
    ReadDirResponse {
        header: err_header(VfsOpcode::ReadDir, req.header.request_id, req.header.pid, err),
        entry: VfsDirEntry {
            file_type: FileType::Unknown,
            name_len: 0,
            reserved: 0,
            size: 0,
            name: [0u8; crate::ipc::VFS_DIRENT_NAME_MAX],
        },
        has_entry: 0,
        end_of_dir: 0,
        reserved: 0,
    }
}

fn err_create(req: &CreateRequest, err: VfsError) -> CreateResponse {
    CreateResponse {
        header: err_header(VfsOpcode::Create, req.header.request_id, req.header.pid, err),
        handle: VfsHandle::INVALID,
    }
}

fn err_mkdir(req: &MkdirRequest, err: VfsError) -> MkdirResponse {
    MkdirResponse {
        header: err_header(VfsOpcode::Mkdir, req.header.request_id, req.header.pid, err),
    }
}

fn err_unlink(req: &UnlinkRequest, err: VfsError) -> UnlinkResponse {
    UnlinkResponse {
        header: err_header(VfsOpcode::Unlink, req.header.request_id, req.header.pid, err),
    }
}

fn err_rmdir(req: &RmdirRequest, err: VfsError) -> RmdirResponse {
    RmdirResponse {
        header: err_header(VfsOpcode::Rmdir, req.header.request_id, req.header.pid, err),
    }
}

fn err_rename(req: &RenameRequest, err: VfsError) -> RenameResponse {
    RenameResponse {
        header: err_header(VfsOpcode::Rename, req.header.request_id, req.header.pid, err),
    }
}

fn err_offer(req: &OfferHandleRequest, err: VfsError) -> OfferHandleResponse {
    OfferHandleResponse {
        header: err_header(VfsOpcode::OfferHandle, req.header.request_id, req.header.pid, err),
        delivery_id: 0,
    }
}

fn err_claim(req: &ClaimHandleRequest, err: VfsError) -> ClaimHandleResponse {
    ClaimHandleResponse {
        header: err_header(VfsOpcode::ClaimHandle, req.header.request_id, req.header.pid, err),
        handle: VfsHandle::INVALID,
        flags: 0,
        granted_rights: 0,
        mode: 0,
        reserved: [0; 6],
    }
}

fn err_cancel(req: &CancelHandleRequest, err: VfsError) -> CancelHandleResponse {
    CancelHandleResponse {
        header: err_header(VfsOpcode::CancelHandle, req.header.request_id, req.header.pid, err),
    }
}

fn err_observe(req: &ObserveHandleMoveRequest, err: VfsError) -> ObserveHandleMoveResponse {
    ObserveHandleMoveResponse {
        header: err_header(
            VfsOpcode::ObserveHandleMove,
            req.header.request_id,
            req.header.pid,
            err,
        ),
        delivery_id: 0,
        source_handle: 0,
        status: 0,
        reserved0: 0,
        reserved1: 0,
    }
}

fn err_ack_move(req: &AcknowledgeHandleMoveRequest, err: VfsError) -> AcknowledgeHandleMoveResponse {
    AcknowledgeHandleMoveResponse {
        header: err_header(
            VfsOpcode::AcknowledgeHandleMove,
            req.header.request_id,
            req.header.pid,
            err,
        ),
    }
}

fn err_ack_claim(
    req: &AcknowledgeHandleClaimRequest,
    err: VfsError,
) -> AcknowledgeHandleClaimResponse {
    AcknowledgeHandleClaimResponse {
        header: err_header(
            VfsOpcode::AcknowledgeHandleClaim,
            req.header.request_id,
            req.header.pid,
            err,
        ),
    }
}

/// Shared reply payload serializers: the single definition of each
/// typed response payload layout, used by the loopback `finish_*`
/// helpers and by `serve_wire_request` so the two paths cannot
/// diverge on the wire.
fn u64_payload(v: u64) -> [u8; 8] {
    let mut payload = [0u8; 8];
    put_u64(&mut payload, 0, v);
    payload
}

fn handle_payload(handle: VfsHandle) -> [u8; 8] {
    u64_payload(handle.raw())
}

fn stat_payload(rsp: &StatResponse) -> [u8; 32] {
    // FileStat payload (32 bytes): file_type@0, size@8, mode@16,
    // link_count@20, reserved@24; padding bytes stay zero.
    let mut payload = [0u8; 32];
    payload[0] = rsp.stat.file_type.raw();
    put_u64(&mut payload, 8, rsp.stat.size);
    put_u16(&mut payload, 16, rsp.stat.mode.raw());
    put_u32(&mut payload, 20, rsp.stat.link_count);
    put_u32(&mut payload, 24, rsp.stat.reserved);
    payload
}

fn readdir_payload(rsp: &ReadDirResponse) -> [u8; 88] {
    // Payload (88 bytes = typed payload_size): entry
    // file_type@0, name_len@2, reserved@4, size@8, name@16..80;
    // has_entry@80, end_of_dir@81, reserved@82, tail pad @84..88.
    let mut payload = [0u8; 88];
    payload[0] = rsp.entry.file_type.raw();
    put_u16(&mut payload, 2, rsp.entry.name_len);
    put_u16(&mut payload, 4, rsp.entry.reserved);
    put_u64(&mut payload, 8, rsp.entry.size);
    payload[16..80].copy_from_slice(&rsp.entry.name);
    payload[80] = rsp.has_entry;
    payload[81] = rsp.end_of_dir;
    put_u16(&mut payload, 82, rsp.reserved);
    payload
}

fn claim_payload(rsp: &ClaimHandleResponse) -> [u8; 24] {
    // Payload (24 bytes): handle@0, flags@8, granted_rights@12,
    // mode@16, reserved@18..24.
    let mut payload = [0u8; 24];
    put_u64(&mut payload, 0, rsp.handle.raw());
    put_u32(&mut payload, 8, rsp.flags);
    put_u32(&mut payload, 12, rsp.granted_rights);
    put_u16(&mut payload, 16, rsp.mode);
    payload[18..24].copy_from_slice(&rsp.reserved);
    payload
}

fn observe_payload(rsp: &ObserveHandleMoveResponse) -> [u8; 24] {
    // Payload (24 bytes): delivery_id@0, source_handle@8,
    // status@16, reserved0@18, reserved1@20.
    let mut payload = [0u8; 24];
    put_u64(&mut payload, 0, rsp.delivery_id);
    put_u64(&mut payload, 8, rsp.source_handle);
    put_u16(&mut payload, 16, rsp.status);
    put_u16(&mut payload, 18, rsp.reserved0);
    put_u32(&mut payload, 20, rsp.reserved1);
    payload
}

/// Host-side loopback transport: codec round-trip around an inner
/// [`InProcessVfsTransport`].  See the module docs for the pipeline
/// and the v1 limitations.  Buffers are heap-boxed (following the
/// `MockUserMemory` precedent) so moving the transport copies
/// pointers, not kilobytes of staging.
#[derive(Debug, Clone)]
pub struct WireLoopbackTransport {
    inner: InProcessVfsTransport,
    word_queue: WordFrameQueue,
    req_buf: Box<[u8]>,
    reply_buf: Box<[u8]>,
    data_wire: Box<[u8]>,
    data_decoded: Box<[u8]>,
    next_reply_fault: Option<WireFault>,
    next_data_fault: Option<WireDataFault>,
}

impl WireLoopbackTransport {
    /// Wrap `inner` as the typed dispatch target.
    pub fn new(inner: InProcessVfsTransport) -> Self {
        Self {
            inner,
            word_queue: WordFrameQueue::new(),
            req_buf: alloc::boxed::Box::new([0u8; WIRE_REQUEST_BUF_BYTES]),
            reply_buf: alloc::boxed::Box::new([0u8; WIRE_REPLY_BUF_BYTES]),
            data_wire: alloc::boxed::Box::new([0u8; WIRE_DATA_BUF_BYTES]),
            data_decoded: alloc::boxed::Box::new([0u8; WIRE_DATA_MAX_LEN]),
            next_reply_fault: None,
            next_data_fault: None,
        }
    }

    /// Return a reference to the inner typed transport.
    pub fn inner(&self) -> &InProcessVfsTransport {
        &self.inner
    }

    /// Return a mutable reference to the inner typed transport.
    pub fn inner_mut(&mut self) -> &mut InProcessVfsTransport {
        &mut self.inner
    }

    /// Return a reference to the word-frame queue every frame
    /// crosses (depth and send/recv counters; the queue is
    /// drained again between operations).
    pub fn word_queue(&self) -> &WordFrameQueue {
        &self.word_queue
    }

    /// Return a mutable reference to the word-frame queue.
    pub fn word_queue_mut(&mut self) -> &mut WordFrameQueue {
        &mut self.word_queue
    }

    /// Schedule a one-shot corruption of the next reply's wire bytes.
    /// Test-only fault injection; production loopback use never sets
    /// a fault.
    pub fn inject_reply_fault(&mut self, fault: WireFault) {
        self.next_reply_fault = Some(fault);
    }

    /// Schedule a one-shot corruption of the next data-plane
    /// message (either direction).  Test-only fault injection;
    /// production loopback use never sets a fault.
    pub fn inject_data_fault(&mut self, fault: WireDataFault) {
        self.next_data_fault = Some(fault);
    }

    /// Stage path bytes exactly as the inner transport does (mock
    /// memory read + normalization, same errors), returning a copy
    /// of the normalized bytes and their length.
    fn stage_path(&self, path: PathRef) -> VfsResult<([u8; VFS_MAX_PATH_LEN], usize)> {
        let normalized = self.inner.memory().read_path(path)?;
        let bytes = normalized.as_bytes();
        let mut buf = [0u8; VFS_MAX_PATH_LEN];
        buf[..bytes.len()].copy_from_slice(bytes);
        Ok((buf, bytes.len()))
    }

    /// Encode `wire` (plus an optional codec-native second path)
    /// into the request staging buffer, round-trip every frame
    /// through the word stage, decode, and verify the decoded
    /// fields and path bytes are exactly what was encoded.  Any
    /// mismatch is `InvalidInput` — unreachable without a codec
    /// bug, since the request side carries no injected fault.
    fn wire_round_trip(
        &mut self,
        wire: &WireRequest<'_>,
        second_path: Option<&[u8]>,
    ) -> VfsResult<DecodedOwnedRequest> {
        let codec_len = match second_path {
            Some(second) => encode_request_two_path(&mut self.req_buf, wire, second)?,
            None => encode_request(&mut self.req_buf, wire)?,
        };
        {
            let queue = &mut self.word_queue;
            let buf = &mut self.req_buf[..codec_len];
            queue.round_trip_frames(buf)?;
        }
        let dec = decode_request(&self.req_buf[..codec_len])?;
        if dec.opcode != wire.opcode
            || dec.request_id != wire.request_id
            || dec.pid != wire.pid
            || dec.handle != wire.handle
            || dec.aux0 != wire.aux0
            || dec.aux1 != wire.aux1
            || dec.path != wire.path
            || dec.second_path != second_path
        {
            return Err(VfsError::InvalidInput);
        }
        Ok(DecodedOwnedRequest {
            opcode: dec.opcode,
            request_id: dec.request_id,
            pid: dec.pid,
            handle: dec.handle,
            aux0: dec.aux0,
            aux1: dec.aux1,
            path_len: dec.path.len(),
            second_path_len: dec.second_path.map(|p| p.len()),
        })
    }

    /// Encode the inner reply, round-trip it through the word stage,
    /// apply any injected fault, decode, and check the reply
    /// identity against the request (request_id/pid mismatches are
    /// `InvalidInput`, opcode mismatch `InvalidOpcode` — mirroring
    /// the client's reply-identity checks).  Returns the rebuilt
    /// reply header plus a copy of the decoded payload.
    fn reply_round_trip(
        &mut self,
        opcode: VfsOpcode,
        expected_rid: u64,
        expected_pid: ProcessId,
        header: &VfsReplyHeader,
        payload: &[u8],
    ) -> VfsResult<(VfsReplyHeader, [u8; WIRE_REPLY_MAX_PAYLOAD], usize)> {
        if payload.len() != expected_reply_payload_len(opcode) {
            return Err(VfsError::InvalidMessageSize);
        }
        let frame_opcode = VfsOpcode::from_raw(header.opcode).unwrap_or(opcode);
        let n = encode_reply(
            &mut self.reply_buf,
            frame_opcode,
            header.request_id,
            header.pid,
            header.result,
            header.payload_size,
            payload,
        )?;
        {
            let queue = &mut self.word_queue;
            let buf = &mut self.reply_buf[..n];
            queue.round_trip_frames(buf)?;
        }
        let effective = self.apply_reply_fault(n);
        let dec = decode_reply(&self.reply_buf[..effective])?;
        if dec.opcode != opcode {
            return Err(VfsError::InvalidOpcode);
        }
        if dec.request_id != expected_rid || dec.pid != expected_pid {
            return Err(VfsError::InvalidInput);
        }
        let rebuilt = if dec.result.is_err() {
            let err = VfsError::from_result_code(dec.result).unwrap_or(VfsError::InternalError);
            VfsReplyHeader::err(opcode, dec.request_id, dec.pid, err)
        } else {
            VfsReplyHeader::ok(opcode, dec.request_id, dec.pid, dec.payload_size)
        };
        let mut copy = [0u8; WIRE_REPLY_MAX_PAYLOAD];
        copy[..dec.payload.len()].copy_from_slice(dec.payload);
        Ok((rebuilt, copy, dec.payload.len()))
    }

    /// Apply (and consume) the pending one-shot reply fault to the
    /// encoded reply in `reply_buf[..len]`; returns the effective
    /// delivered length.
    fn apply_reply_fault(&mut self, len: usize) -> usize {
        let Some(fault) = self.next_reply_fault.take() else {
            return len;
        };
        match fault {
            WireFault::TruncateReply(n) => n.min(len),
            WireFault::CorruptReplyByte { offset, xor } => {
                if offset < len {
                    self.reply_buf[offset] ^= xor;
                }
                len
            }
            WireFault::GarbageReply => {
                for b in &mut self.reply_buf[..len] {
                    *b = 0xFF;
                }
                len
            }
            WireFault::WrongReplyRequestId => {
                let rid = get_u64(&self.reply_buf, 16).wrapping_add(1);
                put_u64(&mut self.reply_buf, 16, rid);
                len
            }
        }
    }

    /// Encode `payload` as a chunked data message, round-trip every
    /// frame through the word stage, apply any injected data fault,
    /// decode, and verify the decoded bytes are exactly `payload`
    /// (the framing checksums already guarantee this; a mismatch is
    /// `InvalidInput`).  The decoded bytes are left in
    /// `data_decoded[..len]`.  Any error means the transfer must be
    /// refused — callers return it before dispatching.
    fn data_round_trip(&mut self, payload: &[u8]) -> VfsResult<usize> {
        let n = encode_data(&mut self.data_wire, payload)?;
        {
            let queue = &mut self.word_queue;
            let buf = &mut self.data_wire[..n];
            queue.round_trip_frames(buf)?;
        }
        let effective = self.apply_data_fault(n);
        let m = decode_data(&self.data_wire[..effective], &mut self.data_decoded)?;
        if m != payload.len() || self.data_decoded[..m] != payload[..] {
            return Err(VfsError::InvalidInput);
        }
        Ok(m)
    }

    /// Apply (and consume) the pending one-shot data fault to the
    /// encoded data message in `data_wire[..len]`; returns the
    /// effective delivered length.
    fn apply_data_fault(&mut self, len: usize) -> usize {
        let Some(fault) = self.next_data_fault.take() else {
            return len;
        };
        match fault {
            WireDataFault::TruncateData(n) => n.min(len),
            WireDataFault::CorruptDataByte { offset, xor } => {
                if offset < len {
                    self.data_wire[offset] ^= xor;
                }
                len
            }
            WireDataFault::GarbageData => {
                for b in &mut self.data_wire[..len] {
                    *b = 0xFF;
                }
                len
            }
        }
    }

    /// Best-effort source bytes for a `Read` data plane: mock
    /// memory has no writable-region readback, so peek through the
    /// driver at the handle's current offset and immediately seek
    /// back by the peeked count, restoring the offset exactly.
    /// Mirrors the inner read's gates (buffer validity, handle
    /// lookup, `READ_DATA` right, readable flags); any failure
    /// returns `Ok(None)` and the caller falls through to plain
    /// dispatch, which reproduces the canonical inner error.  The
    /// only hard error is a failed offset restore after a
    /// successful peek (`InternalError`) — unreachable for a valid
    /// handle, since seeking back by a non-negative count lands at
    /// a non-negative offset.  On `Some((n, bytes))` the offset is
    /// exactly as found and `bytes[..n]` is what the following
    /// dispatch will deliver.
    fn peek_read_bytes(
        &mut self,
        req: &ReadRequest,
    ) -> VfsResult<Option<(usize, [u8; VFS_MOCK_MAX_FILE_SIZE])>> {
        let cap = (req.buf.len as usize).min(VFS_MOCK_MAX_FILE_SIZE);
        if cap == 0 {
            return Ok(Some((0, [0u8; VFS_MOCK_MAX_FILE_SIZE])));
        }
        if self
            .inner
            .memory()
            .validate_buffer_access(req.buf, true)
            .is_err()
        {
            return Ok(None);
        }
        let entry = match self.inner.server().lookup_handle(req.handle, req.header.pid) {
            Ok(e) => e,
            Err(_) => return Ok(None),
        };
        if !entry.granted_rights.contains(VfsRights::READ_DATA) || !entry.flags.can_read() {
            return Ok(None);
        }
        let mut temp = [0u8; VFS_MOCK_MAX_FILE_SIZE];
        let n = {
            let (driver, fs) =
                match self.inner.server_mut().get_driver_and_fs_mut(entry.driver_id) {
                    Ok(pair) => pair,
                    Err(_) => return Ok(None),
                };
            match driver.read(entry.driver_handle, &mut temp[..cap], fs) {
                Ok(c) if (c as usize) <= cap => c as usize,
                _ => return Ok(None),
            }
        };
        if n > 0 {
            let restore = SeekRequest {
                header: VfsMessageHeader::new(
                    VfsOpcode::Seek,
                    req.header.request_id,
                    req.header.pid,
                    SeekRequest::payload_size(),
                ),
                handle: req.handle,
                offset: -(n as i64),
                whence: SeekWhence::Cur,
                _pad: [0; 7],
            };
            let rsp = self.inner.send_seek(&restore);
            if rsp.header.result.is_err() {
                return Err(VfsError::InternalError);
            }
        }
        Ok(Some((n, temp)))
    }
}

// -- reply finishers ---------------------------------------------------------
//
// Each finisher serializes the inner reply's payload field-by-field
// (little-endian, explicit offsets; never a transmute of the typed
// struct), runs it through `reply_round_trip`, rebuilds the typed
// response, and validates it.  Error replies skip the typed
// `validate()` (several response types reject their own error shape
// there, and direct dispatch returns inner error replies untouched),
// so error identity is preserved exactly.  Any other wire-stage
// failure becomes the matching typed error reply — the trait is
// infallible, so the reply header's result code is the error channel,
// exactly as a client expects.

impl WireLoopbackTransport {
    fn finish_open(&mut self, req: &OpenRequest, rsp: &OpenResponse) -> OpenResponse {
        let payload = handle_payload(rsp.handle);
        match self.reply_round_trip(
            VfsOpcode::Open,
            req.header.request_id,
            req.header.pid,
            &rsp.header,
            &payload,
        ) {
            Ok((header, buf, _)) => {
                let out = OpenResponse {
                    header,
                    handle: VfsHandle::new(get_u64(&buf, 0)),
                };
                match out.validate() {
                    Ok(()) => out,
                    Err(_) if out.header.result.is_err() => out,
                    Err(e) => err_open(req, e),
                }
            }
            Err(e) => err_open(req, e),
        }
    }

    fn finish_close(&mut self, req: &CloseRequest, rsp: &CloseResponse) -> CloseResponse {
        match self.reply_round_trip(
            VfsOpcode::Close,
            req.header.request_id,
            req.header.pid,
            &rsp.header,
            &[],
        ) {
            Ok((header, _, _)) => {
                let out = CloseResponse { header };
                match out.validate() {
                    Ok(()) => out,
                    Err(_) if out.header.result.is_err() => out,
                    Err(e) => err_close(req, e),
                }
            }
            Err(e) => err_close(req, e),
        }
    }

    fn finish_read(&mut self, req: &ReadRequest, rsp: &ReadResponse) -> ReadResponse {
        let payload = u64_payload(rsp.bytes);
        match self.reply_round_trip(
            VfsOpcode::Read,
            req.header.request_id,
            req.header.pid,
            &rsp.header,
            &payload,
        ) {
            Ok((header, buf, _)) => {
                let out = ReadResponse {
                    header,
                    bytes: get_u64(&buf, 0),
                };
                match out.validate() {
                    Ok(()) => out,
                    Err(_) if out.header.result.is_err() => out,
                    Err(e) => err_read(req, e),
                }
            }
            Err(e) => err_read(req, e),
        }
    }

    fn finish_write(&mut self, req: &WriteRequest, rsp: &WriteResponse) -> WriteResponse {
        let payload = u64_payload(rsp.bytes);
        match self.reply_round_trip(
            VfsOpcode::Write,
            req.header.request_id,
            req.header.pid,
            &rsp.header,
            &payload,
        ) {
            Ok((header, buf, _)) => {
                let out = WriteResponse {
                    header,
                    bytes: get_u64(&buf, 0),
                };
                match out.validate() {
                    Ok(()) => out,
                    Err(_) if out.header.result.is_err() => out,
                    Err(e) => err_write(req, e),
                }
            }
            Err(e) => err_write(req, e),
        }
    }

    fn finish_seek(&mut self, req: &SeekRequest, rsp: &SeekResponse) -> SeekResponse {
        let payload = u64_payload(rsp.offset as u64);
        match self.reply_round_trip(
            VfsOpcode::Seek,
            req.header.request_id,
            req.header.pid,
            &rsp.header,
            &payload,
        ) {
            Ok((header, buf, _)) => {
                let out = SeekResponse {
                    header,
                    offset: get_u64(&buf, 0) as i64,
                };
                match out.validate() {
                    Ok(()) => out,
                    Err(_) if out.header.result.is_err() => out,
                    Err(e) => err_seek(req, e),
                }
            }
            Err(e) => err_seek(req, e),
        }
    }

    fn finish_stat(&mut self, req: &StatRequest, rsp: &StatResponse) -> StatResponse {
        let payload = stat_payload(rsp);
        match self.reply_round_trip(
            VfsOpcode::Stat,
            req.header.request_id,
            req.header.pid,
            &rsp.header,
            &payload,
        ) {
            Ok((header, buf, _)) => {
                let out = StatResponse {
                    header,
                    stat: FileStat {
                        file_type: FileType::from_raw(buf[0]),
                        _pad: [0; 7],
                        size: get_u64(&buf, 8),
                        mode: FileMode::from_raw(get_u16(&buf, 16)),
                        link_count: get_u32(&buf, 20),
                        reserved: get_u32(&buf, 24),
                    },
                };
                match out.validate() {
                    Ok(()) => out,
                    Err(_) if out.header.result.is_err() => out,
                    Err(e) => err_stat(req, e),
                }
            }
            Err(e) => err_stat(req, e),
        }
    }

    fn finish_readdir(&mut self, req: &ReadDirRequest, rsp: &ReadDirResponse) -> ReadDirResponse {
        let payload = readdir_payload(rsp);
        match self.reply_round_trip(
            VfsOpcode::ReadDir,
            req.header.request_id,
            req.header.pid,
            &rsp.header,
            &payload,
        ) {
            Ok((header, buf, _)) => {
                let mut name = [0u8; crate::ipc::VFS_DIRENT_NAME_MAX];
                name.copy_from_slice(&buf[16..80]);
                let out = ReadDirResponse {
                    header,
                    entry: VfsDirEntry {
                        file_type: FileType::from_raw(buf[0]),
                        name_len: get_u16(&buf, 2),
                        reserved: get_u16(&buf, 4),
                        size: get_u64(&buf, 8),
                        name,
                    },
                    has_entry: buf[80],
                    end_of_dir: buf[81],
                    reserved: get_u16(&buf, 82),
                };
                match out.validate() {
                    Ok(()) => out,
                    Err(_) if out.header.result.is_err() => out,
                    Err(e) => err_readdir(req, e),
                }
            }
            Err(e) => err_readdir(req, e),
        }
    }

    fn finish_create(&mut self, req: &CreateRequest, rsp: &CreateResponse) -> CreateResponse {
        let payload = handle_payload(rsp.handle);
        match self.reply_round_trip(
            VfsOpcode::Create,
            req.header.request_id,
            req.header.pid,
            &rsp.header,
            &payload,
        ) {
            Ok((header, buf, _)) => {
                let out = CreateResponse {
                    header,
                    handle: VfsHandle::new(get_u64(&buf, 0)),
                };
                match out.validate() {
                    Ok(()) => out,
                    Err(_) if out.header.result.is_err() => out,
                    Err(e) => err_create(req, e),
                }
            }
            Err(e) => err_create(req, e),
        }
    }

    fn finish_mkdir(&mut self, req: &MkdirRequest, rsp: &MkdirResponse) -> MkdirResponse {
        match self.reply_round_trip(
            VfsOpcode::Mkdir,
            req.header.request_id,
            req.header.pid,
            &rsp.header,
            &[],
        ) {
            Ok((header, _, _)) => {
                let out = MkdirResponse { header };
                match out.validate() {
                    Ok(()) => out,
                    Err(_) if out.header.result.is_err() => out,
                    Err(e) => err_mkdir(req, e),
                }
            }
            Err(e) => err_mkdir(req, e),
        }
    }

    fn finish_unlink(&mut self, req: &UnlinkRequest, rsp: &UnlinkResponse) -> UnlinkResponse {
        match self.reply_round_trip(
            VfsOpcode::Unlink,
            req.header.request_id,
            req.header.pid,
            &rsp.header,
            &[],
        ) {
            Ok((header, _, _)) => {
                let out = UnlinkResponse { header };
                match out.validate() {
                    Ok(()) => out,
                    Err(_) if out.header.result.is_err() => out,
                    Err(e) => err_unlink(req, e),
                }
            }
            Err(e) => err_unlink(req, e),
        }
    }

    fn finish_rmdir(&mut self, req: &RmdirRequest, rsp: &RmdirResponse) -> RmdirResponse {
        match self.reply_round_trip(
            VfsOpcode::Rmdir,
            req.header.request_id,
            req.header.pid,
            &rsp.header,
            &[],
        ) {
            Ok((header, _, _)) => {
                let out = RmdirResponse { header };
                match out.validate() {
                    Ok(()) => out,
                    Err(_) if out.header.result.is_err() => out,
                    Err(e) => err_rmdir(req, e),
                }
            }
            Err(e) => err_rmdir(req, e),
        }
    }

    fn finish_rename(&mut self, req: &RenameRequest, rsp: &RenameResponse) -> RenameResponse {
        match self.reply_round_trip(
            VfsOpcode::Rename,
            req.header.request_id,
            req.header.pid,
            &rsp.header,
            &[],
        ) {
            Ok((header, _, _)) => {
                let out = RenameResponse { header };
                match out.validate() {
                    Ok(()) => out,
                    Err(_) if out.header.result.is_err() => out,
                    Err(e) => err_rename(req, e),
                }
            }
            Err(e) => err_rename(req, e),
        }
    }

    fn finish_offer(&mut self, req: &OfferHandleRequest, rsp: &OfferHandleResponse) -> OfferHandleResponse {
        let payload = u64_payload(rsp.delivery_id);
        match self.reply_round_trip(
            VfsOpcode::OfferHandle,
            req.header.request_id,
            req.header.pid,
            &rsp.header,
            &payload,
        ) {
            Ok((header, buf, _)) => {
                let out = OfferHandleResponse {
                    header,
                    delivery_id: get_u64(&buf, 0),
                };
                match out.validate() {
                    Ok(()) => out,
                    Err(_) if out.header.result.is_err() => out,
                    Err(e) => err_offer(req, e),
                }
            }
            Err(e) => err_offer(req, e),
        }
    }

    fn finish_claim(&mut self, req: &ClaimHandleRequest, rsp: &ClaimHandleResponse) -> ClaimHandleResponse {
        let payload = claim_payload(rsp);
        match self.reply_round_trip(
            VfsOpcode::ClaimHandle,
            req.header.request_id,
            req.header.pid,
            &rsp.header,
            &payload,
        ) {
            Ok((header, buf, _)) => {
                let mut reserved = [0u8; 6];
                reserved.copy_from_slice(&buf[18..24]);
                let out = ClaimHandleResponse {
                    header,
                    handle: VfsHandle::new(get_u64(&buf, 0)),
                    flags: get_u32(&buf, 8),
                    granted_rights: get_u32(&buf, 12),
                    mode: get_u16(&buf, 16),
                    reserved,
                };
                match out.validate() {
                    Ok(()) => out,
                    Err(_) if out.header.result.is_err() => out,
                    Err(e) => err_claim(req, e),
                }
            }
            Err(e) => err_claim(req, e),
        }
    }

    fn finish_cancel(&mut self, req: &CancelHandleRequest, rsp: &CancelHandleResponse) -> CancelHandleResponse {
        match self.reply_round_trip(
            VfsOpcode::CancelHandle,
            req.header.request_id,
            req.header.pid,
            &rsp.header,
            &[],
        ) {
            Ok((header, _, _)) => {
                let out = CancelHandleResponse { header };
                match out.validate() {
                    Ok(()) => out,
                    Err(_) if out.header.result.is_err() => out,
                    Err(e) => err_cancel(req, e),
                }
            }
            Err(e) => err_cancel(req, e),
        }
    }

    fn finish_observe(
        &mut self,
        req: &ObserveHandleMoveRequest,
        rsp: &ObserveHandleMoveResponse,
    ) -> ObserveHandleMoveResponse {
        let payload = observe_payload(rsp);
        match self.reply_round_trip(
            VfsOpcode::ObserveHandleMove,
            req.header.request_id,
            req.header.pid,
            &rsp.header,
            &payload,
        ) {
            Ok((header, buf, _)) => {
                let out = ObserveHandleMoveResponse {
                    header,
                    delivery_id: get_u64(&buf, 0),
                    source_handle: get_u64(&buf, 8),
                    status: get_u16(&buf, 16),
                    reserved0: get_u16(&buf, 18),
                    reserved1: get_u32(&buf, 20),
                };
                match out.validate() {
                    Ok(()) => out,
                    Err(_) if out.header.result.is_err() => out,
                    Err(e) => err_observe(req, e),
                }
            }
            Err(e) => err_observe(req, e),
        }
    }

    fn finish_ack_move(
        &mut self,
        req: &AcknowledgeHandleMoveRequest,
        rsp: &AcknowledgeHandleMoveResponse,
    ) -> AcknowledgeHandleMoveResponse {
        match self.reply_round_trip(
            VfsOpcode::AcknowledgeHandleMove,
            req.header.request_id,
            req.header.pid,
            &rsp.header,
            &[],
        ) {
            Ok((header, _, _)) => {
                let out = AcknowledgeHandleMoveResponse { header };
                match out.validate() {
                    Ok(()) => out,
                    Err(_) if out.header.result.is_err() => out,
                    Err(e) => err_ack_move(req, e),
                }
            }
            Err(e) => err_ack_move(req, e),
        }
    }

    fn finish_ack_claim(
        &mut self,
        req: &AcknowledgeHandleClaimRequest,
        rsp: &AcknowledgeHandleClaimResponse,
    ) -> AcknowledgeHandleClaimResponse {
        match self.reply_round_trip(
            VfsOpcode::AcknowledgeHandleClaim,
            req.header.request_id,
            req.header.pid,
            &rsp.header,
            &[],
        ) {
            Ok((header, _, _)) => {
                let out = AcknowledgeHandleClaimResponse { header };
                match out.validate() {
                    Ok(()) => out,
                    Err(_) if out.header.result.is_err() => out,
                    Err(e) => err_ack_claim(req, e),
                }
            }
            Err(e) => err_ack_claim(req, e),
        }
    }
}

// -- VfsTransport -------------------------------------------------------------

/// Scalar identity of a decoded wire request: the fields every
/// typed reconstruction consumes.  Both decode sources (the loopback
/// owned copy and a borrowed `DecodedWireRequest`) reduce to this,
/// so the `recon_*_typed` helpers below are the one aux mapping
/// shared by the loopback send path and `serve_wire_request`.
#[derive(Debug, Clone, Copy)]
struct WireScalars {
    request_id: u64,
    pid: ProcessId,
    handle: VfsHandle,
    aux0: u64,
    aux1: u64,
}

fn scalars_from_owned(dec: &DecodedOwnedRequest) -> WireScalars {
    WireScalars {
        request_id: dec.request_id,
        pid: dec.pid,
        handle: dec.handle,
        aux0: dec.aux0,
        aux1: dec.aux1,
    }
}

fn scalars_from_decoded(dec: &DecodedWireRequest<'_>) -> WireScalars {
    WireScalars {
        request_id: dec.request_id,
        pid: dec.pid,
        handle: dec.handle,
        aux0: dec.aux0,
        aux1: dec.aux1,
    }
}

fn recon_header_scalars(
    s: &WireScalars,
    opcode: VfsOpcode,
    payload_size: u32,
) -> VfsMessageHeader {
    VfsMessageHeader::new(opcode, s.request_id, s.pid, payload_size)
}

/// Rebuild `OpenFlags` from its wire `u32`.  `OpenFlags::from` masks
/// to `0x03FF`, which drops `DIRECTORY` (0x0400), so decode by
/// explicit known-bit accumulation instead (mirroring the client's
/// reply-side flag decoding); unknown bits are `InvalidFlags`.
fn open_flags_from_wire(raw: u32) -> VfsResult<OpenFlags> {
    const KNOWN: [OpenFlags; 11] = [
        OpenFlags::READ,
        OpenFlags::WRITE,
        OpenFlags::CREATE,
        OpenFlags::EXCL,
        OpenFlags::TRUNC,
        OpenFlags::APPEND,
        OpenFlags::SYNC,
        OpenFlags::DIRECT,
        OpenFlags::NONBLOCK,
        OpenFlags::CLOEXEC,
        OpenFlags::DIRECTORY,
    ];
    let mut known_bits = 0u32;
    for f in KNOWN {
        known_bits |= f.raw();
    }
    if raw & !known_bits != 0 {
        return Err(VfsError::InvalidFlags);
    }
    let mut flags = OpenFlags::empty();
    for f in KNOWN {
        if raw & f.raw() != 0 {
            flags = flags | f;
        }
    }
    Ok(flags)
}

// -- shared typed reconstruction -------------------------------------------
//
// One aux-to-typed mapping for every opcode, consumed by both the
// loopback send path (original mock tokens) and `serve_wire_request`
// (dummy tokens; path bytes travel beside the request).  Fallible
// only where the wire scalars can be malformed: unknown open flag
// bits, and non-zero unlink/rmdir/rename flags (the loopback gates
// those to zero before the wire, so only a hostile frame reaches
// the error there).

fn recon_open_typed(s: &WireScalars, path: PathRef) -> VfsResult<OpenRequest> {
    // Flag scalars are checked at full u64 width: a hostile frame
    // carrying bits above bit 32 must be refused, not truncated
    // into a valid low-width flag word.
    if s.aux0 > u64::from(u32::MAX) {
        return Err(VfsError::InvalidFlags);
    }
    Ok(OpenRequest {
        header: recon_header_scalars(s, VfsOpcode::Open, OpenRequest::payload_size()),
        path,
        flags: open_flags_from_wire(s.aux0 as u32)?,
        mode: FileMode::from_raw(s.aux1 as u16),
        _pad: [0; 2],
    })
}

fn recon_close_typed(s: &WireScalars) -> VfsResult<CloseRequest> {
    Ok(CloseRequest {
        header: recon_header_scalars(s, VfsOpcode::Close, CloseRequest::payload_size()),
        handle: s.handle,
    })
}

fn recon_read_typed(s: &WireScalars, buf_ptr: u64) -> VfsResult<ReadRequest> {
    Ok(ReadRequest {
        header: recon_header_scalars(s, VfsOpcode::Read, ReadRequest::payload_size()),
        handle: s.handle,
        buf: BufferRef {
            ptr: buf_ptr,
            len: s.aux0 as u32,
            flags: 0,
        },
    })
}

fn recon_write_typed(s: &WireScalars, buf_ptr: u64) -> VfsResult<WriteRequest> {
    Ok(WriteRequest {
        header: recon_header_scalars(s, VfsOpcode::Write, WriteRequest::payload_size()),
        handle: s.handle,
        buf: BufferRef {
            ptr: buf_ptr,
            len: s.aux0 as u32,
            flags: 0,
        },
    })
}

fn recon_seek_typed(s: &WireScalars) -> VfsResult<SeekRequest> {
    Ok(SeekRequest {
        header: recon_header_scalars(s, VfsOpcode::Seek, SeekRequest::payload_size()),
        handle: s.handle,
        offset: s.aux0 as i64,
        whence: SeekWhence::from_raw(s.aux1 as i32).unwrap_or(SeekWhence::Set),
        _pad: [0; 7],
    })
}

fn recon_stat_typed(s: &WireScalars) -> VfsResult<StatRequest> {
    Ok(StatRequest {
        header: recon_header_scalars(s, VfsOpcode::Stat, StatRequest::payload_size()),
        handle: s.handle,
    })
}

fn recon_readdir_typed(s: &WireScalars) -> VfsResult<ReadDirRequest> {
    Ok(ReadDirRequest {
        header: recon_header_scalars(s, VfsOpcode::ReadDir, ReadDirRequest::payload_size()),
        handle: s.handle,
    })
}

fn recon_create_typed(s: &WireScalars, path: PathRef) -> VfsResult<CreateRequest> {
    if s.aux0 > u64::from(u32::MAX) {
        return Err(VfsError::InvalidFlags);
    }
    Ok(CreateRequest {
        header: recon_header_scalars(s, VfsOpcode::Create, CreateRequest::payload_size()),
        path,
        flags: open_flags_from_wire(s.aux0 as u32)?,
        mode: FileMode::from_raw(s.aux1 as u16),
        reserved: 0,
    })
}

fn recon_mkdir_typed(s: &WireScalars, path: PathRef) -> VfsResult<MkdirRequest> {
    Ok(MkdirRequest {
        header: recon_header_scalars(s, VfsOpcode::Mkdir, MkdirRequest::payload_size()),
        path,
        mode: FileMode::from_raw(s.aux1 as u16),
        reserved: 0,
        _pad: [0; 4],
    })
}

fn recon_unlink_typed(s: &WireScalars, path: PathRef) -> VfsResult<UnlinkRequest> {
    if s.aux0 != 0 {
        return Err(VfsError::InvalidFlags);
    }
    let flags = s.aux0 as u32;
    Ok(UnlinkRequest {
        header: recon_header_scalars(s, VfsOpcode::Unlink, UnlinkRequest::payload_size()),
        path,
        flags,
        _pad: [0; 4],
    })
}

fn recon_rmdir_typed(s: &WireScalars, path: PathRef) -> VfsResult<RmdirRequest> {
    if s.aux0 != 0 {
        return Err(VfsError::InvalidFlags);
    }
    let flags = s.aux0 as u32;
    Ok(RmdirRequest {
        header: recon_header_scalars(s, VfsOpcode::Rmdir, RmdirRequest::payload_size()),
        path,
        flags,
        _pad: [0; 4],
    })
}

fn recon_rename_typed(
    s: &WireScalars,
    old_path: PathRef,
    new_path: PathRef,
) -> VfsResult<RenameRequest> {
    if s.aux0 != 0 {
        return Err(VfsError::InvalidFlags);
    }
    let flags = s.aux0 as u32;
    Ok(RenameRequest {
        header: recon_header_scalars(s, VfsOpcode::Rename, RenameRequest::payload_size()),
        old_path,
        new_path,
        flags,
        _pad: [0; 4],
    })
}

fn recon_offer_typed(s: &WireScalars) -> VfsResult<OfferHandleRequest> {
    // aux packing: handle=source_handle, aux0=target_pid,
    // aux1=requested_rights (low u32) | delivery_mode << 32.
    Ok(OfferHandleRequest {
        header: recon_header_scalars(
            s,
            VfsOpcode::OfferHandle,
            OfferHandleRequest::payload_size(),
        ),
        source_handle: s.handle,
        target_pid: ProcessId::new(s.aux0),
        requested_rights: s.aux1 as u32,
        delivery_mode: (s.aux1 >> 32) as u16,
        reserved: 0,
    })
}

fn recon_claim_typed(s: &WireScalars) -> VfsResult<ClaimHandleRequest> {
    Ok(ClaimHandleRequest {
        header: recon_header_scalars(
            s,
            VfsOpcode::ClaimHandle,
            ClaimHandleRequest::payload_size(),
        ),
        delivery_id: s.aux0,
    })
}

fn recon_cancel_typed(s: &WireScalars) -> VfsResult<CancelHandleRequest> {
    Ok(CancelHandleRequest {
        header: recon_header_scalars(
            s,
            VfsOpcode::CancelHandle,
            CancelHandleRequest::payload_size(),
        ),
        delivery_id: s.aux0,
    })
}

fn recon_observe_typed(s: &WireScalars) -> VfsResult<ObserveHandleMoveRequest> {
    Ok(ObserveHandleMoveRequest {
        header: recon_header_scalars(
            s,
            VfsOpcode::ObserveHandleMove,
            ObserveHandleMoveRequest::payload_size(),
        ),
        delivery_id: s.aux0,
        source_handle: s.aux1,
    })
}

fn recon_ack_move_typed(s: &WireScalars) -> VfsResult<AcknowledgeHandleMoveRequest> {
    Ok(AcknowledgeHandleMoveRequest {
        header: recon_header_scalars(
            s,
            VfsOpcode::AcknowledgeHandleMove,
            AcknowledgeHandleMoveRequest::payload_size(),
        ),
        delivery_id: s.aux0,
        source_handle: s.handle.raw(),
        status: s.aux1 as u16,
        reserved0: 0,
        reserved1: 0,
    })
}

fn recon_ack_claim_typed(s: &WireScalars) -> VfsResult<AcknowledgeHandleClaimRequest> {
    Ok(AcknowledgeHandleClaimRequest {
        header: recon_header_scalars(
            s,
            VfsOpcode::AcknowledgeHandleClaim,
            AcknowledgeHandleClaimRequest::payload_size(),
        ),
        delivery_id: s.aux0,
        target_handle: s.handle.raw(),
    })
}

impl VfsTransport for WireLoopbackTransport {
    fn send_open(&mut self, req: &OpenRequest) -> OpenResponse {
        if let Err(e) = header_gate(&req.header, VfsOpcode::Open, OpenRequest::payload_size()) {
            return err_open(req, e);
        }
        let (stage, n) = match self.stage_path(req.path) {
            Ok(v) => v,
            Err(e) => return err_open(req, e),
        };
        let wire = WireRequest {
            opcode: VfsOpcode::Open,
            request_id: req.header.request_id,
            pid: req.header.pid,
            handle: VfsHandle::INVALID,
            aux0: u64::from(req.flags.raw()),
            aux1: u64::from(req.mode.raw()),
            path: &stage[..n],
        };
        let dec = match self.wire_round_trip(&wire, None) {
            Ok(d) => d,
            Err(e) => return err_open(req, e),
        };
        let recon = match recon_open_typed(&scalars_from_owned(&dec), req.path) {
            Ok(r) => r,
            Err(e) => return err_open(req, e),
        };
        let rsp = self.inner.send_open(&recon);
        self.finish_open(req, &rsp)
    }

    fn send_close(&mut self, req: &CloseRequest) -> CloseResponse {
        if let Err(e) = header_gate(&req.header, VfsOpcode::Close, CloseRequest::payload_size()) {
            return err_close(req, e);
        }
        let wire = WireRequest {
            opcode: VfsOpcode::Close,
            request_id: req.header.request_id,
            pid: req.header.pid,
            handle: req.handle,
            aux0: 0,
            aux1: 0,
            path: &[],
        };
        let dec = match self.wire_round_trip(&wire, None) {
            Ok(d) => d,
            Err(e) => return err_close(req, e),
        };
        let recon = match recon_close_typed(&scalars_from_owned(&dec)) {
            Ok(r) => r,
            Err(e) => return err_close(req, e),
        };
        let rsp = self.inner.send_close(&recon);
        self.finish_close(req, &rsp)
    }

    fn send_read(&mut self, req: &ReadRequest) -> ReadResponse {
        if let Err(e) = header_gate(&req.header, VfsOpcode::Read, ReadRequest::payload_size()) {
            return err_read(req, e);
        }
        if req.buf.flags != 0 {
            return err_read(req, VfsError::InvalidReservedField);
        }
        let wire = WireRequest {
            opcode: VfsOpcode::Read,
            request_id: req.header.request_id,
            pid: req.header.pid,
            handle: req.handle,
            aux0: u64::from(req.buf.len),
            aux1: 0,
            path: &[],
        };
        let dec = match self.wire_round_trip(&wire, None) {
            Ok(d) => d,
            Err(e) => return err_read(req, e),
        };
        // Data plane (reply direction): source the bytes by peek
        // (see `peek_read_bytes`), round-trip them through the
        // chunked trailer, and refuse on any decode failure —
        // nothing is dispatched and the offset is untouched.  Peek
        // failures fall through to plain dispatch below, which
        // reproduces the canonical inner error reply.
        match self.peek_read_bytes(req) {
            Ok(Some((n, temp))) => {
                if let Err(e) = self.data_round_trip(&temp[..n]) {
                    return err_read(req, e);
                }
            }
            Ok(None) => {}
            Err(e) => return err_read(req, e),
        }
        let recon = match recon_read_typed(&scalars_from_owned(&dec), req.buf.ptr) {
            Ok(r) => r,
            Err(e) => return err_read(req, e),
        };
        let rsp = self.inner.send_read(&recon);
        self.finish_read(req, &rsp)
    }

    fn send_write(&mut self, req: &WriteRequest) -> WriteResponse {
        if let Err(e) = header_gate(&req.header, VfsOpcode::Write, WriteRequest::payload_size()) {
            return err_write(req, e);
        }
        if req.buf.flags != 0 {
            return err_write(req, VfsError::InvalidReservedField);
        }
        // Data plane (request direction): snapshot the source bytes
        // behind the same gates the inner transport applies first
        // (buffer validity, then the region read), so invalid-buffer
        // identity is preserved for genuinely uncontained buffers.
        // A well-formed buffer that exceeds the production
        // data-plane cap (`WIRE_DATA_MAX_LEN`, 4096) — stageable in
        // tests, where mock-region storage exceeds the cap — is
        // refused here at staging with `FileTooLarge`: nothing is
        // dispatched, the file and offset are untouched, and bytes
        // are never silently truncated to fit the staging buffer.
        // (In production, region validation already refuses such a
        // buffer as `InvalidBuffer` because no region exceeds the
        // cap; this branch is the same bound stated in data-plane
        // terms.)  Codec-level framing refusals (`encode_data` /
        // `decode_data`) keep `InvalidMessageSize`; only this
        // staging refusal is `FileTooLarge`.
        let len = req.buf.len as usize;
        let mut snap = alloc::boxed::Box::new([0u8; WIRE_DATA_MAX_LEN]);
        if len > 0 {
            if let Err(e) = self.inner.memory().validate_buffer_access(req.buf, false) {
                return err_write(req, e);
            }
            if len > WIRE_DATA_MAX_LEN {
                return err_write(req, VfsError::FileTooLarge);
            }
            if let Err(e) = self
                .inner
                .memory()
                .read_bytes(req.buf.ptr, req.buf.len, &mut snap[..len])
            {
                return err_write(req, e);
            }
        }
        let wire = WireRequest {
            opcode: VfsOpcode::Write,
            request_id: req.header.request_id,
            pid: req.header.pid,
            handle: req.handle,
            aux0: u64::from(req.buf.len),
            aux1: 0,
            path: &[],
        };
        let dec = match self.wire_round_trip(&wire, None) {
            Ok(d) => d,
            Err(e) => return err_write(req, e),
        };
        // Round-trip the payload through the chunked trailer and
        // refuse on any decode failure: nothing is dispatched and
        // the file is untouched.  On success the decoded bytes are
        // proven byte-identical to the snapshot (checksums plus
        // equality in `data_round_trip`), so the inner dispatch
        // reading the source region consumes exactly what crossed
        // the wire — the source region is read-only, so there is
        // no separate server-side copy to install the bytes into.
        if let Err(e) = self.data_round_trip(&snap[..len]) {
            return err_write(req, e);
        }
        let recon = match recon_write_typed(&scalars_from_owned(&dec), req.buf.ptr) {
            Ok(r) => r,
            Err(e) => return err_write(req, e),
        };
        let rsp = self.inner.send_write(&recon);
        self.finish_write(req, &rsp)
    }

    fn send_seek(&mut self, req: &SeekRequest) -> SeekResponse {
        if let Err(e) = header_gate(&req.header, VfsOpcode::Seek, SeekRequest::payload_size()) {
            return err_seek(req, e);
        }
        let wire = WireRequest {
            opcode: VfsOpcode::Seek,
            request_id: req.header.request_id,
            pid: req.header.pid,
            handle: req.handle,
            aux0: req.offset as u64,
            aux1: req.whence.raw() as u64,
            path: &[],
        };
        let dec = match self.wire_round_trip(&wire, None) {
            Ok(d) => d,
            Err(e) => return err_seek(req, e),
        };
        let recon = match recon_seek_typed(&scalars_from_owned(&dec)) {
            Ok(r) => r,
            Err(e) => return err_seek(req, e),
        };
        let rsp = self.inner.send_seek(&recon);
        self.finish_seek(req, &rsp)
    }

    fn send_stat(&mut self, req: &StatRequest) -> StatResponse {
        if let Err(e) = header_gate(&req.header, VfsOpcode::Stat, StatRequest::payload_size()) {
            return err_stat(req, e);
        }
        let wire = WireRequest {
            opcode: VfsOpcode::Stat,
            request_id: req.header.request_id,
            pid: req.header.pid,
            handle: req.handle,
            aux0: 0,
            aux1: 0,
            path: &[],
        };
        let dec = match self.wire_round_trip(&wire, None) {
            Ok(d) => d,
            Err(e) => return err_stat(req, e),
        };
        let recon = match recon_stat_typed(&scalars_from_owned(&dec)) {
            Ok(r) => r,
            Err(e) => return err_stat(req, e),
        };
        let rsp = self.inner.send_stat(&recon);
        self.finish_stat(req, &rsp)
    }

    fn send_readdir(&mut self, req: &ReadDirRequest) -> ReadDirResponse {
        if let Err(e) = header_gate(&req.header, VfsOpcode::ReadDir, ReadDirRequest::payload_size()) {
            return err_readdir(req, e);
        }
        let wire = WireRequest {
            opcode: VfsOpcode::ReadDir,
            request_id: req.header.request_id,
            pid: req.header.pid,
            handle: req.handle,
            aux0: 0,
            aux1: 0,
            path: &[],
        };
        let dec = match self.wire_round_trip(&wire, None) {
            Ok(d) => d,
            Err(e) => return err_readdir(req, e),
        };
        let recon = match recon_readdir_typed(&scalars_from_owned(&dec)) {
            Ok(r) => r,
            Err(e) => return err_readdir(req, e),
        };
        let rsp = self.inner.send_readdir(&recon);
        self.finish_readdir(req, &rsp)
    }

    fn send_create(&mut self, req: &CreateRequest) -> CreateResponse {
        if let Err(e) = header_gate(&req.header, VfsOpcode::Create, CreateRequest::payload_size()) {
            return err_create(req, e);
        }
        if req.reserved != 0 {
            return err_create(req, VfsError::InvalidReservedField);
        }
        let (stage, n) = match self.stage_path(req.path) {
            Ok(v) => v,
            Err(e) => return err_create(req, e),
        };
        let wire = WireRequest {
            opcode: VfsOpcode::Create,
            request_id: req.header.request_id,
            pid: req.header.pid,
            handle: VfsHandle::INVALID,
            aux0: u64::from(req.flags.raw()),
            aux1: u64::from(req.mode.raw()),
            path: &stage[..n],
        };
        let dec = match self.wire_round_trip(&wire, None) {
            Ok(d) => d,
            Err(e) => return err_create(req, e),
        };
        let recon = match recon_create_typed(&scalars_from_owned(&dec), req.path) {
            Ok(r) => r,
            Err(e) => return err_create(req, e),
        };
        let rsp = self.inner.send_create(&recon);
        self.finish_create(req, &rsp)
    }

    fn send_mkdir(&mut self, req: &MkdirRequest) -> MkdirResponse {
        if let Err(e) = header_gate(&req.header, VfsOpcode::Mkdir, MkdirRequest::payload_size()) {
            return err_mkdir(req, e);
        }
        if req.reserved != 0 {
            return err_mkdir(req, VfsError::InvalidReservedField);
        }
        let (stage, n) = match self.stage_path(req.path) {
            Ok(v) => v,
            Err(e) => return err_mkdir(req, e),
        };
        let wire = WireRequest {
            opcode: VfsOpcode::Mkdir,
            request_id: req.header.request_id,
            pid: req.header.pid,
            handle: VfsHandle::INVALID,
            aux0: 0,
            aux1: u64::from(req.mode.raw()),
            path: &stage[..n],
        };
        let dec = match self.wire_round_trip(&wire, None) {
            Ok(d) => d,
            Err(e) => return err_mkdir(req, e),
        };
        let recon = match recon_mkdir_typed(&scalars_from_owned(&dec), req.path) {
            Ok(r) => r,
            Err(e) => return err_mkdir(req, e),
        };
        let rsp = self.inner.send_mkdir(&recon);
        self.finish_mkdir(req, &rsp)
    }

    fn send_unlink(&mut self, req: &UnlinkRequest) -> UnlinkResponse {
        if let Err(e) = header_gate(&req.header, VfsOpcode::Unlink, UnlinkRequest::payload_size()) {
            return err_unlink(req, e);
        }
        if req.flags != 0 {
            return err_unlink(req, VfsError::InvalidFlags);
        }
        let (stage, n) = match self.stage_path(req.path) {
            Ok(v) => v,
            Err(e) => return err_unlink(req, e),
        };
        let wire = WireRequest {
            opcode: VfsOpcode::Unlink,
            request_id: req.header.request_id,
            pid: req.header.pid,
            handle: VfsHandle::INVALID,
            aux0: u64::from(req.flags),
            aux1: 0,
            path: &stage[..n],
        };
        let dec = match self.wire_round_trip(&wire, None) {
            Ok(d) => d,
            Err(e) => return err_unlink(req, e),
        };
        let recon = match recon_unlink_typed(&scalars_from_owned(&dec), req.path) {
            Ok(r) => r,
            Err(e) => return err_unlink(req, e),
        };
        let rsp = self.inner.send_unlink(&recon);
        self.finish_unlink(req, &rsp)
    }

    fn send_rmdir(&mut self, req: &RmdirRequest) -> RmdirResponse {
        if let Err(e) = header_gate(&req.header, VfsOpcode::Rmdir, RmdirRequest::payload_size()) {
            return err_rmdir(req, e);
        }
        if req.flags != 0 {
            return err_rmdir(req, VfsError::InvalidFlags);
        }
        let (stage, n) = match self.stage_path(req.path) {
            Ok(v) => v,
            Err(e) => return err_rmdir(req, e),
        };
        let wire = WireRequest {
            opcode: VfsOpcode::Rmdir,
            request_id: req.header.request_id,
            pid: req.header.pid,
            handle: VfsHandle::INVALID,
            aux0: u64::from(req.flags),
            aux1: 0,
            path: &stage[..n],
        };
        let dec = match self.wire_round_trip(&wire, None) {
            Ok(d) => d,
            Err(e) => return err_rmdir(req, e),
        };
        let recon = match recon_rmdir_typed(&scalars_from_owned(&dec), req.path) {
            Ok(r) => r,
            Err(e) => return err_rmdir(req, e),
        };
        let rsp = self.inner.send_rmdir(&recon);
        self.finish_rmdir(req, &rsp)
    }

    fn send_rename(&mut self, req: &RenameRequest) -> RenameResponse {
        if let Err(e) = header_gate(&req.header, VfsOpcode::Rename, RenameRequest::payload_size()) {
            return err_rename(req, e);
        }
        if req.flags != 0 {
            return err_rename(req, VfsError::InvalidFlags);
        }
        let (old_stage, old_n) = match self.stage_path(req.old_path) {
            Ok(v) => v,
            Err(e) => return err_rename(req, e),
        };
        let (new_stage, new_n) = match self.stage_path(req.new_path) {
            Ok(v) => v,
            Err(e) => return err_rename(req, e),
        };
        let wire = WireRequest {
            opcode: VfsOpcode::Rename,
            request_id: req.header.request_id,
            pid: req.header.pid,
            handle: VfsHandle::INVALID,
            aux0: u64::from(req.flags),
            aux1: 0,
            path: &old_stage[..old_n],
        };
        let dec = match self.wire_round_trip(&wire, Some(&new_stage[..new_n])) {
            Ok(d) => d,
            Err(e) => return err_rename(req, e),
        };
        let recon = match recon_rename_typed(
            &scalars_from_owned(&dec),
            req.old_path,
            req.new_path,
        ) {
            Ok(r) => r,
            Err(e) => return err_rename(req, e),
        };
        let rsp = self.inner.send_rename(&recon);
        self.finish_rename(req, &rsp)
    }

    fn send_offer_handle(&mut self, req: &OfferHandleRequest) -> OfferHandleResponse {
        if let Err(e) = header_gate(
            &req.header,
            VfsOpcode::OfferHandle,
            OfferHandleRequest::payload_size(),
        ) {
            return err_offer(req, e);
        }
        if req.reserved != 0 {
            return err_offer(req, VfsError::InvalidReservedField);
        }
        // aux packing: handle=source_handle, aux0=target_pid,
        // aux1=requested_rights (low u32) | delivery_mode << 32.
        let wire = WireRequest {
            opcode: VfsOpcode::OfferHandle,
            request_id: req.header.request_id,
            pid: req.header.pid,
            handle: req.source_handle,
            aux0: req.target_pid.raw(),
            aux1: u64::from(req.requested_rights) | (u64::from(req.delivery_mode) << 32),
            path: &[],
        };
        let dec = match self.wire_round_trip(&wire, None) {
            Ok(d) => d,
            Err(e) => return err_offer(req, e),
        };
        let recon = match recon_offer_typed(&scalars_from_owned(&dec)) {
            Ok(r) => r,
            Err(e) => return err_offer(req, e),
        };
        let rsp = self.inner.send_offer_handle(&recon);
        self.finish_offer(req, &rsp)
    }

    fn send_claim_handle(&mut self, req: &ClaimHandleRequest) -> ClaimHandleResponse {
        if let Err(e) = header_gate(
            &req.header,
            VfsOpcode::ClaimHandle,
            ClaimHandleRequest::payload_size(),
        ) {
            return err_claim(req, e);
        }
        let wire = WireRequest {
            opcode: VfsOpcode::ClaimHandle,
            request_id: req.header.request_id,
            pid: req.header.pid,
            handle: VfsHandle::INVALID,
            aux0: req.delivery_id,
            aux1: 0,
            path: &[],
        };
        let dec = match self.wire_round_trip(&wire, None) {
            Ok(d) => d,
            Err(e) => return err_claim(req, e),
        };
        let recon = match recon_claim_typed(&scalars_from_owned(&dec)) {
            Ok(r) => r,
            Err(e) => return err_claim(req, e),
        };
        let rsp = self.inner.send_claim_handle(&recon);
        self.finish_claim(req, &rsp)
    }

    fn send_cancel_handle(&mut self, req: &CancelHandleRequest) -> CancelHandleResponse {
        if let Err(e) = header_gate(
            &req.header,
            VfsOpcode::CancelHandle,
            CancelHandleRequest::payload_size(),
        ) {
            return err_cancel(req, e);
        }
        let wire = WireRequest {
            opcode: VfsOpcode::CancelHandle,
            request_id: req.header.request_id,
            pid: req.header.pid,
            handle: VfsHandle::INVALID,
            aux0: req.delivery_id,
            aux1: 0,
            path: &[],
        };
        let dec = match self.wire_round_trip(&wire, None) {
            Ok(d) => d,
            Err(e) => return err_cancel(req, e),
        };
        let recon = match recon_cancel_typed(&scalars_from_owned(&dec)) {
            Ok(r) => r,
            Err(e) => return err_cancel(req, e),
        };
        let rsp = self.inner.send_cancel_handle(&recon);
        self.finish_cancel(req, &rsp)
    }

    fn send_observe_handle_move(
        &mut self,
        req: &ObserveHandleMoveRequest,
    ) -> ObserveHandleMoveResponse {
        if let Err(e) = header_gate(
            &req.header,
            VfsOpcode::ObserveHandleMove,
            ObserveHandleMoveRequest::payload_size(),
        ) {
            return err_observe(req, e);
        }
        let wire = WireRequest {
            opcode: VfsOpcode::ObserveHandleMove,
            request_id: req.header.request_id,
            pid: req.header.pid,
            handle: VfsHandle::INVALID,
            aux0: req.delivery_id,
            aux1: req.source_handle,
            path: &[],
        };
        let dec = match self.wire_round_trip(&wire, None) {
            Ok(d) => d,
            Err(e) => return err_observe(req, e),
        };
        let recon = match recon_observe_typed(&scalars_from_owned(&dec)) {
            Ok(r) => r,
            Err(e) => return err_observe(req, e),
        };
        let rsp = self.inner.send_observe_handle_move(&recon);
        self.finish_observe(req, &rsp)
    }

    fn send_acknowledge_handle_move(
        &mut self,
        req: &AcknowledgeHandleMoveRequest,
    ) -> AcknowledgeHandleMoveResponse {
        if let Err(e) = header_gate(
            &req.header,
            VfsOpcode::AcknowledgeHandleMove,
            AcknowledgeHandleMoveRequest::payload_size(),
        ) {
            return err_ack_move(req, e);
        }
        if req.reserved0 != 0 || req.reserved1 != 0 {
            return err_ack_move(req, VfsError::InvalidReservedField);
        }
        let wire = WireRequest {
            opcode: VfsOpcode::AcknowledgeHandleMove,
            request_id: req.header.request_id,
            pid: req.header.pid,
            handle: VfsHandle::new(req.source_handle),
            aux0: req.delivery_id,
            aux1: u64::from(req.status),
            path: &[],
        };
        let dec = match self.wire_round_trip(&wire, None) {
            Ok(d) => d,
            Err(e) => return err_ack_move(req, e),
        };
        let recon = match recon_ack_move_typed(&scalars_from_owned(&dec)) {
            Ok(r) => r,
            Err(e) => return err_ack_move(req, e),
        };
        let rsp = self.inner.send_acknowledge_handle_move(&recon);
        self.finish_ack_move(req, &rsp)
    }

    fn send_acknowledge_handle_claim(
        &mut self,
        req: &AcknowledgeHandleClaimRequest,
    ) -> AcknowledgeHandleClaimResponse {
        if let Err(e) = header_gate(
            &req.header,
            VfsOpcode::AcknowledgeHandleClaim,
            AcknowledgeHandleClaimRequest::payload_size(),
        ) {
            return err_ack_claim(req, e);
        }
        let wire = WireRequest {
            opcode: VfsOpcode::AcknowledgeHandleClaim,
            request_id: req.header.request_id,
            pid: req.header.pid,
            handle: VfsHandle::new(req.target_handle),
            aux0: req.delivery_id,
            aux1: 0,
            path: &[],
        };
        let dec = match self.wire_round_trip(&wire, None) {
            Ok(d) => d,
            Err(e) => return err_ack_claim(req, e),
        };
        let recon = match recon_ack_claim_typed(&scalars_from_owned(&dec)) {
            Ok(r) => r,
            Err(e) => return err_ack_claim(req, e),
        };
        let rsp = self.inner.send_acknowledge_handle_claim(&recon);
        self.finish_ack_claim(req, &rsp)
    }
}

// -- serve_wire_request ------------------------------------------------------
//
// Transport-agnostic server entry (wave33 seam spec, wave34): a
// decoded wire request in, an encoded reply frame out, dispatched
// to the existing per-op `VfsServer::handle_*` methods.  Typed
// reconstruction and reply payload serialization are the shared
// `recon_*_typed` / `*_payload` helpers above, so this entry and
// the loopback send path cannot diverge on aux semantics or
// payload layouts.

/// Outcome of one served wire request: bytes written to the reply
/// buffer, and staged read bytes in the data buffer (zero except
/// for a successful `Read`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WireServeOutcome {
    pub reply_len: usize,
    pub data_len: usize,
}

/// Dummy `PathRef` for serve reconstruction.  The token is never
/// dereferenced (no mock memory exists on this path); the real
/// path bytes travel beside the typed request to `handle_*`.  The
/// pointer is non-zero when the length is, so the typed request
/// `validate()` inside each handler passes exactly as it does for
/// a loopback-rebuilt request.
fn serve_path_ref(path: &[u8]) -> PathRef {
    PathRef {
        ptr: if path.is_empty() { 0 } else { 1 },
        len: path.len() as u32,
        flags: 0,
    }
}

/// Dummy source pointer for serve read/write reconstruction; same
/// never-dereferenced rationale as `serve_path_ref`.
fn serve_buf_ptr(len: u32) -> u64 {
    if len == 0 {
        0
    } else {
        1
    }
}

/// Zeroed typed error response for `opcode`, serialized through the
/// shared payload layouts.  Mirrors the loopback `err_*` shapes:
/// error header (`payload_size` 0) plus a zeroed body field.
fn serve_error_payload(
    opcode: VfsOpcode,
    rid: u64,
    pid: ProcessId,
    err: VfsError,
) -> ([u8; WIRE_REPLY_MAX_PAYLOAD], usize) {
    let mut buf = [0u8; WIRE_REPLY_MAX_PAYLOAD];
    let header = err_header(opcode, rid, pid, err);
    match opcode {
        VfsOpcode::Open | VfsOpcode::Create => {
            let p = handle_payload(VfsHandle::INVALID);
            buf[..p.len()].copy_from_slice(&p);
        }
        VfsOpcode::Read | VfsOpcode::Write => {
            let p = u64_payload(0);
            buf[..p.len()].copy_from_slice(&p);
        }
        VfsOpcode::Seek => {
            let p = u64_payload(0);
            buf[..p.len()].copy_from_slice(&p);
        }
        VfsOpcode::Stat => {
            let rsp = StatResponse {
                header,
                stat: FileStat::new(FileType::Unknown, 0, FileMode::empty(), 0),
            };
            let p = stat_payload(&rsp);
            buf[..p.len()].copy_from_slice(&p);
        }
        VfsOpcode::ReadDir => {
            let rsp = ReadDirResponse {
                header,
                entry: VfsDirEntry {
                    file_type: FileType::Unknown,
                    name_len: 0,
                    reserved: 0,
                    size: 0,
                    name: [0u8; crate::ipc::VFS_DIRENT_NAME_MAX],
                },
                has_entry: 0,
                end_of_dir: 0,
                reserved: 0,
            };
            let p = readdir_payload(&rsp);
            buf[..p.len()].copy_from_slice(&p);
        }
        VfsOpcode::OfferHandle => {
            let p = u64_payload(0);
            buf[..p.len()].copy_from_slice(&p);
        }
        VfsOpcode::ClaimHandle => {
            let rsp = ClaimHandleResponse {
                header,
                handle: VfsHandle::INVALID,
                flags: 0,
                granted_rights: 0,
                mode: 0,
                reserved: [0; 6],
            };
            let p = claim_payload(&rsp);
            buf[..p.len()].copy_from_slice(&p);
        }
        VfsOpcode::ObserveHandleMove => {
            let rsp = ObserveHandleMoveResponse {
                header,
                delivery_id: 0,
                source_handle: 0,
                status: 0,
                reserved0: 0,
                reserved1: 0,
            };
            let p = observe_payload(&rsp);
            buf[..p.len()].copy_from_slice(&p);
        }
        VfsOpcode::Close
        | VfsOpcode::Mkdir
        | VfsOpcode::Unlink
        | VfsOpcode::Rmdir
        | VfsOpcode::Rename
        | VfsOpcode::CancelHandle
        | VfsOpcode::AcknowledgeHandleMove
        | VfsOpcode::AcknowledgeHandleClaim => {}
    }
    (buf, expected_reply_payload_len(opcode))
}

/// Encode one typed reply header plus serialized payload into
/// `reply_out` via the shared reply framing.
fn serve_finish(
    opcode: VfsOpcode,
    rid: u64,
    pid: ProcessId,
    header: &VfsReplyHeader,
    payload: &[u8],
    data_len: usize,
    reply_out: &mut [u8],
) -> VfsResult<WireServeOutcome> {
    let reply_len = encode_reply(
        reply_out,
        opcode,
        rid,
        pid,
        header.result,
        header.payload_size,
        payload,
    )?;
    Ok(WireServeOutcome {
        reply_len,
        data_len,
    })
}

/// Encode a typed error reply for a request that is refused before
/// dispatch (malformed aux scalars or data-plane shape).  Nothing
/// was dispatched, so the server is untouched.
fn serve_fail(
    opcode: VfsOpcode,
    rid: u64,
    pid: ProcessId,
    err: VfsError,
    reply_out: &mut [u8],
) -> VfsResult<WireServeOutcome> {
    let header = err_header(opcode, rid, pid, err);
    let (buf, n) = serve_error_payload(opcode, rid, pid, err);
    serve_finish(opcode, rid, pid, &header, &buf[..n], 0, reply_out)
}

/// Serve one decoded wire request on `server` and encode the reply
/// frame into `reply_out` (wave33 seam spec obligations 1-5).
///
/// Reconstruction uses the shared `recon_*_typed` aux mapping and
/// serialization the shared `*_payload` layouts, so outcomes match
/// the loopback send path byte-for-byte on the reply frame.  Path
/// bytes come from `dec.path` / `dec.second_path` directly; no
/// mock memory token is dereferenced.  `Write` source bytes come
/// from `write_data` (the decoded data trailer) and must match the
/// `aux0` count exactly; `Read` stages into `data_out` and reports
/// the byte count via `WireServeOutcome::data_len` for the caller
/// to frame with `encode_data`.
///
/// Malformed scalar or data-plane combinations are refused before
/// dispatch with a typed error reply encoded in `reply_out`
/// (server untouched).  The only `Err` return is a reply buffer
/// too small to hold the encoded frame (`InvalidMessageSize` from
/// `encode_reply`, which writes nothing on failure).
pub fn serve_wire_request(
    server: &mut VfsServer,
    dec: &DecodedWireRequest<'_>,
    write_data: Option<&[u8]>,
    data_out: &mut [u8],
    reply_out: &mut [u8],
) -> VfsResult<WireServeOutcome> {
    let s = scalars_from_decoded(dec);
    let opcode = dec.opcode;
    let rid = dec.request_id;
    let pid = dec.pid;
    match opcode {
        VfsOpcode::Open => {
            let req = match recon_open_typed(&s, serve_path_ref(dec.path)) {
                Ok(r) => r,
                Err(e) => return serve_fail(opcode, rid, pid, e, reply_out),
            };
            let rsp = server.handle_open(&req, dec.path);
            let payload = handle_payload(rsp.handle);
            serve_finish(opcode, rid, pid, &rsp.header, &payload, 0, reply_out)
        }
        VfsOpcode::Close => {
            let req = match recon_close_typed(&s) {
                Ok(r) => r,
                Err(e) => return serve_fail(opcode, rid, pid, e, reply_out),
            };
            let rsp = server.handle_close(&req);
            serve_finish(opcode, rid, pid, &rsp.header, &[], 0, reply_out)
        }
        VfsOpcode::Read => {
            if s.aux0 > u64::from(u32::MAX) {
                return serve_fail(opcode, rid, pid, VfsError::InvalidMessageSize, reply_out);
            }
            // Mirror the loopback staging cap: at most the requested
            // count, the caller's staging buffer, or the data-plane
            // maximum, whichever is smallest (a short read, never a
            // silent truncation past the staging buffer).
            let eff = (s.aux0 as usize)
                .min(data_out.len())
                .min(WIRE_DATA_MAX_LEN);
            let req = match recon_read_typed(&s, serve_buf_ptr(s.aux0 as u32)) {
                Ok(r) => r,
                Err(e) => return serve_fail(opcode, rid, pid, e, reply_out),
            };
            let rsp = server.handle_read(&req, &mut data_out[..eff]);
            let data_len = if rsp.header.result.is_err() {
                0
            } else {
                rsp.bytes as usize
            };
            let payload = u64_payload(rsp.bytes);
            serve_finish(opcode, rid, pid, &rsp.header, &payload, data_len, reply_out)
        }
        VfsOpcode::Write => {
            if s.aux0 > WIRE_DATA_MAX_LEN as u64 {
                return serve_fail(opcode, rid, pid, VfsError::FileTooLarge, reply_out);
            }
            let want = s.aux0 as usize;
            let empty: &[u8] = &[];
            let src = match write_data {
                Some(d) if d.len() == want => d,
                None if want == 0 => empty,
                _ => {
                    return serve_fail(
                        opcode,
                        rid,
                        pid,
                        VfsError::InvalidMessageSize,
                        reply_out,
                    )
                }
            };
            let req = match recon_write_typed(&s, serve_buf_ptr(s.aux0 as u32)) {
                Ok(r) => r,
                Err(e) => return serve_fail(opcode, rid, pid, e, reply_out),
            };
            let rsp = server.handle_write(&req, src);
            let payload = u64_payload(rsp.bytes);
            serve_finish(opcode, rid, pid, &rsp.header, &payload, 0, reply_out)
        }
        VfsOpcode::Seek => {
            let req = match recon_seek_typed(&s) {
                Ok(r) => r,
                Err(e) => return serve_fail(opcode, rid, pid, e, reply_out),
            };
            let rsp = server.handle_seek(&req);
            let payload = u64_payload(rsp.offset as u64);
            serve_finish(opcode, rid, pid, &rsp.header, &payload, 0, reply_out)
        }
        VfsOpcode::Stat => {
            let req = match recon_stat_typed(&s) {
                Ok(r) => r,
                Err(e) => return serve_fail(opcode, rid, pid, e, reply_out),
            };
            let rsp = server.handle_stat(&req);
            let payload = stat_payload(&rsp);
            serve_finish(opcode, rid, pid, &rsp.header, &payload, 0, reply_out)
        }
        VfsOpcode::ReadDir => {
            let req = match recon_readdir_typed(&s) {
                Ok(r) => r,
                Err(e) => return serve_fail(opcode, rid, pid, e, reply_out),
            };
            let rsp = server.handle_readdir(&req);
            let payload = readdir_payload(&rsp);
            serve_finish(opcode, rid, pid, &rsp.header, &payload, 0, reply_out)
        }
        VfsOpcode::Create => {
            let req = match recon_create_typed(&s, serve_path_ref(dec.path)) {
                Ok(r) => r,
                Err(e) => return serve_fail(opcode, rid, pid, e, reply_out),
            };
            let rsp = server.handle_create(&req, dec.path);
            let payload = handle_payload(rsp.handle);
            serve_finish(opcode, rid, pid, &rsp.header, &payload, 0, reply_out)
        }
        VfsOpcode::Mkdir => {
            let req = match recon_mkdir_typed(&s, serve_path_ref(dec.path)) {
                Ok(r) => r,
                Err(e) => return serve_fail(opcode, rid, pid, e, reply_out),
            };
            let rsp = server.handle_mkdir(&req, dec.path);
            serve_finish(opcode, rid, pid, &rsp.header, &[], 0, reply_out)
        }
        VfsOpcode::Unlink => {
            let req = match recon_unlink_typed(&s, serve_path_ref(dec.path)) {
                Ok(r) => r,
                Err(e) => return serve_fail(opcode, rid, pid, e, reply_out),
            };
            let rsp = server.handle_unlink(&req, dec.path);
            serve_finish(opcode, rid, pid, &rsp.header, &[], 0, reply_out)
        }
        VfsOpcode::Rmdir => {
            let req = match recon_rmdir_typed(&s, serve_path_ref(dec.path)) {
                Ok(r) => r,
                Err(e) => return serve_fail(opcode, rid, pid, e, reply_out),
            };
            let rsp = server.handle_rmdir(&req, dec.path);
            serve_finish(opcode, rid, pid, &rsp.header, &[], 0, reply_out)
        }
        VfsOpcode::Rename => {
            let second = match dec.second_path {
                Some(second) => second,
                None => {
                    return serve_fail(
                        opcode,
                        rid,
                        pid,
                        VfsError::InvalidMessageSize,
                        reply_out,
                    )
                }
            };
            let req = match recon_rename_typed(
                &s,
                serve_path_ref(dec.path),
                serve_path_ref(second),
            ) {
                Ok(r) => r,
                Err(e) => return serve_fail(opcode, rid, pid, e, reply_out),
            };
            let rsp = server.handle_rename(&req, dec.path, second);
            serve_finish(opcode, rid, pid, &rsp.header, &[], 0, reply_out)
        }
        VfsOpcode::OfferHandle => {
            let req = match recon_offer_typed(&s) {
                Ok(r) => r,
                Err(e) => return serve_fail(opcode, rid, pid, e, reply_out),
            };
            let rsp = server.handle_offer_handle(&req);
            let payload = u64_payload(rsp.delivery_id);
            serve_finish(opcode, rid, pid, &rsp.header, &payload, 0, reply_out)
        }
        VfsOpcode::ClaimHandle => {
            let req = match recon_claim_typed(&s) {
                Ok(r) => r,
                Err(e) => return serve_fail(opcode, rid, pid, e, reply_out),
            };
            let rsp = server.handle_claim_handle(&req);
            let payload = claim_payload(&rsp);
            serve_finish(opcode, rid, pid, &rsp.header, &payload, 0, reply_out)
        }
        VfsOpcode::CancelHandle => {
            let req = match recon_cancel_typed(&s) {
                Ok(r) => r,
                Err(e) => return serve_fail(opcode, rid, pid, e, reply_out),
            };
            let rsp = server.handle_cancel_handle(&req);
            serve_finish(opcode, rid, pid, &rsp.header, &[], 0, reply_out)
        }
        VfsOpcode::ObserveHandleMove => {
            let req = match recon_observe_typed(&s) {
                Ok(r) => r,
                Err(e) => return serve_fail(opcode, rid, pid, e, reply_out),
            };
            let rsp = server.handle_observe_handle_move(&req);
            let payload = observe_payload(&rsp);
            serve_finish(opcode, rid, pid, &rsp.header, &payload, 0, reply_out)
        }
        VfsOpcode::AcknowledgeHandleMove => {
            let req = match recon_ack_move_typed(&s) {
                Ok(r) => r,
                Err(e) => return serve_fail(opcode, rid, pid, e, reply_out),
            };
            let rsp = server.handle_acknowledge_handle_move(&req);
            serve_finish(opcode, rid, pid, &rsp.header, &[], 0, reply_out)
        }
        VfsOpcode::AcknowledgeHandleClaim => {
            let req = match recon_ack_claim_typed(&s) {
                Ok(r) => r,
                Err(e) => return serve_fail(opcode, rid, pid, e, reply_out),
            };
            let rsp = server.handle_acknowledge_handle_claim(&req);
            serve_finish(opcode, rid, pid, &rsp.header, &[], 0, reply_out)
        }
    }
}

/// Bytes-in convenience entry: decode `request_bytes` fully with
/// `decode_request` first, then serve via `serve_wire_request`.
/// A decode failure is a typed `Err` with no reply written and no
/// server mutation (decoding precedes any dispatch), matching the
/// seam spec entry-loop rule for undecodable frames.
pub fn serve_wire_request_bytes(
    server: &mut VfsServer,
    request_bytes: &[u8],
    write_data: Option<&[u8]>,
    data_out: &mut [u8],
    reply_out: &mut [u8],
) -> VfsResult<WireServeOutcome> {
    let dec = decode_request(request_bytes)?;
    serve_wire_request(server, &dec, write_data, data_out, reply_out)
}

#[cfg(test)]
extern crate std;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FileDescriptor;
    use crate::client::VfsClient;
    use crate::memory::MockUserMemory;
    use crate::mount::{FsDriverId, MountFlags};
    use crate::namespace::NamespaceFlags;
    use crate::path::normalize_path_bytes;
    use crate::security::{VfsCredentials, VfsRights, SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
    use crate::server::{MockFsDriver, VfsServer};
    use std::string::String;
    use std::vec;
    use std::vec::Vec;

    fn np(path: &str) -> crate::path::NormalizedPath {
        normalize_path_bytes(path.as_bytes()).unwrap()
    }

    fn make_server() -> (VfsServer, ProcessId) {
        let mut srv = VfsServer::new();
        let pid = ProcessId::new(1);
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(pid, ns_id).unwrap();
        srv.register_driver(FsDriverId(10), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();
        srv.bind_process_credentials(
            pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();
        (srv, pid)
    }

    fn make_delegation_server() -> (VfsServer, ProcessId, ProcessId) {
        let mut srv = VfsServer::new();
        let src_pid = ProcessId::new(1);
        let tgt_pid = ProcessId::new(2);
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        for pid in [src_pid, tgt_pid] {
            srv.bind_process_to_namespace(pid, ns_id).unwrap();
            srv.bind_process_credentials(
                pid,
                VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
            )
            .unwrap();
        }
        srv.register_driver(FsDriverId(10), MockFsDriver::new())
            .unwrap();
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();
        (srv, src_pid, tgt_pid)
    }

    fn make_memory() -> MockUserMemory {
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/file").unwrap();
        mem.register_readonly(0x1100, b"/").unwrap();
        mem.register_readonly(0x1200, b"/newfile").unwrap();
        mem.register_readonly(0x1300, b"/newdir").unwrap();
        mem.register_readonly(0x1400, b"/old").unwrap();
        mem.register_readonly(0x1500, b"/new").unwrap();
        mem.register_readonly(0x1600, b"/nope").unwrap();
        mem.register_writable(0x2000, 128).unwrap();
        mem.register_readonly(0x3000, b"HELLO").unwrap();
        mem
    }

    fn hdr(opcode: VfsOpcode, rid: u64, pid: ProcessId, payload_size: u32) -> VfsMessageHeader {
        VfsMessageHeader::new(opcode, rid, pid, payload_size)
    }

    /// Twelve core opcodes in sequence (missing-file error included).
    /// Returns Debug renderings of every reply for equality checks.
    fn run_basic<T: VfsTransport>(t: &mut T, pid: ProcessId) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut rid = 0u64;
        macro_rules! next_rid {
            () => {{
                rid += 1;
                rid
            }};
        }

        let opened = t.send_open(&OpenRequest {
            header: hdr(VfsOpcode::Open, next_rid!(), pid, OpenRequest::payload_size()),
            path: PathRef::new(0x1000, 5),
            flags: OpenFlags::RDWR | OpenFlags::CREATE,
            mode: FileMode::new_regular(0o644),
            _pad: [0; 2],
        });
        out.push(std::format!("{:?}", opened));
        let h = opened.handle;

        let rsp = t.send_write(&WriteRequest {
            header: hdr(VfsOpcode::Write, next_rid!(), pid, WriteRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x3000, 5),
        });
        out.push(std::format!("{:?}", rsp));

        let rsp = t.send_seek(&SeekRequest {
            header: hdr(VfsOpcode::Seek, next_rid!(), pid, SeekRequest::payload_size()),
            handle: h,
            offset: 0,
            whence: SeekWhence::Set,
            _pad: [0; 7],
        });
        out.push(std::format!("{:?}", rsp));

        let rsp = t.send_read(&ReadRequest {
            header: hdr(VfsOpcode::Read, next_rid!(), pid, ReadRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x2000, 128),
        });
        out.push(std::format!("{:?}", rsp));

        let rsp = t.send_stat(&StatRequest {
            header: hdr(VfsOpcode::Stat, next_rid!(), pid, StatRequest::payload_size()),
            handle: h,
        });
        out.push(std::format!("{:?}", rsp));

        let rsp = t.send_seek(&SeekRequest {
            header: hdr(VfsOpcode::Seek, next_rid!(), pid, SeekRequest::payload_size()),
            handle: h,
            offset: 2,
            whence: SeekWhence::Cur,
            _pad: [0; 7],
        });
        out.push(std::format!("{:?}", rsp));

        // Negative seek: error-path identity.
        let rsp = t.send_seek(&SeekRequest {
            header: hdr(VfsOpcode::Seek, next_rid!(), pid, SeekRequest::payload_size()),
            handle: h,
            offset: -1,
            whence: SeekWhence::Set,
            _pad: [0; 7],
        });
        out.push(std::format!("{:?}", rsp));

        let rsp = t.send_close(&CloseRequest {
            header: hdr(VfsOpcode::Close, next_rid!(), pid, CloseRequest::payload_size()),
            handle: h,
        });
        out.push(std::format!("{:?}", rsp));

        // Missing file without CREATE: NotFound identity.
        let rsp = t.send_open(&OpenRequest {
            header: hdr(VfsOpcode::Open, next_rid!(), pid, OpenRequest::payload_size()),
            path: PathRef::new(0x1600, 5),
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            _pad: [0; 2],
        });
        out.push(std::format!("{:?}", rsp));

        // Create + close + unlink.
        let created = t.send_create(&CreateRequest {
            header: hdr(VfsOpcode::Create, next_rid!(), pid, CreateRequest::payload_size()),
            path: PathRef::new(0x1200, 8),
            flags: OpenFlags::RDWR | OpenFlags::CREATE,
            mode: FileMode::new_regular(0o644),
            reserved: 0,
        });
        out.push(std::format!("{:?}", created));
        let rsp = t.send_close(&CloseRequest {
            header: hdr(VfsOpcode::Close, next_rid!(), pid, CloseRequest::payload_size()),
            handle: created.handle,
        });
        out.push(std::format!("{:?}", rsp));
        let rsp = t.send_unlink(&UnlinkRequest {
            header: hdr(VfsOpcode::Unlink, next_rid!(), pid, UnlinkRequest::payload_size()),
            path: PathRef::new(0x1200, 8),
            flags: 0,
            _pad: [0; 4],
        });
        out.push(std::format!("{:?}", rsp));

        // Mkdir, open root, readdir twice, close, rmdir.
        let rsp = t.send_mkdir(&MkdirRequest {
            header: hdr(VfsOpcode::Mkdir, next_rid!(), pid, MkdirRequest::payload_size()),
            path: PathRef::new(0x1300, 7),
            mode: FileMode::new_directory(0o755),
            reserved: 0,
            _pad: [0; 4],
        });
        out.push(std::format!("{:?}", rsp));

        let dir_opened = t.send_open(&OpenRequest {
            header: hdr(VfsOpcode::Open, next_rid!(), pid, OpenRequest::payload_size()),
            path: PathRef::new(0x1100, 1),
            flags: OpenFlags::RDONLY | OpenFlags::DIRECTORY,
            mode: FileMode::new_directory(0o755),
            _pad: [0; 2],
        });
        out.push(std::format!("{:?}", dir_opened));
        let dh = dir_opened.handle;
        for _ in 0..2 {
            let rsp = t.send_readdir(&ReadDirRequest {
                header: hdr(
                    VfsOpcode::ReadDir,
                    next_rid!(),
                    pid,
                    ReadDirRequest::payload_size(),
                ),
                handle: dh,
            });
            out.push(std::format!("{:?}", rsp));
        }
        let rsp = t.send_close(&CloseRequest {
            header: hdr(VfsOpcode::Close, next_rid!(), pid, CloseRequest::payload_size()),
            handle: dh,
        });
        out.push(std::format!("{:?}", rsp));
        let rsp = t.send_rmdir(&RmdirRequest {
            header: hdr(VfsOpcode::Rmdir, next_rid!(), pid, RmdirRequest::payload_size()),
            path: PathRef::new(0x1300, 7),
            flags: 0,
            _pad: [0; 4],
        });
        out.push(std::format!("{:?}", rsp));

        // Create /old, rename to /new (codec-native second path), reopen.
        let old_created = t.send_create(&CreateRequest {
            header: hdr(VfsOpcode::Create, next_rid!(), pid, CreateRequest::payload_size()),
            path: PathRef::new(0x1400, 4),
            flags: OpenFlags::RDWR | OpenFlags::CREATE,
            mode: FileMode::new_regular(0o644),
            reserved: 0,
        });
        out.push(std::format!("{:?}", old_created));
        let rsp = t.send_close(&CloseRequest {
            header: hdr(VfsOpcode::Close, next_rid!(), pid, CloseRequest::payload_size()),
            handle: old_created.handle,
        });
        out.push(std::format!("{:?}", rsp));
        let rsp = t.send_rename(&RenameRequest {
            header: hdr(VfsOpcode::Rename, next_rid!(), pid, RenameRequest::payload_size()),
            old_path: PathRef::new(0x1400, 4),
            new_path: PathRef::new(0x1500, 4),
            flags: 0,
            _pad: [0; 4],
        });
        out.push(std::format!("{:?}", rsp));
        let renamed = t.send_open(&OpenRequest {
            header: hdr(VfsOpcode::Open, next_rid!(), pid, OpenRequest::payload_size()),
            path: PathRef::new(0x1500, 4),
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            _pad: [0; 2],
        });
        out.push(std::format!("{:?}", renamed));
        let rsp = t.send_close(&CloseRequest {
            header: hdr(VfsOpcode::Close, next_rid!(), pid, CloseRequest::payload_size()),
            handle: renamed.handle,
        });
        out.push(std::format!("{:?}", rsp));

        out
    }

    /// Six delegation opcodes: COPY offer/claim/ack-claim, MOVE
    /// offer/claim/observe/ack-move, then cancel + observe + failed
    /// claim on a fresh handle.
    fn run_delegation<T: VfsTransport>(
        t: &mut T,
        src: ProcessId,
        tgt: ProcessId,
    ) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();

        let opened = t.send_open(&OpenRequest {
            header: hdr(VfsOpcode::Open, 100, src, OpenRequest::payload_size()),
            path: PathRef::new(0x1000, 5),
            flags: OpenFlags::RDWR | OpenFlags::CREATE,
            mode: FileMode::new_regular(0o644),
            _pad: [0; 2],
        });
        out.push(std::format!("{:?}", opened));
        let h = opened.handle;

        let offered = t.send_offer_handle(&OfferHandleRequest {
            header: hdr(
                VfsOpcode::OfferHandle,
                1,
                src,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: h,
            target_pid: tgt,
            requested_rights: (VfsRights::READ_DATA | VfsRights::READ_METADATA).to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY,
            reserved: 0,
        });
        out.push(std::format!("{:?}", offered));
        let d_copy = offered.delivery_id;

        let rsp = t.send_observe_handle_move(&ObserveHandleMoveRequest {
            header: hdr(
                VfsOpcode::ObserveHandleMove,
                2,
                src,
                ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: d_copy,
            source_handle: h.raw(),
        });
        out.push(std::format!("{:?}", rsp));

        let claimed = t.send_claim_handle(&ClaimHandleRequest {
            header: hdr(VfsOpcode::ClaimHandle, 3, tgt, ClaimHandleRequest::payload_size()),
            delivery_id: d_copy,
        });
        out.push(std::format!("{:?}", claimed));

        let rsp = t.send_acknowledge_handle_claim(&AcknowledgeHandleClaimRequest {
            header: hdr(
                VfsOpcode::AcknowledgeHandleClaim,
                4,
                tgt,
                AcknowledgeHandleClaimRequest::payload_size(),
            ),
            delivery_id: d_copy,
            target_handle: claimed.handle.raw(),
        });
        out.push(std::format!("{:?}", rsp));

        let rsp = t.send_stat(&StatRequest {
            header: hdr(VfsOpcode::Stat, 5, tgt, StatRequest::payload_size()),
            handle: claimed.handle,
        });
        out.push(std::format!("{:?}", rsp));

        // MOVE flow.
        let offered = t.send_offer_handle(&OfferHandleRequest {
            header: hdr(
                VfsOpcode::OfferHandle,
                6,
                src,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: h,
            target_pid: tgt,
            requested_rights: VfsRights::READ_DATA.to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE,
            reserved: 0,
        });
        out.push(std::format!("{:?}", offered));
        let d_move = offered.delivery_id;

        let rsp = t.send_claim_handle(&ClaimHandleRequest {
            header: hdr(VfsOpcode::ClaimHandle, 7, tgt, ClaimHandleRequest::payload_size()),
            delivery_id: d_move,
        });
        out.push(std::format!("{:?}", rsp));

        let rsp = t.send_observe_handle_move(&ObserveHandleMoveRequest {
            header: hdr(
                VfsOpcode::ObserveHandleMove,
                8,
                src,
                ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: d_move,
            source_handle: h.raw(),
        });
        out.push(std::format!("{:?}", rsp));

        let rsp = t.send_acknowledge_handle_move(&AcknowledgeHandleMoveRequest {
            header: hdr(
                VfsOpcode::AcknowledgeHandleMove,
                9,
                src,
                AcknowledgeHandleMoveRequest::payload_size(),
            ),
            delivery_id: d_move,
            source_handle: h.raw(),
            status: crate::ipc::VFS_HANDLE_MOVE_STATUS_CLAIMED,
            reserved0: 0,
            reserved1: 0,
        });
        out.push(std::format!("{:?}", rsp));

        // Cancel flow on a fresh handle.
        let opened2 = t.send_open(&OpenRequest {
            header: hdr(VfsOpcode::Open, 10, src, OpenRequest::payload_size()),
            path: PathRef::new(0x1000, 5),
            flags: OpenFlags::RDWR,
            mode: FileMode::empty(),
            _pad: [0; 2],
        });
        out.push(std::format!("{:?}", opened2));
        let h2 = opened2.handle;

        let offered = t.send_offer_handle(&OfferHandleRequest {
            header: hdr(
                VfsOpcode::OfferHandle,
                11,
                src,
                OfferHandleRequest::payload_size(),
            ),
            source_handle: h2,
            target_pid: tgt,
            requested_rights: VfsRights::READ_DATA.to_raw(),
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE,
            reserved: 0,
        });
        out.push(std::format!("{:?}", offered));
        let d_cancel = offered.delivery_id;

        let rsp = t.send_cancel_handle(&CancelHandleRequest {
            header: hdr(
                VfsOpcode::CancelHandle,
                12,
                src,
                CancelHandleRequest::payload_size(),
            ),
            delivery_id: d_cancel,
        });
        out.push(std::format!("{:?}", rsp));

        let rsp = t.send_observe_handle_move(&ObserveHandleMoveRequest {
            header: hdr(
                VfsOpcode::ObserveHandleMove,
                13,
                src,
                ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: d_cancel,
            source_handle: h2.raw(),
        });
        out.push(std::format!("{:?}", rsp));

        let rsp = t.send_claim_handle(&ClaimHandleRequest {
            header: hdr(VfsOpcode::ClaimHandle, 14, tgt, ClaimHandleRequest::payload_size()),
            delivery_id: d_cancel,
        });
        out.push(std::format!("{:?}", rsp));

        let rsp = t.send_close(&CloseRequest {
            header: hdr(VfsOpcode::Close, 15, src, CloseRequest::payload_size()),
            handle: h2,
        });
        out.push(std::format!("{:?}", rsp));

        out
    }

    #[test]
    fn wire_round_trip_basic_opcodes_identical_to_direct() {
        let (srv_direct, pid_d) = make_server();
        let mut direct = InProcessVfsTransport::new(srv_direct, make_memory());
        let direct_replies = run_basic(&mut direct, pid_d);

        let (srv_wire, pid_w) = make_server();
        let mut wire = WireLoopbackTransport::new(InProcessVfsTransport::new(
            srv_wire,
            make_memory(),
        ));
        let wire_replies = run_basic(&mut wire, pid_w);

        assert_eq!(wire_replies.len(), 23);
        assert_eq!(wire_replies, direct_replies);
        // Spot-check the success path actually round-tripped payload:
        // the first reply is a successful Open with a live handle.
        assert!(wire_replies[0].contains("result: VfsResultCode(0)"));
        assert!(wire_replies[0].contains("handle: VfsHandle(1)"));
        // Stat reply (index 4) carries the written size.
        assert!(wire_replies[4].contains("size: 5"));
    }

    #[test]
    fn wire_round_trip_delegation_opcodes_identical_to_direct() {
        let (srv_direct, src_d, tgt_d) = make_delegation_server();
        let mut direct = InProcessVfsTransport::new(srv_direct, make_memory());
        let direct_replies = run_delegation(&mut direct, src_d, tgt_d);

        let (srv_wire, src_w, tgt_w) = make_delegation_server();
        let mut wire = WireLoopbackTransport::new(InProcessVfsTransport::new(
            srv_wire,
            make_memory(),
        ));
        let wire_replies = run_delegation(&mut wire, src_w, tgt_w);

        assert_eq!(wire_replies.len(), 16);
        assert_eq!(wire_replies, direct_replies);
        // Claim reply (index 3) is a success with the exact metadata
        // shape the in-process delegation tests assert.
        assert!(wire_replies[3].contains("result: VfsResultCode(0)"));
        // Observe after claim (index 8) reports CLAIMED packets.
        assert!(wire_replies[8].contains("status: 2"));
    }

    fn stat_reply_bytes() -> Vec<u8> {
        let pid = ProcessId::new(1);
        let mut payload = [0u8; 32];
        payload[0] = FileType::File.raw();
        put_u64(&mut payload, 8, 4096);
        put_u16(&mut payload, 16, FileMode::new_regular(0o644).raw());
        put_u32(&mut payload, 20, 1);
        let mut buf = [0u8; WIRE_REPLY_BUF_BYTES];
        let n = encode_reply(
            &mut buf,
            VfsOpcode::Stat,
            7,
            pid,
            VfsResultCode::SUCCESS,
            StatResponse::payload_size(),
            &payload,
        )
        .unwrap();
        buf[..n].to_vec()
    }

    #[test]
    fn wire_reply_decode_rejects_truncation_and_hostile_fields() {
        let good = stat_reply_bytes();
        assert_eq!(good.len(), 128);
        let dec = decode_reply(&good).unwrap();
        assert_eq!(dec.opcode, VfsOpcode::Stat);
        assert_eq!(dec.request_id, 7);
        assert_eq!(dec.payload.len(), 32);

        // Every truncation is a typed size error, never a panic.
        for cut in 0..good.len() {
            assert_eq!(
                decode_reply(&good[..cut]),
                Err(VfsError::InvalidMessageSize),
                "prefix of {cut} bytes"
            );
        }
        // Trailing garbage likewise.
        let mut extra = good.clone();
        extra.extend_from_slice(&[0u8; WIRE_FRAME_BYTES]);
        assert_eq!(decode_reply(&extra), Err(VfsError::InvalidMessageSize));

        // Hostile header fields map to their typed errors.
        let mut m = good.clone();
        m[0] ^= 0xFF;
        assert_eq!(decode_reply(&m), Err(VfsError::InvalidInput)); // magic
        let mut m = good.clone();
        m[4] ^= 0xFF;
        assert_eq!(decode_reply(&m), Err(VfsError::InvalidAbiVersion));
        let mut m = good.clone();
        m[6] = 99;
        assert_eq!(decode_reply(&m), Err(VfsError::InvalidOpcode));
        let mut m = good.clone();
        m[8] = 1;
        assert_eq!(decode_reply(&m), Err(VfsError::InvalidFlags));
        let mut m = good.clone();
        m[12] = 1;
        assert_eq!(decode_reply(&m), Err(VfsError::InvalidReservedField));
        let mut m = good.clone();
        m[32..36].copy_from_slice(&(-999i32).to_le_bytes());
        assert_eq!(decode_reply(&m), Err(VfsError::InvalidResultCode));
        let mut m = good.clone();
        m[40..44].copy_from_slice(&9999u32.to_le_bytes());
        assert_eq!(decode_reply(&m), Err(VfsError::InvalidMessageSize));
        let mut m = good.clone();
        m[44..48].copy_from_slice(&99u32.to_le_bytes());
        assert_eq!(decode_reply(&m), Err(VfsError::InvalidMessageSize));
        let mut m = good.clone();
        m[48] = 1;
        assert_eq!(decode_reply(&m), Err(VfsError::InvalidReservedField));
        // Non-zero padding after the payload (anti-leak rule): the
        // Stat payload ends at 96; byte 100 is padding.
        let mut m = good.clone();
        m[100] = 0xAA;
        assert_eq!(decode_reply(&m), Err(VfsError::InvalidInput));

        // Single-byte corruption anywhere else never panics.
        for i in 0..good.len() {
            let mut m = good.clone();
            m[i] ^= 0xFF;
            let _ = decode_reply(&m);
        }
    }

    #[test]
    fn wire_encode_reply_failures_write_nothing() {
        let pid = ProcessId::new(1);
        let mut small = [0xEEu8; 64];
        assert_eq!(
            encode_reply(
                &mut small,
                VfsOpcode::Stat,
                1,
                pid,
                VfsResultCode::SUCCESS,
                32,
                &[0u8; 32],
            ),
            Err(VfsError::InvalidMessageSize)
        );
        assert!(small.iter().all(|&b| b == 0xEE));
        let mut big = [0xEEu8; 512];
        assert_eq!(
            encode_reply(
                &mut big,
                VfsOpcode::Stat,
                1,
                pid,
                VfsResultCode::SUCCESS,
                32,
                &[0u8; WIRE_REPLY_MAX_PAYLOAD + 1],
            ),
            Err(VfsError::InvalidMessageSize)
        );
        assert!(big.iter().all(|&b| b == 0xEE));
    }

    fn wire_transport_fixture() -> (WireLoopbackTransport, ProcessId) {
        let (srv, pid) = make_server();
        let t = WireLoopbackTransport::new(InProcessVfsTransport::new(srv, make_memory()));
        (t, pid)
    }

    fn open_file_req(rid: u64, pid: ProcessId) -> OpenRequest {
        OpenRequest {
            header: hdr(VfsOpcode::Open, rid, pid, OpenRequest::payload_size()),
            path: PathRef::new(0x1000, 5),
            flags: OpenFlags::RDWR | OpenFlags::CREATE,
            mode: FileMode::new_regular(0o644),
            _pad: [0; 2],
        }
    }

    #[test]
    fn wire_transport_hostile_reply_truncation_is_typed_error() {
        let (mut t, pid) = wire_transport_fixture();
        // Open replies encode to 128 bytes; every shorter delivery
        // is InvalidMessageSize at the transport surface.
        for n in [0usize, 1, 10, 63, 64, 65, 100, 127] {
            t.inject_reply_fault(WireFault::TruncateReply(n));
            let rsp = t.send_open(&open_file_req(1, pid));
            assert_eq!(
                rsp.header.result,
                VfsError::InvalidMessageSize.to_result_code(),
                "truncated to {n} bytes"
            );
            assert_eq!(rsp.handle, VfsHandle::INVALID);
            assert_eq!(rsp.header.request_id, 1);
        }
        // Garbage and a flipped magic byte are InvalidInput.
        t.inject_reply_fault(WireFault::GarbageReply);
        let rsp = t.send_open(&open_file_req(2, pid));
        assert_eq!(rsp.header.result, VfsError::InvalidInput.to_result_code());
        t.inject_reply_fault(WireFault::CorruptReplyByte {
            offset: 0,
            xor: 0xFF,
        });
        let rsp = t.send_open(&open_file_req(3, pid));
        assert_eq!(rsp.header.result, VfsError::InvalidInput.to_result_code());
        // Flipped ABI byte is InvalidAbiVersion.
        t.inject_reply_fault(WireFault::CorruptReplyByte {
            offset: 4,
            xor: 0xFF,
        });
        let rsp = t.send_open(&open_file_req(4, pid));
        assert_eq!(
            rsp.header.result,
            VfsError::InvalidAbiVersion.to_result_code()
        );
        // Faults are one-shot: the next reply is clean again.
        let rsp = t.send_open(&open_file_req(5, pid));
        assert!(rsp.header.result.is_ok());
        assert_ne!(rsp.handle, VfsHandle::INVALID);
    }

    #[test]
    fn wire_transport_reply_request_id_mismatch_is_typed_error() {
        let (mut t, pid) = wire_transport_fixture();
        t.inject_reply_fault(WireFault::WrongReplyRequestId);
        let rsp = t.send_open(&open_file_req(42, pid));
        assert_eq!(rsp.header.result, VfsError::InvalidInput.to_result_code());
        assert_eq!(rsp.header.request_id, 42);
        assert_eq!(rsp.handle, VfsHandle::INVALID);

        // Client surface: the same corruption is Err(InvalidInput).
        let (srv, pid2) = make_server();
        let wire =
            WireLoopbackTransport::new(InProcessVfsTransport::new(srv, make_memory()));
        let mut client = VfsClient::new(pid2, wire);
        client
            .transport_mut()
            .inject_reply_fault(WireFault::WrongReplyRequestId);
        let result = client.open(
            PathRef::new(0x1000, 5),
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        assert_eq!(result, Err(VfsError::InvalidInput));
        // And a clean open through the client succeeds afterwards.
        let fd = client
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        assert_eq!(fd, crate::types::FileDescriptor(0));
    }

    #[test]
    fn wire_client_end_to_end_through_wire_transport() {
        let (srv, pid) = make_server();
        let wire =
            WireLoopbackTransport::new(InProcessVfsTransport::new(srv, make_memory()));
        let mut client = VfsClient::new(pid, wire);

        let fd = client
            .open(
                PathRef::new(0x1000, 5),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        assert_eq!(fd, crate::types::FileDescriptor(0));

        let n = client.write(fd, BufferRef::new(0x3000, 5)).unwrap();
        assert_eq!(n, 5);
        let off = client.seek(fd, 0, SeekWhence::Set).unwrap();
        assert_eq!(off, 0);
        let n = client.read(fd, BufferRef::new(0x2000, 128)).unwrap();
        assert_eq!(n, 5);
        let st = client.stat(fd).unwrap();
        assert_eq!(st.file_type, FileType::File);
        assert_eq!(st.size, 5);
        client.close(fd).unwrap();
        assert_eq!(client.open_fd_count(), 0);
    }

    // -- step-3 data plane ---------------------------------------------------

    /// Arbitrary binary payload (including zero bytes).
    fn data_pattern(n: usize) -> Vec<u8> {
        (0..n).map(|i| ((i * 37 + 11) % 256) as u8).collect()
    }

    /// Path-shaped payload (`/aaaa…`): mock memory has no
    /// writable-region readback, but `read_path` returns the bytes
    /// of any region, so a valid path string lets tests read back
    /// exactly what a `Read` delivered into the writable buffer.
    fn path_pattern(n: usize) -> Vec<u8> {
        if n == 0 {
            return Vec::new();
        }
        let mut v = Vec::with_capacity(n);
        v.push(b'/');
        while v.len() < n {
            let idx = v.len() - 1;
            v.push(b'a' + (idx % 26) as u8);
        }
        v
    }

    fn encode_data_ok(payload: &[u8]) -> Vec<u8> {
        let mut buf = vec![0xEEu8; data_encoded_len(payload.len()).unwrap()];
        let n = encode_data(&mut buf, payload).unwrap();
        assert_eq!(n, buf.len());
        buf
    }

    #[test]
    fn wire_data_round_trip_sizes_and_frame_counts() {
        assert_eq!(data_encoded_len(0), Some(64));
        assert_eq!(data_encoded_len(64), Some(192));
        assert_eq!(data_encoded_len(65), Some(320));
        assert_eq!(data_encoded_len(WIRE_DATA_MAX_LEN), Some(8256));
        assert_eq!(data_encoded_len(usize::MAX), None);
        for n in [0usize, 1, 63, 64, 65, 127, 128, 129, 200, 256, 4096] {
            let payload = data_pattern(n);
            let encoded = encode_data_ok(&payload);
            assert_eq!(encoded.len() % WIRE_FRAME_BYTES, 0, "size {n}");
            // Every frame survives the word stage byte-identically.
            let mut rebuilt = Vec::new();
            for frame in encoded.chunks(WIRE_FRAME_BYTES) {
                let words = frame_to_words(frame).unwrap();
                let mut back = [0u8; WIRE_FRAME_BYTES];
                words_to_frame(&words, &mut back).unwrap();
                assert_eq!(&back, frame, "size {n}");
                rebuilt.extend_from_slice(&back);
            }
            assert_eq!(rebuilt, encoded, "size {n}");
            let mut out = vec![0xEEu8; n];
            let m = decode_data(&rebuilt, &mut out).unwrap();
            assert_eq!(m, n, "size {n}");
            assert_eq!(out, payload, "size {n}");
        }
    }

    #[test]
    fn wire_data_decode_rejects_truncation_and_hostile_fields() {
        let payload = data_pattern(200);
        let good = encode_data_ok(&payload);
        assert_eq!(good.len(), 576); // trailer + 4 chunks x 2 frames
        let mut out = [0u8; 200];
        assert_eq!(decode_data(&good, &mut out).unwrap(), 200);
        assert_eq!(out, payload[..]);

        // Every truncation is a typed size error, never a panic.
        for cut in 0..good.len() {
            assert_eq!(
                decode_data(&good[..cut], &mut out),
                Err(VfsError::InvalidMessageSize),
                "prefix of {cut} bytes"
            );
        }
        // Trailing garbage likewise.
        let mut extra = good.clone();
        extra.extend_from_slice(&[0u8; WIRE_FRAME_BYTES]);
        assert_eq!(decode_data(&extra, &mut out), Err(VfsError::InvalidMessageSize));

        // Hostile trailer fields map to their typed errors.
        let mut m = good.clone();
        m[0] ^= 0xFF;
        assert_eq!(decode_data(&m, &mut out), Err(VfsError::InvalidInput), "magic");
        for hostile in [4097u32, 1_000_000, u32::MAX] {
            let mut m = good.clone();
            m[4..8].copy_from_slice(&hostile.to_le_bytes());
            assert_eq!(
                decode_data(&m, &mut out),
                Err(VfsError::InvalidMessageSize),
                "total_len {hostile}"
            );
        }
        // total_len shrunk by one: last chunk_len no longer matches.
        let mut m = good.clone();
        m[4..8].copy_from_slice(&199u32.to_le_bytes());
        assert_eq!(decode_data(&m, &mut out), Err(VfsError::InvalidMessageSize));
        let mut m = good.clone();
        m[8..12].copy_from_slice(&99u32.to_le_bytes());
        assert_eq!(decode_data(&m, &mut out), Err(VfsError::InvalidMessageSize), "chunk_count");
        let mut m = good.clone();
        m[12] ^= 0xFF;
        assert_eq!(decode_data(&m, &mut out), Err(VfsError::InvalidInput), "total checksum");
        let mut m = good.clone();
        m[16] = 1;
        assert_eq!(
            decode_data(&m, &mut out),
            Err(VfsError::InvalidReservedField),
            "trailer reserved"
        );

        // Hostile chunk fields: chunk 1 header frame starts at 192,
        // chunk 0 header at 64, its payload at 128.
        let mut m = good.clone();
        m[192..196].copy_from_slice(&999u32.to_le_bytes());
        assert_eq!(decode_data(&m, &mut out), Err(VfsError::InvalidInput), "chunk offset");
        let mut m = good.clone();
        m[72..76].copy_from_slice(&63u32.to_le_bytes());
        assert_eq!(
            decode_data(&m, &mut out),
            Err(VfsError::InvalidMessageSize),
            "chunk_len"
        );
        let mut m = good.clone();
        m[64 + 20] = 1;
        assert_eq!(
            decode_data(&m, &mut out),
            Err(VfsError::InvalidReservedField),
            "chunk reserved"
        );

        // Mid-stream mutations: payload byte, chunk checksum field,
        // and last-chunk padding byte are all detected.
        let mut m = good.clone();
        m[128 + 5] ^= 0xFF;
        assert_eq!(decode_data(&m, &mut out), Err(VfsError::InvalidInput), "payload byte");
        let mut m = good.clone();
        m[64 + 12] ^= 0xFF;
        assert_eq!(decode_data(&m, &mut out), Err(VfsError::InvalidInput), "chunk checksum");
        let mut m = good.clone();
        m[512 + 8] = 0xAA; // padding in chunk 3's payload frame
        assert_eq!(decode_data(&m, &mut out), Err(VfsError::InvalidInput), "padding");

        // Undersized output buffer is a typed size error.
        assert_eq!(
            decode_data(&good, &mut [0u8; 199]),
            Err(VfsError::InvalidMessageSize)
        );

        // Single-byte corruption anywhere never panics.
        for i in 0..good.len() {
            let mut m = good.clone();
            m[i] ^= 0xFF;
            let _ = decode_data(&m, &mut out);
        }
    }

    #[test]
    fn wire_data_encode_failures_write_nothing() {
        let hostile = vec![7u8; WIRE_DATA_MAX_LEN + 1];
        let mut out = vec![0xEEu8; WIRE_DATA_BUF_BYTES];
        assert_eq!(encode_data(&mut out, &hostile), Err(VfsError::InvalidMessageSize));
        assert!(out.iter().all(|&b| b == 0xEE));
        let mut small = [0xEEu8; 575];
        assert_eq!(
            encode_data(&mut small, &data_pattern(200)),
            Err(VfsError::InvalidMessageSize)
        );
        assert!(small.iter().all(|&b| b == 0xEE));
    }

    #[test]
    fn wire_data_decode_client_trailer_round_trip() {
        let payload = data_pattern(200);
        let encoded = encode_data_ok(&payload);
        assert_eq!(encoded.len(), 576); // trailer + 4 chunks x 2 frames
        assert_eq!(&encoded[0..4], &WIRE_DATA_MAGIC.to_le_bytes());
        let mut out = vec![0xEEu8; payload.len()];
        assert_eq!(decode_data(&encoded, &mut out).unwrap(), payload.len());
        assert_eq!(out, payload);
    }

    #[test]
    fn wire_data_decode_client_trailer_empty_payload() {
        let encoded = encode_data_ok(&[]);
        assert_eq!(encoded.len(), WIRE_FRAME_BYTES);
        assert_eq!(&encoded[4..8], &0u32.to_le_bytes()); // total_len
        assert_eq!(&encoded[8..12], &0u32.to_le_bytes()); // chunk_count
        let mut empty: [u8; 0] = [];
        assert_eq!(decode_data(&encoded, &mut empty).unwrap(), 0);
        let mut scratch = [0xEEu8; 4];
        assert_eq!(decode_data(&encoded, &mut scratch).unwrap(), 0);
        assert!(scratch.iter().all(|&b| b == 0xEE));
    }

    #[test]
    fn wire_data_decode_client_trailer_partial_frame_refused() {
        let good = encode_data_ok(&data_pattern(200));
        let mut out = [0u8; 200];
        for cut in [0usize, 1, 63, 65, 100, good.len() - 1] {
            assert_eq!(
                decode_data(&good[..cut], &mut out),
                Err(VfsError::InvalidMessageSize),
                "prefix of {cut} bytes"
            );
        }
    }

    #[test]
    fn wire_data_decode_client_trailer_oversize_refused() {
        let good = encode_data_ok(&data_pattern(200));
        let mut out = [0u8; 200];
        for hostile in [WIRE_DATA_MAX_LEN as u32 + 1, u32::MAX] {
            let mut m = good.clone();
            m[4..8].copy_from_slice(&hostile.to_le_bytes());
            assert_eq!(
                decode_data(&m, &mut out),
                Err(VfsError::InvalidMessageSize),
                "total_len {hostile}"
            );
        }
        // A valid trailer that exceeds the caller's output buffer
        // is likewise a typed size refusal, never a truncation.
        assert_eq!(
            decode_data(&good, &mut [0u8; 199]),
            Err(VfsError::InvalidMessageSize)
        );
    }

    fn make_data_memory() -> MockUserMemory {
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/file").unwrap();
        mem.register_readonly(0x3000, &path_pattern(256)).unwrap();
        mem.register_writable(0x2000, 512).unwrap();
        mem
    }

    /// Write each size (ascending, so the file content is always
    /// the pattern prefix), stat, then read back; returns reply
    /// renderings plus the delivered bytes per size.
    fn run_write_read_sizes<T: VfsTransport>(
        t: &mut T,
        pid: ProcessId,
        readback: &dyn Fn(&T, u32) -> Vec<u8>,
    ) -> Vec<(String, Vec<u8>)> {
        let mut out: Vec<(String, Vec<u8>)> = Vec::new();
        let mut rid = 100u64;
        let next = |rid: &mut u64| {
            *rid += 1;
            *rid
        };
        let opened = t.send_open(&OpenRequest {
            header: hdr(VfsOpcode::Open, next(&mut rid), pid, OpenRequest::payload_size()),
            path: PathRef::new(0x1000, 5),
            flags: OpenFlags::RDWR | OpenFlags::CREATE,
            mode: FileMode::new_regular(0o644),
            _pad: [0; 2],
        });
        out.push((std::format!("{:?}", opened), Vec::new()));
        let h = opened.handle;
        for size in [0usize, 5, 63, 64, 65, 200, 256] {
            let rsp = t.send_seek(&SeekRequest {
                header: hdr(VfsOpcode::Seek, next(&mut rid), pid, SeekRequest::payload_size()),
                handle: h,
                offset: 0,
                whence: SeekWhence::Set,
                _pad: [0; 7],
            });
            out.push((std::format!("{:?}", rsp), Vec::new()));
            let rsp = t.send_write(&WriteRequest {
                header: hdr(VfsOpcode::Write, next(&mut rid), pid, WriteRequest::payload_size()),
                handle: h,
                buf: BufferRef::new(0x3000, size as u32),
            });
            out.push((std::format!("{:?}", rsp), Vec::new()));
            let rsp = t.send_stat(&StatRequest {
                header: hdr(VfsOpcode::Stat, next(&mut rid), pid, StatRequest::payload_size()),
                handle: h,
            });
            out.push((std::format!("size={}", rsp.stat.size), Vec::new()));
            let rsp = t.send_seek(&SeekRequest {
                header: hdr(VfsOpcode::Seek, next(&mut rid), pid, SeekRequest::payload_size()),
                handle: h,
                offset: 0,
                whence: SeekWhence::Set,
                _pad: [0; 7],
            });
            out.push((std::format!("{:?}", rsp), Vec::new()));
            let rsp = t.send_read(&ReadRequest {
                header: hdr(VfsOpcode::Read, next(&mut rid), pid, ReadRequest::payload_size()),
                handle: h,
                buf: BufferRef::new(0x2000, 512),
            });
            let delivered = if rsp.bytes > 0 {
                readback(t, rsp.bytes as u32)
            } else {
                Vec::new()
            };
            out.push((std::format!("{:?}", rsp), delivered));
        }
        let rsp = t.send_close(&CloseRequest {
            header: hdr(VfsOpcode::Close, next(&mut rid), pid, CloseRequest::payload_size()),
            handle: h,
        });
        out.push((std::format!("{:?}", rsp), Vec::new()));
        out
    }

    #[test]
    fn wire_data_plane_write_read_identical_to_direct() {
        let pattern256 = path_pattern(256);
        let (srv_direct, pid_d) = make_server();
        let mut direct = InProcessVfsTransport::new(srv_direct, make_data_memory());
        let direct_records = run_write_read_sizes(&mut direct, pid_d, &|t, n| {
            t.memory()
                .read_path(PathRef::new(0x2000, n))
                .unwrap()
                .as_bytes()
                .to_vec()
        });

        let (srv_wire, pid_w) = make_server();
        let mut wire = WireLoopbackTransport::new(InProcessVfsTransport::new(
            srv_wire,
            make_data_memory(),
        ));
        let wire_records = run_write_read_sizes(&mut wire, pid_w, &|t, n| {
            t.inner()
                .memory()
                .read_path(PathRef::new(0x2000, n))
                .unwrap()
                .as_bytes()
                .to_vec()
        });

        assert_eq!(wire_records, direct_records);
        // The delivered bytes are the pattern prefix itself, at
        // every size — empty, partial-chunk (63), chunk-exact (64),
        // spill (65), and multi-chunk (200, 256).
        for size in [5usize, 63, 64, 65, 200, 256] {
            assert!(
                wire_records.iter().any(|(_, bytes)| bytes == &pattern256[..size]),
                "delivered bytes for size {size} must equal the pattern prefix"
            );
        }
        assert!(wire_records.iter().any(|(render, _)| render.contains("size=256")));
    }

    fn data_plane_fixture() -> (WireLoopbackTransport, ProcessId) {
        let (srv, pid) = make_server();
        let t = WireLoopbackTransport::new(InProcessVfsTransport::new(srv, make_data_memory()));
        (t, pid)
    }

    fn open_data_file(t: &mut WireLoopbackTransport, pid: ProcessId) -> VfsHandle {
        let rsp = t.send_open(&open_file_req(1, pid));
        assert!(rsp.header.result.is_ok(), "open: {:?}", rsp.header.result);
        rsp.handle
    }

    fn stat_size(t: &mut WireLoopbackTransport, pid: ProcessId, rid: u64, h: VfsHandle) -> u64 {
        let rsp = t.send_stat(&StatRequest {
            header: hdr(VfsOpcode::Stat, rid, pid, StatRequest::payload_size()),
            handle: h,
        });
        assert!(rsp.header.result.is_ok(), "stat: {:?}", rsp.header.result);
        rsp.stat.size
    }

    #[test]
    fn wire_data_plane_write_mutation_refused_before_dispatch() {
        let (mut t, pid) = data_plane_fixture();
        let h = open_data_file(&mut t, pid);
        // Mid-stream mutation: trailer frame (64) + chunk header
        // frame (64) + payload byte 10.
        t.inject_data_fault(WireDataFault::CorruptDataByte {
            offset: 128 + 10,
            xor: 0xFF,
        });
        let rsp = t.send_write(&WriteRequest {
            header: hdr(VfsOpcode::Write, 2, pid, WriteRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x3000, 200),
        });
        assert_eq!(rsp.header.result, VfsError::InvalidInput.to_result_code());
        assert_eq!(rsp.bytes, 0);
        assert_eq!(stat_size(&mut t, pid, 3, h), 0, "refused write must not dispatch");

        t.inject_data_fault(WireDataFault::TruncateData(100));
        let rsp = t.send_write(&WriteRequest {
            header: hdr(VfsOpcode::Write, 4, pid, WriteRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x3000, 200),
        });
        assert_eq!(rsp.header.result, VfsError::InvalidMessageSize.to_result_code());
        assert_eq!(stat_size(&mut t, pid, 5, h), 0);

        // Faults are one-shot: the clean write lands in full.
        let rsp = t.send_write(&WriteRequest {
            header: hdr(VfsOpcode::Write, 6, pid, WriteRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x3000, 200),
        });
        assert!(rsp.header.result.is_ok());
        assert_eq!(rsp.bytes, 200);
        assert_eq!(stat_size(&mut t, pid, 7, h), 200);
    }

    #[test]
    fn wire_data_plane_read_mutation_refused_offset_untouched() {
        let (mut t, pid) = data_plane_fixture();
        let h = open_data_file(&mut t, pid);
        let rsp = t.send_write(&WriteRequest {
            header: hdr(VfsOpcode::Write, 2, pid, WriteRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x3000, 200),
        });
        assert!(rsp.header.result.is_ok() && rsp.bytes == 200);
        let rsp = t.send_seek(&SeekRequest {
            header: hdr(VfsOpcode::Seek, 3, pid, SeekRequest::payload_size()),
            handle: h,
            offset: 0,
            whence: SeekWhence::Set,
            _pad: [0; 7],
        });
        assert!(rsp.header.result.is_ok() && rsp.offset == 0);

        t.inject_data_fault(WireDataFault::CorruptDataByte {
            offset: 128 + 10,
            xor: 0xFF,
        });
        let rsp = t.send_read(&ReadRequest {
            header: hdr(VfsOpcode::Read, 4, pid, ReadRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x2000, 512),
        });
        assert_eq!(rsp.header.result, VfsError::InvalidInput.to_result_code());
        assert_eq!(rsp.bytes, 0);
        // Refused before dispatch: the file offset never moved.
        let rsp = t.send_seek(&SeekRequest {
            header: hdr(VfsOpcode::Seek, 5, pid, SeekRequest::payload_size()),
            handle: h,
            offset: 0,
            whence: SeekWhence::Cur,
            _pad: [0; 7],
        });
        assert_eq!(rsp.offset, 0);

        // Clean read delivers the exact pattern prefix.
        let rsp = t.send_read(&ReadRequest {
            header: hdr(VfsOpcode::Read, 6, pid, ReadRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x2000, 512),
        });
        assert!(rsp.header.result.is_ok() && rsp.bytes == 200);
        let delivered = t
            .inner()
            .memory()
            .read_path(PathRef::new(0x2000, 200))
            .unwrap()
            .as_bytes()
            .to_vec();
        assert_eq!(delivered, path_pattern(200));
    }

    // -- full-stack host E2E (Lane 1 Wave-11) --------------------------------
    //
    // One scenario composing every host layer over a synthetic D1 image:
    // `VfsClient -> WireLoopbackTransport -> InProcessVfsTransport ->
    // VfsServer` (MockFsDriver/InMemoryMockFs, the only driver the server
    // registers) seeded *from* the D1 image, plus a direct
    // `VfsClient -> BlockVfsTransport` stack over the same image sectors.
    // Production has no server->block driver adapter (`BlockVfsTransport`
    // is a standalone read-only `VfsTransport`), so the D1 image is the
    // shared persistence medium: the server stack is seeded from it and
    // the final server state is serialized back to a fresh image (test
    // code only, no production writer exists) for the reopen legs.
    // File payloads are single-component path-shaped bytes because mock
    // memory has no writable-region readback; `read_path` is the readback
    // (same trick as the data-plane tests above).

    use crate::block_transport::{BlockVfsTransport, D1_SECTOR_SIZE};
    use crate::ipc::VFS_DIRENT_NAME_MAX;
    use std::cell::RefCell;
    use std::rc::Rc;

    const E2E_HELLO: &[u8] = b"/seeded-hello-from-d1";
    const E2E_DATA: &[u8] = b"/seeded-data-from-d1";
    const E2E_D1_MAGIC: &[u8; 8] = b"VRD1FS\0\0";
    const E2E_D1_ENTRY_SIZE: usize = 80;
    const E2E_D1_ENTRIES_OFFSET: usize = 16;

    /// Synthetic D1 image, byte-compatible with the `image()` fixtures in
    /// `block_transport` tests and `walk` tests.
    fn e2e_d1_image(files: &[(&[u8], u64, &[u8])]) -> Vec<[u8; D1_SECTOR_SIZE]> {
        let max_sector = files
            .iter()
            .map(|(_, lba, data)| *lba as usize + data.len().div_ceil(D1_SECTOR_SIZE))
            .max()
            .unwrap_or(0);
        let mut sectors = vec![[0u8; D1_SECTOR_SIZE]; core::cmp::max(1, max_sector)];
        sectors[0][0..8].copy_from_slice(E2E_D1_MAGIC);
        sectors[0][8..12].copy_from_slice(&(files.len() as u32).to_le_bytes());
        for (index, (name, lba, data)) in files.iter().enumerate() {
            let base = E2E_D1_ENTRIES_OFFSET + index * E2E_D1_ENTRY_SIZE;
            sectors[0][base..base + name.len()].copy_from_slice(name);
            sectors[0][base + 64..base + 72].copy_from_slice(&lba.to_le_bytes());
            sectors[0][base + 72..base + 80].copy_from_slice(&(data.len() as u64).to_le_bytes());
            for (offset, byte) in data.iter().copied().enumerate() {
                sectors[*lba as usize + offset / D1_SECTOR_SIZE][offset % D1_SECTOR_SIZE] = byte;
            }
        }
        sectors
    }

    /// Mock memory shared by the direct and wire stacks (identical
    /// addresses, so client requests are byte-identical on both).
    fn e2e_memory() -> MockUserMemory {
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/hello").unwrap();
        mem.register_readonly(0x1100, b"/data.txt").unwrap();
        mem.register_readonly(0x1200, b"/").unwrap();
        mem.register_readonly(0x1300, b"/created").unwrap();
        mem.register_readonly(0x1400, b"/renamed").unwrap();
        mem.register_writable(0x2000, 512).unwrap();
        mem.register_readonly(0x3000, &path_pattern(200)).unwrap();
        mem.register_readonly(0x3100, b"/PATCHPATCHPATCH").unwrap();
        mem
    }

    /// Server seeded from D1 `(name, data)` pairs, exactly as a reopened
    /// image would populate the mock filesystem.
    fn e2e_seeded_server(files: &[(&[u8], &[u8])]) -> (VfsServer, ProcessId) {
        let (mut srv, pid) = make_server();
        {
            let (_, fs) = srv.get_driver_and_fs_mut(FsDriverId(10)).unwrap();
            for (name, data) in files {
                let path = np(&std::format!("/{}", std::str::from_utf8(name).unwrap()));
                fs.create_file(
                    &path,
                    FileMode::new_regular(0o644),
                    data,
                    SYSTEM_PRINCIPAL_ID,
                    SYSTEM_GROUP_ID,
                )
                .unwrap();
            }
        }
        (srv, pid)
    }

    /// Read back the last read delivered into the writable region at
    /// `0x2000` (path-shaped payloads only; see module comment above).
    fn e2e_readback(memory: &MockUserMemory, n: u32) -> Vec<u8> {
        if n == 0 {
            return Vec::new();
        }
        memory
            .read_path(PathRef::new(0x2000, n))
            .unwrap()
            .as_bytes()
            .to_vec()
    }

    /// Open the mock-memory root, drain `readdir`, and encode every entry
    /// as `name \0 size:u64le type:u8` for byte-level comparison.
    fn e2e_collect_root<T: VfsTransport>(client: &mut VfsClient<T>) -> (Vec<u8>, usize) {
        let fd = client
            .open(
                PathRef::new(0x1200, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();
        let mut encoded: Vec<u8> = Vec::new();
        let mut count = 0usize;
        while let Some(entry) = client.readdir(fd).unwrap() {
            // Exact, never min-truncated: `client.readdir` does not
            // bounds-check `name_len` (the walker owns that), so a
            // corrupt oversized length must fail here loudly.
            let name_len = entry.name_len as usize;
            assert!(
                name_len <= VFS_DIRENT_NAME_MAX,
                "readdir entry name_len {name_len} exceeds dirent max"
            );
            encoded.extend_from_slice(&entry.name[..name_len]);
            encoded.push(0);
            encoded.extend_from_slice(&entry.size.to_le_bytes());
            encoded.push(entry.file_type.raw());
            count += 1;
        }
        client.close(fd).unwrap();
        (encoded, count)
    }

    /// The shared scenario: seeded open/read/seek/stat, create + write +
    /// patch, readdir, rename, unlink, and gone-file error identity.
    /// Returns `(label=outcome, delivered_bytes)` records in order.
    fn e2e_run_scenario<T: VfsTransport>(
        client: &mut VfsClient<T>,
        readback: &dyn Fn(&T, u32) -> Vec<u8>,
    ) -> Vec<(String, Vec<u8>)> {
        let mut records: Vec<(String, Vec<u8>)> = Vec::new();
        macro_rules! rec {
            ($label:expr, $value:expr) => {
                records.push((std::format!("{}={:?}", $label, $value), Vec::new()))
            };
        }
        macro_rules! rec_read {
            ($label:expr, $fd:expr, $len:expr) => {{
                let n = client
                    .read($fd, BufferRef::new(0x2000, $len as u32))
                    .unwrap();
                let bytes = readback(client.transport_mut(), n);
                records.push((std::format!("{}={}", $label, n), bytes));
            }};
        }

        // Seeded file: open RDWR, stat, seek/read windows, close.
        let opened = client.open(
            PathRef::new(0x1000, 6),
            OpenFlags::RDWR,
            FileMode::new_regular(0o644),
        );
        rec!("open_hello", opened);
        let fd = opened.unwrap();
        rec!("stat_hello", client.stat(fd).unwrap());
        rec!(
            "seek_hello_set0",
            client.seek(fd, 0, SeekWhence::Set).unwrap()
        );
        rec_read!("read_hello", fd, 512);
        rec!(
            "seek_hello_set3",
            client.seek(fd, 3, SeekWhence::Set).unwrap()
        );
        rec_read!("read_hello_mid", fd, 10);
        rec!(
            "seek_hello_endm4",
            client.seek(fd, -4, SeekWhence::End).unwrap()
        );
        rec_read!("read_hello_tail", fd, 4);
        rec!("close_hello", client.close(fd));

        // Create, write 200 pattern bytes (3 data chunks), patch at 10.
        let created = client.create(
            PathRef::new(0x1300, 8),
            OpenFlags::RDWR | OpenFlags::CREATE,
            FileMode::new_regular(0o644),
        );
        rec!("create_created", created);
        let fd = created.unwrap();
        let written = client.write(fd, BufferRef::new(0x3000, 200));
        rec!("write_created_200", written);
        written.unwrap();
        rec!("stat_created", client.stat(fd).unwrap());
        rec!(
            "seek_created_set0",
            client.seek(fd, 0, SeekWhence::Set).unwrap()
        );
        rec_read!("read_created", fd, 512);
        rec!(
            "seek_created_set10",
            client.seek(fd, 10, SeekWhence::Set).unwrap()
        );
        let patched = client.write(fd, BufferRef::new(0x3100, 16));
        rec!("write_created_patch", patched);
        patched.unwrap();
        rec!(
            "seek_created_set0b",
            client.seek(fd, 0, SeekWhence::Set).unwrap()
        );
        rec_read!("read_created_patched", fd, 512);
        rec!("close_created", client.close(fd));

        // Readdir must list seeded files plus the created file.
        let (listing, count) = e2e_collect_root(client);
        records.push((std::format!("readdir1_count={count}"), listing));

        // Rename created -> renamed, verify content, old name is gone.
        rec!(
            "rename_created",
            client.rename(PathRef::new(0x1300, 8), PathRef::new(0x1400, 8))
        );
        let renamed = client.open(
            PathRef::new(0x1400, 8),
            OpenFlags::RDWR,
            FileMode::new_regular(0o644),
        );
        rec!("open_renamed", renamed);
        let fd = renamed.unwrap();
        rec!("stat_renamed", client.stat(fd).unwrap());
        rec!(
            "seek_renamed_set0",
            client.seek(fd, 0, SeekWhence::Set).unwrap()
        );
        rec_read!("read_renamed", fd, 512);
        rec!("close_renamed", client.close(fd));
        rec!(
            "open_created_gone",
            client.open(
                PathRef::new(0x1300, 8),
                OpenFlags::RDONLY,
                FileMode::empty()
            )
        );

        // Unlink a seeded file; it must be gone from open and readdir.
        rec!("unlink_data", client.unlink(PathRef::new(0x1100, 9)));
        rec!(
            "open_data_gone",
            client.open(
                PathRef::new(0x1100, 9),
                OpenFlags::RDONLY,
                FileMode::empty()
            )
        );
        let (listing, count) = e2e_collect_root(client);
        records.push((std::format!("readdir2_count={count}"), listing));
        rec!("fd_count_end", client.open_fd_count());
        records
    }

    /// Snapshot the wire server's live root files as `(name, bytes)` in
    /// directory order, read straight from its mock filesystem.
    fn e2e_snapshot(client: &mut VfsClient<WireLoopbackTransport>) -> Vec<(Vec<u8>, Vec<u8>)> {
        let server = client.transport_mut().inner().server();
        let (_, fs) = server.get_driver_and_fs(FsDriverId(10)).unwrap();
        let root = fs.lookup(&np("/")).unwrap();
        let mut out: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        let mut index = 0u32;
        while let Some(entry) = fs.read_dir_entry(root, index).unwrap() {
            index += 1;
            if entry.file_type != FileType::File {
                continue;
            }
            let name_len = entry.name_len as usize;
            assert!(
                name_len <= VFS_DIRENT_NAME_MAX,
                "fs entry name_len {name_len} exceeds dirent max"
            );
            let name = entry.name[..name_len].to_vec();
            let path = np(&std::format!("/{}", std::str::from_utf8(&name).unwrap()));
            let id = fs.lookup(&path).unwrap();
            let mut buf = vec![0u8; entry.size as usize];
            let got = fs.read_data(id, 0, &mut buf).unwrap();
            buf.truncate(got as usize);
            out.push((name, buf));
        }
        out
    }

    fn e2e_record<'a>(records: &'a [(String, Vec<u8>)], label: &str) -> (&'a str, &'a [u8]) {
        let (render, bytes) = records
            .iter()
            .find(|(render, _)| render.starts_with(label))
            .unwrap_or_else(|| panic!("missing record {label}"));
        (render.as_str(), bytes.as_slice())
    }

    #[test]
    fn wire_full_stack_d1_image_scenario() {
        let seed_files: Vec<(&[u8], &[u8])> = vec![(b"hello", E2E_HELLO), (b"data.txt", E2E_DATA)];
        let sectors = e2e_d1_image(&[(b"hello", 1, E2E_HELLO), (b"data.txt", 2, E2E_DATA)]);

        // Direct in-process dispatch over the seeded server.
        let (srv_direct, pid_direct) = e2e_seeded_server(&seed_files);
        let mut direct_client = VfsClient::new(
            pid_direct,
            InProcessVfsTransport::new(srv_direct, e2e_memory()),
        );
        let direct_records =
            e2e_run_scenario(&mut direct_client, &|t, n| e2e_readback(t.memory(), n));
        drop(direct_client);

        // The same scenario through the wire loopback, over a server
        // seeded from the same D1 image.
        let (srv_wire, pid_wire) = e2e_seeded_server(&seed_files);
        let mut wire_client = VfsClient::new(
            pid_wire,
            WireLoopbackTransport::new(InProcessVfsTransport::new(srv_wire, e2e_memory())),
        );
        let wire_records = e2e_run_scenario(&mut wire_client, &|t: &WireLoopbackTransport, n| {
            e2e_readback(t.inner().memory(), n)
        });

        assert_eq!(
            wire_records, direct_records,
            "wire stack must be byte-identical to direct dispatch"
        );
        // Non-vacuous expectations on the wire records themselves.
        let mut patched_expected = path_pattern(200);
        patched_expected[10..26].copy_from_slice(b"/PATCHPATCHPATCH");
        assert_eq!(e2e_record(&wire_records, "read_hello=").1, E2E_HELLO);
        assert_eq!(
            e2e_record(&wire_records, "read_hello_mid=").1,
            &E2E_HELLO[3..13]
        );
        assert_eq!(
            e2e_record(&wire_records, "read_hello_tail=").1,
            &E2E_HELLO[E2E_HELLO.len() - 4..]
        );
        assert_eq!(
            e2e_record(&wire_records, "read_created=").1,
            path_pattern(200).as_slice()
        );
        assert_eq!(
            e2e_record(&wire_records, "read_created_patched=").1,
            patched_expected.as_slice()
        );
        assert_eq!(
            e2e_record(&wire_records, "read_renamed=").1,
            patched_expected.as_slice()
        );
        assert!(e2e_record(&wire_records, "stat_created=")
            .0
            .contains("size: 200"));
        assert!(e2e_record(&wire_records, "readdir1_count=")
            .0
            .contains("=3"));
        assert!(e2e_record(&wire_records, "readdir2_count=")
            .0
            .contains("=2"));
        assert!(e2e_record(&wire_records, "open_created_gone=")
            .0
            .contains("NotFound"));
        assert!(e2e_record(&wire_records, "open_data_gone=")
            .0
            .contains("NotFound"));
        assert!(e2e_record(&wire_records, "rename_created=")
            .0
            .contains("Ok(())"));
        assert!(e2e_record(&wire_records, "unlink_data=")
            .0
            .contains("Ok(())"));
        assert!(e2e_record(&wire_records, "fd_count_end=").0.contains("=0"));
        // Direct block stack over the same D1 sectors: seeded reads must
        // match the image bytes, and every mutating op must refuse
        // ReadOnly (the production D1 transport has no writer).
        let shared = Rc::new(RefCell::new(sectors.clone()));
        let block_transport = {
            let shared = shared.clone();
            BlockVfsTransport::new(move |lba, output| {
                let sectors = shared.borrow();
                let source = sectors.get(lba as usize).ok_or(VfsError::IoError)?;
                output.copy_from_slice(source);
                Ok(())
            })
            .unwrap()
        };
        let mut block_client = VfsClient::new(ProcessId::new(7), block_transport);
        let hello_path = b"/hello";
        let data_path = b"/data.txt";
        let root_path = b"/";
        let created_path = b"/created";
        let renamed_path = b"/renamed";
        let hello_ref = PathRef::new(hello_path.as_ptr() as u64, hello_path.len() as u32);
        let fd = block_client
            .open(hello_ref, OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        let st = block_client.stat(fd).unwrap();
        assert_eq!(st.size, E2E_HELLO.len() as u64);
        assert_eq!(st.file_type, FileType::File);
        let mut buf = [0u8; 64];
        assert_eq!(block_client.seek(fd, 3, SeekWhence::Set).unwrap(), 3);
        let n = block_client
            .read(fd, BufferRef::new(buf.as_mut_ptr() as u64, 10))
            .unwrap();
        assert_eq!(&buf[..n as usize], &E2E_HELLO[3..13]);
        assert_eq!(
            block_client.seek(fd, -4, SeekWhence::End).unwrap(),
            (E2E_HELLO.len() - 4) as u64
        );
        let n = block_client
            .read(fd, BufferRef::new(buf.as_mut_ptr() as u64, 4))
            .unwrap();
        assert_eq!(&buf[..n as usize], &E2E_HELLO[E2E_HELLO.len() - 4..]);
        assert_eq!(
            block_client.open(hello_ref, OpenFlags::RDWR, FileMode::empty()),
            Err(VfsError::ReadOnly)
        );
        assert_eq!(
            block_client.create(
                PathRef::new(created_path.as_ptr() as u64, created_path.len() as u32),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            ),
            Err(VfsError::ReadOnly)
        );
        assert_eq!(
            block_client.mkdir(
                PathRef::new(created_path.as_ptr() as u64, created_path.len() as u32),
                FileMode::new_directory(0o755),
            ),
            Err(VfsError::ReadOnly)
        );
        assert_eq!(
            block_client.rename(
                hello_ref,
                PathRef::new(renamed_path.as_ptr() as u64, renamed_path.len() as u32),
            ),
            Err(VfsError::ReadOnly)
        );
        assert_eq!(
            block_client.unlink(PathRef::new(
                data_path.as_ptr() as u64,
                data_path.len() as u32
            )),
            Err(VfsError::ReadOnly)
        );
        block_client.close(fd).unwrap();
        let root_fd = block_client
            .open(
                PathRef::new(root_path.as_ptr() as u64, root_path.len() as u32),
                OpenFlags::READ | OpenFlags::DIRECTORY,
                FileMode::empty(),
            )
            .unwrap();
        let mut listing: Vec<(Vec<u8>, u64)> = Vec::new();
        while let Some(entry) = block_client.readdir(root_fd).unwrap() {
            let name_len = entry.name_len as usize;
            assert!(
                name_len <= VFS_DIRENT_NAME_MAX,
                "block readdir entry name_len {name_len} exceeds dirent max"
            );
            listing.push((entry.name[..name_len].to_vec(), entry.size));
        }
        block_client.close(root_fd).unwrap();
        assert_eq!(
            listing,
            vec![
                (b"hello".to_vec(), E2E_HELLO.len() as u64),
                (b"data.txt".to_vec(), E2E_DATA.len() as u64),
            ]
        );
        drop(block_client);

        // Persistence: snapshot the wire server's final state, serialize
        // it to a fresh D1 image (test-only writer; production D1 is
        // read-only), drop the whole wire stack, and reopen the image.
        let snapshot = e2e_snapshot(&mut wire_client);
        assert_eq!(
            snapshot,
            vec![
                (b"hello".to_vec(), E2E_HELLO.to_vec()),
                (b"renamed".to_vec(), patched_expected.clone()),
            ]
        );
        let mut owned_files: Vec<(Vec<u8>, u64, Vec<u8>)> = Vec::new();
        let mut next_lba = 1u64;
        for (name, data) in &snapshot {
            owned_files.push((name.clone(), next_lba, data.clone()));
            let advance = (data.len() as u64).div_ceil(D1_SECTOR_SIZE as u64);
            next_lba += if advance == 0 { 1 } else { advance };
        }
        let image_refs: Vec<(&[u8], u64, &[u8])> = owned_files
            .iter()
            .map(|(name, lba, data)| (name.as_slice(), *lba, data.as_slice()))
            .collect();
        let image2 = e2e_d1_image(&image_refs);
        drop(wire_client);

        // Reopen over image2 through the block stack: bytes survive.
        let shared2 = Rc::new(RefCell::new(image2.clone()));
        let block2 = {
            let shared2 = shared2.clone();
            BlockVfsTransport::new(move |lba, output| {
                let sectors = shared2.borrow();
                let source = sectors.get(lba as usize).ok_or(VfsError::IoError)?;
                output.copy_from_slice(source);
                Ok(())
            })
            .unwrap()
        };
        let mut block2_client = VfsClient::new(ProcessId::new(7), block2);
        let mut buf2 = [0u8; 256];
        let fd = block2_client
            .open(hello_ref, OpenFlags::RDONLY, FileMode::empty())
            .unwrap();
        let n = block2_client
            .read(fd, BufferRef::new(buf2.as_mut_ptr() as u64, 256))
            .unwrap();
        assert_eq!(&buf2[..n as usize], E2E_HELLO);
        block2_client.close(fd).unwrap();
        let fd = block2_client
            .open(
                PathRef::new(renamed_path.as_ptr() as u64, renamed_path.len() as u32),
                OpenFlags::RDONLY,
                FileMode::empty(),
            )
            .unwrap();
        assert_eq!(block2_client.stat(fd).unwrap().size, 200);
        let n = block2_client
            .read(fd, BufferRef::new(buf2.as_mut_ptr() as u64, 256))
            .unwrap();
        assert_eq!(&buf2[..n as usize], patched_expected.as_slice());
        block2_client.close(fd).unwrap();
        drop(block2_client);

        // Reopen over image2 through a fresh wire stack, then hostile
        // mid-stack corruption at the data-plane layer: the write must
        // be refused before server application (size and offset and
        // existing bytes all unchanged).
        let seed2: Vec<(&[u8], &[u8])> = snapshot
            .iter()
            .map(|(name, data)| (name.as_slice(), data.as_slice()))
            .collect();
        let (srv2, pid2) = e2e_seeded_server(&seed2);
        let mut client2 = VfsClient::new(
            pid2,
            WireLoopbackTransport::new(InProcessVfsTransport::new(srv2, e2e_memory())),
        );
        let fd = client2
            .open(
                PathRef::new(0x1400, 8),
                OpenFlags::RDWR,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        assert_eq!(client2.stat(fd).unwrap().size, 200);
        assert_eq!(client2.seek(fd, 200, SeekWhence::Set).unwrap(), 200);
        client2
            .transport_mut()
            .inject_data_fault(WireDataFault::CorruptDataByte {
                offset: 128 + 10,
                xor: 0xFF,
            });
        assert_eq!(
            client2.write(fd, BufferRef::new(0x3000, 50)),
            Err(VfsError::InvalidInput)
        );
        assert_eq!(client2.stat(fd).unwrap().size, 200);
        assert_eq!(client2.seek(fd, 0, SeekWhence::Cur).unwrap(), 200);
        assert_eq!(client2.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        let n = client2.read(fd, BufferRef::new(0x2000, 512)).unwrap();
        assert_eq!(
            e2e_readback(client2.transport_mut().inner().memory(), n),
            patched_expected
        );
        // The fault is one-shot: a clean append lands in full.
        assert_eq!(client2.seek(fd, 200, SeekWhence::Set).unwrap(), 200);
        assert_eq!(client2.write(fd, BufferRef::new(0x3100, 5)).unwrap(), 5);
        assert_eq!(client2.stat(fd).unwrap().size, 205);
        assert_eq!(client2.seek(fd, 195, SeekWhence::Set).unwrap(), 195);
        let n = client2.read(fd, BufferRef::new(0x2000, 10)).unwrap();
        let mut tail_expected = patched_expected[195..].to_vec();
        tail_expected.extend_from_slice(b"/PATC");
        assert_eq!(
            e2e_readback(client2.transport_mut().inner().memory(), n),
            tail_expected
        );
        client2.close(fd).unwrap();
        assert_eq!(client2.open_fd_count(), 0);
    }

    // -- server -- block-driver composition (Lane 1 Wave-12) ----------------
    //
    // The Wave-11 scenario above documented the missing production
    // chain: `VfsServer` registered only mock drivers and
    // `BlockVfsTransport` was a standalone read-only transport, so
    // persistence needed a test-only serializer. The chain now
    // exists through `VfsServer::register_block_driver` /
    // `D1BlockDriver`: the server seeds its filesystem from the
    // D1 sectors at registration and the block-backed driver
    // flushes every accepted mutation back to those sectors before
    // returning. The scenario below drives `VfsClient ->
    // WireLoopbackTransport -> InProcessVfsTransport -> VfsServer
    // -> D1BlockDriver` over one sector image, inspects the
    // driver's sectors directly, extracts them, and reopens the
    // same sectors on a fresh server stack. No serializer is
    // involved in either direction.

    /// Server setup identical to `make_server`, except driver 10 is
    /// registered block-backed over `image` instead of mock-empty.
    fn e2e_block_server(image: Vec<[u8; D1_SECTOR_SIZE]>) -> (VfsServer, ProcessId) {
        let mut srv = VfsServer::new();
        let pid = ProcessId::new(1);
        let ns_id = srv.create_namespace(np("/"), NamespaceFlags::NONE).unwrap();
        srv.bind_process_to_namespace(pid, ns_id).unwrap();
        srv.register_block_driver(FsDriverId(10), image).unwrap();
        srv.mount_in_namespace(ns_id, np("/"), FsDriverId(10), MountFlags::empty())
            .unwrap();
        srv.bind_process_credentials(
            pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();
        (srv, pid)
    }

    /// Test-side *inspection* of one superblock entry by name:
    /// `(lba_start, byte_len)`. Reads only; persistence never passes
    /// through here.
    fn e2e_sector_entry(
        sectors: &[[u8; D1_SECTOR_SIZE]],
        name: &[u8],
    ) -> Option<(u64, u64)> {
        let count = u32::from_le_bytes(sectors[0][8..12].try_into().unwrap()) as usize;
        for index in 0..count {
            let base = E2E_D1_ENTRIES_OFFSET + index * E2E_D1_ENTRY_SIZE;
            let raw = &sectors[0][base..base + 64];
            let name_len = raw.iter().position(|&b| b == 0).unwrap_or(64);
            if &raw[..name_len] == name {
                let lba = u64::from_le_bytes(sectors[0][base + 64..base + 72].try_into().unwrap());
                let len =
                    u64::from_le_bytes(sectors[0][base + 72..base + 80].try_into().unwrap());
                return Some((lba, len));
            }
        }
        None
    }

    #[test]
    fn wire_server_block_driver_d1_create_write_reopen() {
        let image = e2e_d1_image(&[(b"hello", 1, E2E_HELLO), (b"data.txt", 2, E2E_DATA)]);

        let mut mem = e2e_memory();
        mem.register_readonly(0x3200, b"/newdir").unwrap();
        let (srv, pid) = e2e_block_server(image);
        assert!(srv.block_driver_image(FsDriverId(10)).is_some());
        let mut client = VfsClient::new(
            pid,
            WireLoopbackTransport::new(InProcessVfsTransport::new(srv, mem)),
        );
        let readback = |client: &mut VfsClient<WireLoopbackTransport>, n: u32| {
            e2e_readback(client.transport_mut().inner().memory(), n)
        };

        // Seeded sectors are served through the whole chain.
        let fd = client
            .open(
                PathRef::new(0x1000, 6),
                OpenFlags::RDWR,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        assert_eq!(client.stat(fd).unwrap().size, E2E_HELLO.len() as u64);
        let n = client.read(fd, BufferRef::new(0x2000, 512)).unwrap();
        assert_eq!(readback(&mut client, n), E2E_HELLO);
        client.close(fd).unwrap();

        // Create + write through wire -> server -> block driver.
        let fd = client
            .create(
                PathRef::new(0x1300, 8),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        assert_eq!(client.write(fd, BufferRef::new(0x3000, 200)).unwrap(), 200);
        assert_eq!(client.stat(fd).unwrap().size, 200);
        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        let n = client.read(fd, BufferRef::new(0x2000, 512)).unwrap();
        assert_eq!(readback(&mut client, n), path_pattern(200));
        client.close(fd).unwrap();

        // The driver's own sectors carry the write (the write above
        // already flushed; no serializer ran since).
        {
            let sectors = client
                .transport_mut()
                .inner()
                .server()
                .block_driver_image(FsDriverId(10))
                .unwrap();
            let (lba, len) = e2e_sector_entry(sectors, b"created").unwrap();
            assert_eq!(len, 200);
            assert_eq!(&sectors[lba as usize][..200], path_pattern(200).as_slice());
            assert!(e2e_sector_entry(sectors, b"hello").is_some());
            assert!(e2e_sector_entry(sectors, b"data.txt").is_some());
        }

        // Rename and unlink flush through the same chain.
        client
            .rename(PathRef::new(0x1300, 8), PathRef::new(0x1400, 8))
            .unwrap();
        client.unlink(PathRef::new(0x1100, 9)).unwrap();

        // A subdirectory is not representable in the D1 format: the
        // flush refuses before touching any sector.
        assert_eq!(
            client.mkdir(PathRef::new(0x3200, 7), FileMode::new_directory(0o755)),
            Err(VfsError::Unsupported)
        );
        {
            let sectors = client
                .transport_mut()
                .inner()
                .server()
                .block_driver_image(FsDriverId(10))
                .unwrap();
            assert!(e2e_sector_entry(sectors, b"renamed").is_some());
            assert!(e2e_sector_entry(sectors, b"created").is_none());
            assert!(e2e_sector_entry(sectors, b"data.txt").is_none());
            assert!(e2e_sector_entry(sectors, b"newdir").is_none());
        }
        assert_eq!(client.open_fd_count(), 0);

        // Extract the driver's sector image and drop the whole
        // first stack.
        let image = client
            .transport_mut()
            .inner_mut()
            .server_mut()
            .take_block_driver_image(FsDriverId(10))
            .unwrap();
        drop(client);

        // Reopen: a fresh server + wire stack over the SAME sectors
        // recovers exactly the flushed state.
        let (srv2, pid2) = e2e_block_server(image.clone());
        let mut client2 = VfsClient::new(
            pid2,
            WireLoopbackTransport::new(InProcessVfsTransport::new(srv2, e2e_memory())),
        );

        let fd = client2
            .open(
                PathRef::new(0x1400, 8),
                OpenFlags::RDONLY,
                FileMode::empty(),
            )
            .unwrap();
        assert_eq!(client2.stat(fd).unwrap().size, 200);
        let n = client2.read(fd, BufferRef::new(0x2000, 512)).unwrap();
        assert_eq!(
            e2e_readback(client2.transport_mut().inner().memory(), n),
            path_pattern(200)
        );
        client2.close(fd).unwrap();

        let fd = client2
            .open(
                PathRef::new(0x1000, 6),
                OpenFlags::RDONLY,
                FileMode::empty(),
            )
            .unwrap();
        let n = client2.read(fd, BufferRef::new(0x2000, 512)).unwrap();
        assert_eq!(
            e2e_readback(client2.transport_mut().inner().memory(), n),
            E2E_HELLO
        );
        client2.close(fd).unwrap();

        assert_eq!(
            client2.open(
                PathRef::new(0x1300, 8),
                OpenFlags::RDONLY,
                FileMode::empty()
            ),
            Err(VfsError::NotFound)
        );
        assert_eq!(
            client2.open(
                PathRef::new(0x1100, 9),
                OpenFlags::RDONLY,
                FileMode::empty()
            ),
            Err(VfsError::NotFound)
        );

        let (listing, count) = e2e_collect_root(&mut client2);
        assert_eq!(count, 2);
        assert!(listing.windows(5).any(|w| w == b"hello"));
        assert!(listing.windows(7).any(|w| w == b"renamed"));
        drop(client2);

        // The same sectors also read back through the standalone
        // read-only block transport.
        let block_transport =
            BlockVfsTransport::new(move |lba, output| {
                let source = image.get(lba as usize).ok_or(VfsError::IoError)?;
                output.copy_from_slice(source);
                Ok(())
            })
            .unwrap();
        let mut block_client = VfsClient::new(ProcessId::new(7), block_transport);
        let renamed_path = b"/renamed";
        let fd = block_client
            .open(
                PathRef::new(renamed_path.as_ptr() as u64, renamed_path.len() as u32),
                OpenFlags::RDONLY,
                FileMode::empty(),
            )
            .unwrap();
        let mut buf = [0u8; 256];
        let n = block_client
            .read(fd, BufferRef::new(buf.as_mut_ptr() as u64, 256))
            .unwrap();
        assert_eq!(&buf[..n as usize], path_pattern(200).as_slice());
        block_client.close(fd).unwrap();
    }

    /// Lifted-cap end-to-end chain: 300 B, 1000 B, and 4096 B files
    /// seed from D1 sectors, read and write through
    /// `client -> wire -> server -> D1BlockDriver` byte-identically,
    /// flush into the sectors, and survive a reopen on a fresh
    /// stack over the same sectors. Payloads are valid paths
    /// (63-byte components) so the writable-region readback via
    /// `read_path` works at every size; each size is a prefix of
    /// the 4096-byte pattern.
    #[test]
    fn wire_server_block_driver_large_files_300_1000_4096_reopen() {
        fn chain_pattern(n: usize) -> Vec<u8> {
            (0..n)
                .map(|i| {
                    if i % 64 == 0 {
                        b'/'
                    } else {
                        b'a' + ((i / 64 + i % 64) % 26) as u8
                    }
                })
                .collect()
        }
        assert_eq!(VFS_MOCK_MAX_FILE_SIZE, 4096);
        assert_eq!(VFS_MOCK_MAX_FILE_SIZE, WIRE_DATA_MAX_LEN);
        assert_eq!(WIRE_DATA_MAX_LEN, crate::memory::VFS_MAX_MOCK_REGION_SIZE);
        assert_eq!(WIRE_DATA_BUF_BYTES, 8256);

        let d300 = chain_pattern(300);
        let d1000 = chain_pattern(1000);
        let d4096 = chain_pattern(4096);
        let image = e2e_d1_image(&[
            (b"f300", 1, &d300),
            (b"f1000", 2, &d1000),
            (b"f4096", 4, &d4096),
        ]);

        let chain_memory = || {
            let mut mem = MockUserMemory::new();
            mem.register_readonly(0x1000, b"/f300").unwrap();
            mem.register_readonly(0x1100, b"/f1000").unwrap();
            mem.register_readonly(0x1700, b"/f4096").unwrap();
            mem.register_readonly(0x1300, b"/w300").unwrap();
            mem.register_readonly(0x1400, b"/w1000").unwrap();
            mem.register_readonly(0x1500, b"/w4096").unwrap();
            mem.register_readonly(0x1200, b"/").unwrap();
            mem.register_writable(0x2000, 4096).unwrap();
            mem.register_readonly(0x3000, &chain_pattern(4096)).unwrap();
            mem
        };

        let (srv, pid) = e2e_block_server(image);
        let mut client = VfsClient::new(
            pid,
            WireLoopbackTransport::new(InProcessVfsTransport::new(srv, chain_memory())),
        );
        let readback = |client: &mut VfsClient<WireLoopbackTransport>, n: u32| {
            client
                .transport_mut()
                .inner()
                .memory()
                .read_path(PathRef::new(0x2000, n))
                .unwrap()
                .as_bytes()
                .to_vec()
        };

        // Seeded large files read back through the whole chain.
        for (path_ptr, path_len, size) in [
            (0x1000u64, 5u32, 300usize),
            (0x1100, 6, 1000),
            (0x1700, 6, 4096),
        ] {
            let fd = client
                .open(PathRef::new(path_ptr, path_len), OpenFlags::RDONLY, FileMode::empty())
                .unwrap();
            assert_eq!(client.stat(fd).unwrap().size, size as u64);
            let n = client.read(fd, BufferRef::new(0x2000, size as u32)).unwrap();
            assert_eq!(n, size as u32);
            assert_eq!(readback(&mut client, n), chain_pattern(size));
            client.close(fd).unwrap();
        }

        // Create + write at each size through the wire data plane.
        for (path_ptr, path_len, size) in [
            (0x1300u64, 5u32, 300usize),
            (0x1400, 6, 1000),
            (0x1500, 6, 4096),
        ] {
            let fd = client
                .create(
                    PathRef::new(path_ptr, path_len),
                    OpenFlags::RDWR | OpenFlags::CREATE,
                    FileMode::new_regular(0o644),
                )
                .unwrap();
            assert_eq!(client.write(fd, BufferRef::new(0x3000, size as u32)).unwrap(), size as u32);
            assert_eq!(client.stat(fd).unwrap().size, size as u64);
            if size == 4096 {
                // A write crossing the lifted cap fails typed and
                // leaves the file untouched.
                client.seek(fd, 1, SeekWhence::Set).unwrap();
                assert_eq!(
                    client.write(fd, BufferRef::new(0x3000, 4096)),
                    Err(VfsError::FileTooLarge)
                );
                assert_eq!(client.stat(fd).unwrap().size, 4096);
            }
            assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
            let n = client.read(fd, BufferRef::new(0x2000, size as u32)).unwrap();
            assert_eq!(n, size as u32);
            assert_eq!(readback(&mut client, n), chain_pattern(size));
            client.close(fd).unwrap();
        }

        // The flushed sectors carry all six files (3 seeded + 3 written).
        {
            let sectors = client
                .transport_mut()
                .inner()
                .server()
                .block_driver_image(FsDriverId(10))
                .unwrap();
            for (name, size) in [
                (b"f300" as &[u8], 300usize),
                (b"f1000", 1000),
                (b"f4096", 4096),
                (b"w300", 300),
                (b"w1000", 1000),
                (b"w4096", 4096),
            ] {
                let (lba, len) = e2e_sector_entry(sectors, name).unwrap();
                assert_eq!(len, size as u64);
                let want = chain_pattern(size);
                for (off, byte) in want.iter().enumerate() {
                    assert_eq!(
                        sectors[lba as usize + off / D1_SECTOR_SIZE][off % D1_SECTOR_SIZE],
                        *byte
                    );
                }
            }
        }
        assert_eq!(client.open_fd_count(), 0);

        // Reopen the same sectors on a fresh wire stack: every
        // large file reads back byte-identically.
        let image = client
            .transport_mut()
            .inner_mut()
            .server_mut()
            .take_block_driver_image(FsDriverId(10))
            .unwrap();
        drop(client);
        let (srv2, pid2) = e2e_block_server(image);
        let mut client2 = VfsClient::new(
            pid2,
            WireLoopbackTransport::new(InProcessVfsTransport::new(srv2, chain_memory())),
        );
        for (path_ptr, path_len, size) in [
            (0x1000u64, 5u32, 300usize),
            (0x1100, 6, 1000),
            (0x1700, 6, 4096),
            (0x1300, 5, 300),
            (0x1400, 6, 1000),
            (0x1500, 6, 4096),
        ] {
            let fd = client2
                .open(PathRef::new(path_ptr, path_len), OpenFlags::RDONLY, FileMode::empty())
                .unwrap();
            assert_eq!(client2.stat(fd).unwrap().size, size as u64);
            let n = client2.read(fd, BufferRef::new(0x2000, size as u32)).unwrap();
            assert_eq!(n, size as u32);
            assert_eq!(readback(&mut client2, n), chain_pattern(size));
            client2.close(fd).unwrap();
        }
        let (_listing, count) = e2e_collect_root(&mut client2);
        assert_eq!(count, 6);
        assert_eq!(client2.open_fd_count(), 0);
    }

    /// 4096 boundary matrix through client -> wire -> server:
    /// exactly-cap write round-trips, crossing and past-cap writes
    /// refuse typed with bytes and offset unchanged, EOF reads empty.
    /// Layering (wave 15): a well-formed oversize (4097 B) write
    /// buffer — stageable only because test region storage exceeds
    /// the production cap — refuses `FileTooLarge` at wire staging;
    /// a genuinely uncontained 4097 B buffer still refuses
    /// `InvalidBuffer` at region validation; an oversize read
    /// buffer short-reads at the 4096 data-plane cap.
    #[test]
    fn wire_client_cap_boundary_matrix() {
        fn matrix_pattern(n: usize) -> Vec<u8> {
            (0..n)
                .map(|i| {
                    if i % 64 == 0 {
                        b'/'
                    } else {
                        b'a' + ((i / 64 + i % 64) % 26) as u8
                    }
                })
                .collect()
        }

        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/cap").unwrap();
        mem.register_writable(0x2000, 4096).unwrap();
        mem.register_readonly(0x3000, &matrix_pattern(4096)).unwrap();
        mem.register_readonly(0x3100, b"XY").unwrap();
        // Oversize staging: cfg(test) region storage (8192) exceeds
        // the 4096 production data-plane cap (see memory.rs), so a
        // well-formed 4097-byte write source and an 8192-byte read
        // sink can be registered here.  Production registration
        // still refuses both.
        mem.register_readonly(0x8000, &matrix_pattern(4097)).unwrap();
        mem.register_writable(0x9000, 8192).unwrap();
        let (srv, pid) = make_server();
        let mut client = VfsClient::new(
            pid,
            WireLoopbackTransport::new(InProcessVfsTransport::new(srv, mem)),
        );
        let readback = |client: &mut VfsClient<WireLoopbackTransport>, n: u32| {
            client
                .transport_mut()
                .inner()
                .memory()
                .read_path(PathRef::new(0x2000, n))
                .unwrap()
                .as_bytes()
                .to_vec()
        };

        // Exactly at the cap: accepted, byte-identical.
        let fd = client
            .create(
                PathRef::new(0x1000, 4),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        assert_eq!(
            client.write(fd, BufferRef::new(0x3000, 4096)).unwrap(),
            4096
        );
        assert_eq!(client.stat(fd).unwrap().size, 4096);

        // Crossing by one (seek 4095, len 2): FileTooLarge, and the
        // server-side offset does not advance.
        assert_eq!(client.seek(fd, 4095, SeekWhence::Set).unwrap(), 4095);
        assert_eq!(
            client.write(fd, BufferRef::new(0x3100, 2)),
            Err(VfsError::FileTooLarge)
        );
        assert_eq!(client.seek(fd, 0, SeekWhence::Cur).unwrap(), 4095);
        assert_eq!(client.stat(fd).unwrap().size, 4096);

        // Genuinely uncontained 4097-byte buffer (no region
        // covers 0x3000..0x3000+4097): region validation refuses
        // InvalidBuffer before dispatch; file and offset untouched.
        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        assert_eq!(
            client.write(fd, BufferRef::new(0x3000, 4097)),
            Err(VfsError::InvalidBuffer)
        );
        assert_eq!(client.seek(fd, 0, SeekWhence::Cur).unwrap(), 0);
        assert_eq!(client.stat(fd).unwrap().size, 4096);

        // Well-formed oversize write (4097 B inside the oversize
        // test region): the production wire data plane (4096)
        // refuses FileTooLarge at staging — the typed end-to-end
        // refusal through the literal chain.  Nothing is
        // dispatched or truncated; file and offset untouched.
        assert_eq!(
            client.write(fd, BufferRef::new(0x8000, 4097)),
            Err(VfsError::FileTooLarge)
        );
        assert_eq!(client.seek(fd, 0, SeekWhence::Cur).unwrap(), 0);
        assert_eq!(client.stat(fd).unwrap().size, 4096);

        // Seek beyond the cap, then write: FileTooLarge.
        assert_eq!(client.seek(fd, 5000, SeekWhence::Set).unwrap(), 5000);
        assert_eq!(
            client.write(fd, BufferRef::new(0x3100, 1)),
            Err(VfsError::FileTooLarge)
        );
        assert_eq!(client.stat(fd).unwrap().size, 4096);

        // Read at EOF returns zero bytes.
        assert_eq!(client.seek(fd, 4096, SeekWhence::Set).unwrap(), 4096);
        assert_eq!(client.read(fd, BufferRef::new(0x2000, 16)).unwrap(), 0);

        // Oversize read buffer (4097 B inside the oversize writable
        // test region): short read at the 4096 data-plane cap,
        // byte-identical prefix — reads never refuse oversize
        // buffers that validate, they return at most the cap.
        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        assert_eq!(
            client.read(fd, BufferRef::new(0x9000, 4097)).unwrap(),
            4096
        );
        assert_eq!(
            client
                .transport_mut()
                .inner()
                .memory()
                .read_path(PathRef::new(0x9000, 4096))
                .unwrap()
                .as_bytes(),
            matrix_pattern(4096).as_slice()
        );

        // Every refusal above left the file byte-identical.
        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        let n = client.read(fd, BufferRef::new(0x2000, 4096)).unwrap();
        assert_eq!(n, 4096);
        assert_eq!(readback(&mut client, n), matrix_pattern(4096));
        client.close(fd).unwrap();
        assert_eq!(client.open_fd_count(), 0);
    }

    /// Registration pins: bad images and oversize seeds refuse
    /// without leaking the driver id or pool slot, and plain mock
    /// registration on a formerly block-backed slot carries no
    /// backing (flushing it stays a no-op).
    #[test]
    fn wire_server_block_driver_registration_rollback_pins() {
        let mut bad = e2e_d1_image(&[(b"hello", 1, E2E_HELLO)]);
        bad[0][0] = b'X';
        let mut srv = VfsServer::new();
        assert_eq!(
            srv.register_block_driver(FsDriverId(10), bad).err(),
            Some(VfsError::InvalidInput)
        );
        assert!(srv.block_driver_image(FsDriverId(10)).is_none());

        let good = e2e_d1_image(&[(b"hello", 1, E2E_HELLO)]);
        srv.register_block_driver(FsDriverId(10), good.clone()).unwrap();
        assert!(srv.block_driver_image(FsDriverId(10)).is_some());
        assert_eq!(
            srv.register_block_driver(FsDriverId(10), good).err(),
            Some(VfsError::AlreadyExists)
        );

        srv.unregister_block_driver(FsDriverId(10)).unwrap();
        assert!(srv.block_driver_image(FsDriverId(10)).is_none());
        srv.register_driver(FsDriverId(10), MockFsDriver::new())
            .unwrap();
        assert_eq!(srv.flush_block_driver(FsDriverId(10)).err(), None);

        // An entry past the server filesystem's lifted 4096-byte
        // file cap refuses seeding (the standalone block transport
        // would still serve it) and rolls the registration back.
        let big = vec![b'x'; VFS_MOCK_MAX_FILE_SIZE + 1];
        let mut srv2 = VfsServer::new();
        assert_eq!(
            srv2.register_block_driver(
                FsDriverId(10),
                e2e_d1_image(&[(b"big", 1, &big)])
            )
            .err(),
            Some(VfsError::FileTooLarge)
        );
        assert!(srv2.block_driver_image(FsDriverId(10)).is_none());
        srv2.register_block_driver(
            FsDriverId(10),
            e2e_d1_image(&[(b"hello", 1, E2E_HELLO)]),
        )
        .unwrap();
        assert!(srv2.block_driver_image(FsDriverId(10)).is_some());
    }

    // -- cap boundary: direct transport pins (wave 17 sweep) ---------------
    //
    // Transport-level counterparts of `wire_client_cap_boundary_matrix`
    // above: typed `send_write`/`send_read` calls on the loopback with
    // no client layer, pinning the staging refusal (result code +
    // zero bytes, file and offset unchanged) and the peek-path
    // short-read counts at the staging site.  The wave-17 sweep of
    // every remaining `min(buf.len, CAP)` / temp copy in this file
    // found the `send_write` snapshot guard (wave 15) and the
    // `peek_read_bytes` clamp both honest — the peeked count is
    // re-delivered by the inner dispatch with the count returned —
    // plus the small-file remainder leg the cap-sized-file matrix
    // leg cannot distinguish from a blind cap clamp.

    fn cap_boundary_pattern(n: usize) -> Vec<u8> {
        (0..n)
            .map(|i| {
                if i % 64 == 0 {
                    b'/'
                } else {
                    b'a' + ((i / 64 + i % 64) % 26) as u8
                }
            })
            .collect()
    }

    fn cap_boundary_direct_wire() -> (WireLoopbackTransport, ProcessId, VfsHandle) {
        let (srv, pid) = make_server();
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/cap").unwrap();
        mem.register_writable(0x2000, 4096).unwrap();
        mem.register_readonly(0x3000, &cap_boundary_pattern(4096))
            .unwrap();
        mem.register_readonly(0x8000, &cap_boundary_pattern(4097))
            .unwrap();
        mem.register_writable(0x9000, 8192).unwrap();
        let mut t = WireLoopbackTransport::new(InProcessVfsTransport::new(srv, mem));
        let opened = t.send_open(&OpenRequest {
            header: hdr(VfsOpcode::Open, 100, pid, OpenRequest::payload_size()),
            path: PathRef::new(0x1000, 4),
            flags: OpenFlags::RDWR | OpenFlags::CREATE,
            mode: FileMode::new_regular(0o644),
            _pad: [0; 2],
        });
        assert!(opened.header.result.is_ok());
        assert_ne!(opened.handle, VfsHandle::INVALID);
        (t, pid, opened.handle)
    }

    fn cap_seek_wire(
        t: &mut WireLoopbackTransport,
        pid: ProcessId,
        h: VfsHandle,
        rid: u64,
        offset: i64,
        whence: SeekWhence,
    ) -> i64 {
        let rsp = t.send_seek(&SeekRequest {
            header: hdr(VfsOpcode::Seek, rid, pid, SeekRequest::payload_size()),
            handle: h,
            offset,
            whence,
            _pad: [0; 7],
        });
        assert!(rsp.header.result.is_ok());
        rsp.offset
    }

    #[test]
    fn wire_cap_boundary_direct_oversize_write_refuses_typed_zero_bytes() {
        let (mut t, pid, h) = cap_boundary_direct_wire();
        // Well-formed contained oversize write (4097 B inside the
        // oversize test region): refused typed at wire staging,
        // zero bytes, nothing dispatched or truncated.
        let rsp = t.send_write(&WriteRequest {
            header: hdr(VfsOpcode::Write, 200, pid, WriteRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x8000, 4097),
        });
        assert_eq!(rsp.header.result, VfsError::FileTooLarge.to_result_code());
        assert_eq!(rsp.bytes, 0);
        let stat = t.send_stat(&StatRequest {
            header: hdr(VfsOpcode::Stat, 201, pid, StatRequest::payload_size()),
            handle: h,
        });
        assert!(stat.header.result.is_ok());
        assert_eq!(stat.stat.size, 0);
        assert_eq!(cap_seek_wire(&mut t, pid, h, 202, 0, SeekWhence::Cur), 0);
    }

    #[test]
    fn wire_cap_boundary_direct_oversize_read_short_reads_4096() {
        let (mut t, pid, h) = cap_boundary_direct_wire();
        // Exact-cap write is accepted byte-identical.
        let w = t.send_write(&WriteRequest {
            header: hdr(VfsOpcode::Write, 210, pid, WriteRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x3000, 4096),
        });
        assert!(w.header.result.is_ok());
        assert_eq!(w.bytes, 4096);
        assert_eq!(cap_seek_wire(&mut t, pid, h, 211, 0, SeekWhence::Set), 0);
        // Oversize read buffer through the peek data plane: short
        // read at the cap with the count returned; the peek restores
        // the offset before dispatch, so the delivered range starts
        // at the pre-read offset.
        let r = t.send_read(&ReadRequest {
            header: hdr(VfsOpcode::Read, 212, pid, ReadRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x9000, 4097),
        });
        assert!(r.header.result.is_ok());
        assert_eq!(r.bytes, 4096);
        let np = t
            .inner()
            .memory()
            .read_path(PathRef::new(0x9000, 4096))
            .unwrap();
        assert_eq!(np.as_bytes(), cap_boundary_pattern(4096).as_slice());
        assert_eq!(cap_seek_wire(&mut t, pid, h, 213, 0, SeekWhence::Cur), 4096);
        // At EOF the next oversize read returns zero, not a refusal.
        let r2 = t.send_read(&ReadRequest {
            header: hdr(VfsOpcode::Read, 214, pid, ReadRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x9000, 4097),
        });
        assert!(r2.header.result.is_ok());
        assert_eq!(r2.bytes, 0);
    }

    #[test]
    fn wire_cap_boundary_oversize_read_small_file_returns_remainder() {
        let (mut t, pid, h) = cap_boundary_direct_wire();
        let w = t.send_write(&WriteRequest {
            header: hdr(VfsOpcode::Write, 220, pid, WriteRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x3000, 300),
        });
        assert!(w.header.result.is_ok());
        assert_eq!(w.bytes, 300);
        assert_eq!(cap_seek_wire(&mut t, pid, h, 221, 0, SeekWhence::Set), 0);
        // Oversize buffer over a small file through the peek path:
        // the honest count is the file remainder (300), never a
        // blind cap clamp (4096).
        let r = t.send_read(&ReadRequest {
            header: hdr(VfsOpcode::Read, 222, pid, ReadRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x9000, 4097),
        });
        assert!(r.header.result.is_ok());
        assert_eq!(r.bytes, 300);
        let np = t
            .inner()
            .memory()
            .read_path(PathRef::new(0x9000, 300))
            .unwrap();
        assert_eq!(np.as_bytes(), &cap_boundary_pattern(4096)[..300]);
        assert_eq!(cap_seek_wire(&mut t, pid, h, 223, 0, SeekWhence::Cur), 300);
        let r2 = t.send_read(&ReadRequest {
            header: hdr(VfsOpcode::Read, 224, pid, ReadRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x9000, 4097),
        });
        assert!(r2.header.result.is_ok());
        assert_eq!(r2.bytes, 0);
    }

    /// Guest-ceiling pin (wave 32 lane 2): the init guest runtime
    /// send_words guard rejects more than 8 words in one send
    /// (init/src/runtime.rs).  Every host wire message is already a
    /// sequence of 64-byte frames, and each frame converts to
    /// exactly 8 words, so an oversize payload crosses as many
    /// legal per-send frames and never needs one oversize send.
    /// This pins the value tie between the host frame size and the
    /// guest ceiling, and proves the three maximal host messages
    /// (two-path request at both path caps, data payload at the
    /// data-plane cap, reply at the reply cap) are frame sequences
    /// whose every frame is one legal 8-word send.
    #[test]
    fn wire_frames_respect_guest_eight_word_send_ceiling() {
        assert_eq!(crate::wire_codec::WIRE_FRAME_WORDS, 8);
        assert_eq!(WIRE_FRAME_BYTES, 64);

        fn assert_each_frame_is_one_legal_send(msg: &[u8], label: &str) -> usize {
            assert_eq!(msg.len() % WIRE_FRAME_BYTES, 0, "{label}");
            let mut frames = 0usize;
            for frame in msg.chunks(WIRE_FRAME_BYTES) {
                let words = frame_to_words(frame).unwrap();
                assert_eq!(words.len(), 8, "{label}");
                let mut back = [0u8; WIRE_FRAME_BYTES];
                words_to_frame(&words, &mut back).unwrap();
                assert_eq!(&back, frame, "{label}");
                frames += 1;
            }
            frames
        }

        // Maximal two-path request: both paths at the 4096 cap.
        let first = path_pattern(WIRE_MAX_PATH_LEN);
        let second = path_pattern(WIRE_MAX_PATH_LEN);
        let wire = WireRequest {
            opcode: VfsOpcode::Rename,
            request_id: 7,
            pid: ProcessId::new(1),
            handle: VfsHandle::INVALID,
            aux0: 0,
            aux1: 0,
            path: &first,
        };
        let mut req_buf = vec![0xEEu8; WIRE_REQUEST_BUF_BYTES];
        let req_len = encode_request_two_path(&mut req_buf, &wire, &second).unwrap();
        assert_eq!(req_len, WIRE_REQUEST_BUF_BYTES);
        let req_frames =
            assert_each_frame_is_one_legal_send(&req_buf[..req_len], "max request");
        assert_eq!(req_frames, 130, "max request spans many sends");

        // Maximal data payload: 4096 bytes in 129 frames.
        let data_msg = encode_data_ok(&data_pattern(WIRE_DATA_MAX_LEN));
        assert_eq!(data_msg.len(), WIRE_DATA_BUF_BYTES);
        let data_frames =
            assert_each_frame_is_one_legal_send(&data_msg, "max data");
        assert_eq!(data_frames, 129, "max data spans many sends");

        // Maximal reply payload at the framing cap.
        let mut reply_buf = vec![0xEEu8; WIRE_REPLY_BUF_BYTES];
        let reply_len = encode_reply(
            &mut reply_buf,
            VfsOpcode::ReadDir,
            9,
            ProcessId::new(1),
            VfsResultCode(0),
            ReadDirResponse::payload_size(),
            &data_pattern(WIRE_REPLY_MAX_PAYLOAD),
        )
        .unwrap();
        assert_eq!(reply_len, WIRE_REPLY_BUF_BYTES);
        let reply_frames =
            assert_each_frame_is_one_legal_send(&reply_buf[..reply_len], "max reply");
        assert_eq!(reply_frames, 5, "max reply spans several sends");
    }

    /// Chunk-ordering pin (wave 32 lane 2): the sequential data
    /// plane has no chunk ids, so a duplicated chunk (chunk 0
    /// delivered again in chunk 1's position) or swapped chunks
    /// surface as a wrong-offset refusal, never as silently
    /// reordered bytes.  Truncated streams are pinned by the
    /// every-prefix loop in the hostile-fields test above.
    #[test]
    fn wire_data_duplicate_and_swapped_chunks_refused() {
        let payload = data_pattern(200);
        let good = encode_data_ok(&payload);
        assert_eq!(good.len(), 576);
        let mut out = [0u8; 200];
        assert_eq!(decode_data(&good, &mut out).unwrap(), 200);
        assert_eq!(out, payload[..]);

        // Chunk pair layout: chunk i header frame at 64 + i*128,
        // payload frame right after it.  Duplicate chunk 0 over
        // chunk 1 (frames 64..192 copied to 192..320): the header
        // offset 0 mismatches the sequential position 64.
        let mut dup = good.clone();
        dup[192..320].copy_from_slice(&good[64..192]);
        assert_eq!(
            decode_data(&dup, &mut out),
            Err(VfsError::InvalidInput),
            "duplicated chunk"
        );

        // Swap chunks 1 and 2 (192..320 with 320..448): the first
        // swapped header carries offset 128 at position 64.
        let mut swapped = good.clone();
        swapped[192..320].copy_from_slice(&good[320..448]);
        swapped[320..448].copy_from_slice(&good[192..320]);
        assert_eq!(
            decode_data(&swapped, &mut out),
            Err(VfsError::InvalidInput),
            "swapped chunks"
        );
    }

    /// Word-queue guard pin (wave 33 lane 2): the guest door
    /// (init send_words) refuses an empty send or a send over 8
    /// words by returning u64::MAX without issuing the syscall.
    /// The host queue mirrors that guard as a typed refusal at
    /// its send_words API, and refuses a partial frame too: the
    /// frame door only ever sends whole 8-word frames produced
    /// by frame_to_words, so nothing is ever padded or queued
    /// short.  A refused send leaves queue and counters untouched.
    #[test]
    fn word_queue_send_refuses_empty_oversize_and_partial_sends() {
        let mut q = WordFrameQueue::new();
        assert_eq!(q.send_words(&[]), Err(VfsError::InvalidMessageSize));
        assert_eq!(
            q.send_words(&[0u64; 9]),
            Err(VfsError::InvalidMessageSize)
        );
        assert_eq!(
            q.send_words(&[0u64; 7]),
            Err(VfsError::InvalidMessageSize)
        );
        assert_eq!(
            q.send_frame(&[0u8; 63]),
            Err(VfsError::InvalidMessageSize)
        );
        assert_eq!(q.queued_frames(), 0);
        assert_eq!(q.sent_frames(), 0);
        assert_eq!(q.received_frames(), 0);

        let words = [1u64, 2, 3, 4, 5, 6, 7, 8];
        assert_eq!(q.send_words(&words), Ok(()));
        assert_eq!(q.queued_frames(), 1);
        assert_eq!(q.recv_words(), Ok(words));
        assert_eq!(q.sent_frames(), 1);
        assert_eq!(q.received_frames(), 1);
        assert_eq!(q.queued_frames(), 0);
    }

    /// Word-queue FIFO pin: whole frames entered with send_frame
    /// leave with recv_frame in the same order, byte-identical,
    /// and a recv on an empty queue is a typed WouldBlock that
    /// writes nothing (the guest door would block; the host
    /// queue must not invent a zero frame).
    #[test]
    fn word_queue_fifo_frame_round_trip_and_empty_recv() {
        let mut q = WordFrameQueue::new();
        let mut empty = [7u8; WIRE_FRAME_BYTES];
        assert_eq!(q.recv_frame(&mut empty), Err(VfsError::WouldBlock));
        assert_eq!(empty, [7u8; WIRE_FRAME_BYTES]);

        let frame_a: Vec<u8> = (0..WIRE_FRAME_BYTES).map(|i| (i as u8) ^ 0xA5).collect();
        let frame_b: Vec<u8> = (0..WIRE_FRAME_BYTES).map(|i| 0xFFu8 - i as u8).collect();
        q.send_frame(&frame_a).unwrap();
        q.send_frame(&frame_b).unwrap();
        assert_eq!(q.queued_frames(), 2);

        let mut out = [0u8; WIRE_FRAME_BYTES];
        q.recv_frame(&mut out).unwrap();
        assert_eq!(out.as_slice(), frame_a.as_slice());
        q.recv_frame(&mut out).unwrap();
        assert_eq!(out.as_slice(), frame_b.as_slice());
        assert_eq!(q.sent_frames(), 2);
        assert_eq!(q.received_frames(), 2);
        assert_eq!(q.queued_frames(), 0);
        assert_eq!(q.recv_words(), Err(VfsError::WouldBlock));
    }

    /// Word-queue data-plane pin: a maximal 4096-byte data
    /// message is 129 frames (1 trailer header + 64 header and
    /// payload pairs), and every one of those frames crosses
    /// the queue as one 8-word send plus one 8-word recv,
    /// landing byte-identical with the queue drained.
    #[test]
    fn word_queue_data_plane_4096_moves_129_frames() {
        let payload = data_pattern(WIRE_DATA_MAX_LEN);
        assert_eq!(WIRE_DATA_MAX_LEN, 4096);
        let encoded = encode_data_ok(&payload);
        assert_eq!(encoded.len(), 8256);
        assert_eq!(encoded.len() / WIRE_FRAME_BYTES, 129);

        let mut buf = encoded.clone();
        let mut q = WordFrameQueue::new();
        q.round_trip_frames(&mut buf).unwrap();
        assert_eq!(buf, encoded);
        assert_eq!(q.sent_frames(), 129);
        assert_eq!(q.received_frames(), 129);
        assert_eq!(q.queued_frames(), 0);

        let mut decoded = vec![0u8; WIRE_DATA_MAX_LEN];
        assert_eq!(decode_data(&buf, &mut decoded).unwrap(), 4096);
        assert_eq!(decoded, payload);
    }

    /// Word-adapter client pin: VfsClient over the queue-backed
    /// wire loopback to VfsServer runs open/create, write, read
    /// and readdir at guest-door granularity.  The 4096-byte
    /// write crosses as 132 queued frames in all (1 request
    /// frame + 129 data-plane frames + 2 reply frames), the
    /// read likewise, and the queue is drained with balanced
    /// counters after every operation.
    #[test]
    fn word_adapter_client_open_write_read_readdir_4096() {
        let (srv, pid) = make_server();
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/bigfile").unwrap();
        mem.register_readonly(0x1100, b"/").unwrap();
        mem.register_writable(0x2000, 4096).unwrap();
        // Path-shaped payload with short components, so the
        // writable-region readback via read_path accepts it.
        let pattern4096: Vec<u8> = (0..4096)
            .map(|i| {
                if i % 64 == 0 {
                    b'/'
                } else {
                    b'a' + ((i / 64 + i % 64) % 26) as u8
                }
            })
            .collect();
        mem.register_readonly(0x3000, &pattern4096).unwrap();
        let mut client = VfsClient::new(
            pid,
            WireLoopbackTransport::new(InProcessVfsTransport::new(srv, mem)),
        );

        let fd = client
            .create(
                PathRef::new(0x1000, 8),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();

        let sent_before = client.transport_mut().word_queue().sent_frames();
        assert_eq!(
            client.write(fd, BufferRef::new(0x3000, 4096)).unwrap(),
            4096
        );
        {
            let q = client.transport_mut().word_queue();
            assert_eq!(q.sent_frames() - sent_before, 132);
            assert_eq!(q.sent_frames(), q.received_frames());
            assert_eq!(q.queued_frames(), 0);
        }
        assert_eq!(client.stat(fd).unwrap().size, 4096);

        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        let sent_before = client.transport_mut().word_queue().sent_frames();
        assert_eq!(
            client.read(fd, BufferRef::new(0x2000, 4096)).unwrap(),
            4096
        );
        {
            let q = client.transport_mut().word_queue();
            assert_eq!(q.sent_frames() - sent_before, 132);
            assert_eq!(q.sent_frames(), q.received_frames());
            assert_eq!(q.queued_frames(), 0);
        }
        let delivered = client
            .transport_mut()
            .inner()
            .memory()
            .read_path(PathRef::new(0x2000, 4096))
            .unwrap()
            .as_bytes()
            .to_vec();
        assert_eq!(delivered, pattern4096);
        client.close(fd).unwrap();

        let dir_fd = client
            .open(
                PathRef::new(0x1100, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();
        let mut names: Vec<Vec<u8>> = Vec::new();
        while let Some(entry) = client.readdir(dir_fd).unwrap() {
            let name_len = entry.name_len as usize;
            assert!(name_len <= crate::ipc::VFS_DIRENT_NAME_MAX);
            names.push(entry.name[..name_len].to_vec());
        }
        client.close(dir_fd).unwrap();
        assert!(
            names.iter().any(|n| n.as_slice() == b"bigfile"),
            "readdir must list the created file"
        );

        assert_eq!(client.open_fd_count(), 0);
        let q = client.transport_mut().word_queue();
        assert!(q.sent_frames() >= 129);
        assert_eq!(q.sent_frames(), q.received_frames());
        assert_eq!(q.queued_frames(), 0);
    }

    // -- serve_wire_request pins (wave34 lane2) -----------------------------
    //
    // Client-encoded frames are decoded and served directly on a bare
    // VfsServer; every outcome is compared against the loopback typed
    // surface driven through an identical sequence on a twin server.

    fn serve_frame(
        opcode: VfsOpcode,
        rid: u64,
        pid: ProcessId,
        handle: VfsHandle,
        aux0: u64,
        aux1: u64,
        path: &[u8],
        second: Option<&[u8]>,
    ) -> Vec<u8> {
        let req = WireRequest {
            opcode,
            request_id: rid,
            pid,
            handle,
            aux0,
            aux1,
            path,
        };
        let mut buf = vec![
            0u8;
            match second {
                Some(s) => encoded_len_two_path(path.len(), s.len()).unwrap(),
                None => crate::wire_codec::encoded_len(path.len()).unwrap(),
            }
        ];
        let n = match second {
            Some(s) => encode_request_two_path(&mut buf, &req, s).unwrap(),
            None => encode_request(&mut buf, &req).unwrap(),
        };
        buf.truncate(n);
        buf
    }

    struct ServeReply {
        outcome: WireServeOutcome,
        result: VfsResultCode,
        payload_size: u32,
        payload: Vec<u8>,
    }

    fn serve_call(
        server: &mut VfsServer,
        frame: &[u8],
        write_data: Option<&[u8]>,
        data_out: &mut [u8],
    ) -> ServeReply {
        let dec = decode_request(frame).unwrap();
        let mut reply = [0u8; WIRE_REPLY_BUF_BYTES];
        let outcome = serve_wire_request(server, &dec, write_data, data_out, &mut reply).unwrap();
        let d = decode_reply(&reply[..outcome.reply_len]).unwrap();
        ServeReply {
            outcome,
            result: d.result,
            payload_size: d.payload_size,
            payload: d.payload.to_vec(),
        }
    }

    #[test]
    fn serve_open_create_write_read_stat_readdir_matches_loopback() {
        let (mut srv, pid) = make_server();
        let (mut t, _) = wire_transport_fixture();
        let mut data = [0u8; 128];
        let mode = FileMode::new_regular(0o644);

        // Open with CREATE: aux0 flags, aux1 mode, path inline.
        let frame = serve_frame(
            VfsOpcode::Open,
            1,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
            u64::from(mode.raw()),
            b"/file",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_open(&open_file_req(1, pid));
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(r.payload_size, 8);
        let h = VfsHandle::new(get_u64(&r.payload, 0));
        assert_ne!(h, VfsHandle::INVALID);
        assert_eq!(h, loop_rsp.handle);

        // Write: aux0 byte count, bytes on the data plane.
        let frame = serve_frame(VfsOpcode::Write, 2, pid, h, 5, 0, b"", None);
        let r = serve_call(&mut srv, &frame, Some(b"HELLO"), &mut data);
        let loop_rsp = t.send_write(&WriteRequest {
            header: hdr(VfsOpcode::Write, 2, pid, WriteRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x3000, 5),
        });
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(get_u64(&r.payload, 0), loop_rsp.bytes);
        assert_eq!(loop_rsp.bytes, 5);

        // Seek back to the start, then read through data_out.
        let frame = serve_frame(
            VfsOpcode::Seek,
            3,
            pid,
            h,
            0,
            SeekWhence::Set.raw() as u64,
            b"",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_seek(&SeekRequest {
            header: hdr(VfsOpcode::Seek, 3, pid, SeekRequest::payload_size()),
            handle: h,
            offset: 0,
            whence: SeekWhence::Set,
            _pad: [0; 7],
        });
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(get_u64(&r.payload, 0) as i64, loop_rsp.offset);

        let frame = serve_frame(VfsOpcode::Read, 4, pid, h, 5, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_read(&ReadRequest {
            header: hdr(VfsOpcode::Read, 4, pid, ReadRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x2000, 5),
        });
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(get_u64(&r.payload, 0), loop_rsp.bytes);
        assert_eq!(r.outcome.data_len, 5);
        let loop_bytes = t
            .inner()
            .memory()
            .read_path(PathRef::new(0x2000, 5))
            .unwrap();
        assert_eq!(&data[..r.outcome.data_len], loop_bytes.as_bytes());
        assert_eq!(&data[..r.outcome.data_len], b"HELLO");

        // Stat through the shared 32-byte payload layout.
        let frame = serve_frame(VfsOpcode::Stat, 5, pid, h, 0, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_stat(&StatRequest {
            header: hdr(VfsOpcode::Stat, 5, pid, StatRequest::payload_size()),
            handle: h,
        });
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(r.payload.len(), 32);
        assert_eq!(r.payload[0], loop_rsp.stat.file_type.raw());
        assert_eq!(get_u64(&r.payload, 8), loop_rsp.stat.size);
        assert_eq!(get_u16(&r.payload, 16), loop_rsp.stat.mode.raw());
        assert_eq!(loop_rsp.stat.size, 5);

        // Create opcode, then close both handles from it and the open.
        let frame = serve_frame(
            VfsOpcode::Create,
            6,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
            u64::from(mode.raw()),
            b"/newfile",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_create(&CreateRequest {
            header: hdr(VfsOpcode::Create, 6, pid, CreateRequest::payload_size()),
            path: PathRef::new(0x1200, 8),
            flags: OpenFlags::RDWR | OpenFlags::CREATE,
            mode,
            reserved: 0,
        });
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        let ch = VfsHandle::new(get_u64(&r.payload, 0));
        assert_eq!(ch, loop_rsp.handle);
        let frame = serve_frame(VfsOpcode::Close, 7, pid, ch, 0, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_close(&CloseRequest {
            header: hdr(VfsOpcode::Close, 7, pid, CloseRequest::payload_size()),
            handle: ch,
        });
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(r.payload_size, 0);

        // Open the root as a directory and read its first entry.
        let frame = serve_frame(
            VfsOpcode::Open,
            8,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDONLY | OpenFlags::DIRECTORY).raw()),
            u64::from(FileMode::new_directory(0o755).raw()),
            b"/",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_open(&OpenRequest {
            header: hdr(VfsOpcode::Open, 8, pid, OpenRequest::payload_size()),
            path: PathRef::new(0x1100, 1),
            flags: OpenFlags::RDONLY | OpenFlags::DIRECTORY,
            mode: FileMode::new_directory(0o755),
            _pad: [0; 2],
        });
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        let dh = VfsHandle::new(get_u64(&r.payload, 0));
        assert_eq!(dh, loop_rsp.handle);
        let frame = serve_frame(VfsOpcode::ReadDir, 9, pid, dh, 0, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_readdir(&ReadDirRequest {
            header: hdr(VfsOpcode::ReadDir, 9, pid, ReadDirRequest::payload_size()),
            handle: dh,
        });
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(r.payload.len(), 88);
        assert_eq!(r.payload[80], loop_rsp.has_entry);
        assert_eq!(r.payload[81], loop_rsp.end_of_dir);
        assert_eq!(get_u16(&r.payload, 2), loop_rsp.entry.name_len);
        let name_len = loop_rsp.entry.name_len as usize;
        assert_eq!(
            &r.payload[16..16 + name_len],
            &loop_rsp.entry.name[..name_len]
        );

        // Close the directory and file handles on both sides.
        for (rid, handle) in [(10u64, dh), (11u64, h)] {
            let frame = serve_frame(VfsOpcode::Close, rid, pid, handle, 0, 0, b"", None);
            let r = serve_call(&mut srv, &frame, None, &mut data);
            let loop_rsp = t.send_close(&CloseRequest {
                header: hdr(VfsOpcode::Close, rid, pid, CloseRequest::payload_size()),
                handle,
            });
            assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
            assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        }
    }

    #[test]
    fn serve_open_notfound_error_reply_matches_loopback() {
        let (mut srv, pid) = make_server();
        let (mut t, _) = wire_transport_fixture();
        let mut data = [0u8; 128];
        let frame = serve_frame(
            VfsOpcode::Open,
            42,
            pid,
            VfsHandle::INVALID,
            u64::from(OpenFlags::RDONLY.raw()),
            0,
            b"/nope",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_open(&OpenRequest {
            header: hdr(VfsOpcode::Open, 42, pid, OpenRequest::payload_size()),
            path: PathRef::new(0x1600, 5),
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            _pad: [0; 2],
        });
        let want = VfsError::NotFound.to_result_code();
        assert_eq!(r.result.raw(), want.raw());
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(r.payload_size, 0);
        assert_eq!(r.payload.len(), 8);
        assert_eq!(VfsHandle::new(get_u64(&r.payload, 0)), VfsHandle::INVALID);
        assert_eq!(loop_rsp.handle, VfsHandle::INVALID);
        assert_eq!(r.outcome.data_len, 0);
    }

    #[test]
    fn serve_decode_refusal_leaves_server_unchanged() {
        let (mut srv, pid) = make_server();
        let mut data = [0u8; 128];

        // A corrupted CREATE frame is refused at decode: typed error,
        // reply buffer untouched, and no file is created.
        let mut bad = serve_frame(
            VfsOpcode::Open,
            1,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
            u64::from(FileMode::new_regular(0o644).raw()),
            b"/file",
            None,
        );
        bad[0] ^= 0xFF;
        let mut reply = [0xABu8; WIRE_REPLY_BUF_BYTES];
        let refused =
            serve_wire_request_bytes(&mut srv, &bad, None, &mut data, &mut reply).unwrap_err();
        assert_eq!(refused, VfsError::InvalidInput);
        assert!(reply.iter().all(|&b| b == 0xAB));
        let frame = serve_frame(
            VfsOpcode::Open,
            2,
            pid,
            VfsHandle::INVALID,
            u64::from(OpenFlags::RDONLY.raw()),
            0,
            b"/file",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());

        // Create the file for real, then refuse a truncated write
        // frame: the file stays at size zero.
        let frame = serve_frame(
            VfsOpcode::Open,
            3,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
            u64::from(FileMode::new_regular(0o644).raw()),
            b"/file",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let h = VfsHandle::new(get_u64(&r.payload, 0));
        let write_frame = serve_frame(VfsOpcode::Write, 4, pid, h, 5, 0, b"", None);
        let refused = serve_wire_request_bytes(
            &mut srv,
            &write_frame[..32],
            Some(b"HELLO"),
            &mut data,
            &mut reply,
        )
        .unwrap_err();
        assert_eq!(refused, VfsError::InvalidMessageSize);
        let frame = serve_frame(VfsOpcode::Stat, 5, pid, h, 0, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 8), 0);
    }

    #[test]
    fn serve_write_data_mismatch_refused_before_dispatch() {
        let (mut srv, pid) = make_server();
        let mut data = [0u8; 128];
        let frame = serve_frame(
            VfsOpcode::Open,
            1,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
            u64::from(FileMode::new_regular(0o644).raw()),
            b"/file",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let h = VfsHandle::new(get_u64(&r.payload, 0));

        // Trailer shorter than the aux0 count, and a missing trailer,
        // both encode a typed error reply and write nothing.
        for (rid, payload) in [(2u64, Some(&b"HEL"[..])), (3u64, None)] {
            let frame = serve_frame(VfsOpcode::Write, rid, pid, h, 5, 0, b"", None);
            let r = serve_call(&mut srv, &frame, payload, &mut data);
            assert_eq!(
                r.result.raw(),
                VfsError::InvalidMessageSize.to_result_code().raw()
            );
            assert_eq!(r.payload_size, 0);
            assert_eq!(get_u64(&r.payload, 0), 0);
        }
        let frame = serve_frame(VfsOpcode::Stat, 4, pid, h, 0, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 8), 0);
    }

    // -- serve decode-refusal atomicity pins (wave35 lane2) -----------------
    //
    // Hostile aux scalars that the loopback typed surface can never
    // emit (unknown open-flag bits, nonzero unlink/rmdir/rename
    // flags, rename without a second path) must be refused before
    // dispatch with a typed error reply and zero fs mutation.  The
    // high-bit variants pin full-width scalar checks: a flag word
    // carried in aux0 must be validated at u64 width, not after a
    // truncating cast that would drop the hostile bits.

    fn serve_twin_probe_size(
        srv: &mut VfsServer,
        pid: ProcessId,
        rid: u64,
        path: &[u8],
    ) -> Option<u64> {
        let mut data = [0u8; 128];
        let frame = serve_frame(
            VfsOpcode::Open,
            rid,
            pid,
            VfsHandle::INVALID,
            u64::from(OpenFlags::RDONLY.raw()),
            0,
            path,
            None,
        );
        let r = serve_call(srv, &frame, None, &mut data);
        if r.result.is_err() {
            return None;
        }
        let h = VfsHandle::new(get_u64(&r.payload, 0));
        let frame = serve_frame(VfsOpcode::Stat, rid + 1, pid, h, 0, 0, b"", None);
        let r = serve_call(srv, &frame, None, &mut data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let size = get_u64(&r.payload, 8);
        let frame = serve_frame(VfsOpcode::Close, rid + 2, pid, h, 0, 0, b"", None);
        let r = serve_call(srv, &frame, None, &mut data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        Some(size)
    }

    fn serve_twin_probe_dir(srv: &mut VfsServer, pid: ProcessId, rid: u64, path: &[u8]) -> bool {
        let mut data = [0u8; 128];
        let frame = serve_frame(
            VfsOpcode::Open,
            rid,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDONLY | OpenFlags::DIRECTORY).raw()),
            u64::from(FileMode::new_directory(0o755).raw()),
            path,
            None,
        );
        let r = serve_call(srv, &frame, None, &mut data);
        if r.result.is_err() {
            return false;
        }
        let h = VfsHandle::new(get_u64(&r.payload, 0));
        let frame = serve_frame(VfsOpcode::Close, rid + 1, pid, h, 0, 0, b"", None);
        serve_call(srv, &frame, None, &mut data);
        true
    }

    #[test]
    fn serve_decode_refusal_atomicity_per_opcode_class() {
        let (mut srv, pid) = make_server();
        let mut data = [0u8; 128];
        let mode = FileMode::new_regular(0o644);
        let create_flags = u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw());
        let invalid_flags = VfsError::InvalidFlags.to_result_code().raw();

        // Open with an unknown low flag bit (0x0800 is outside the
        // known mask 0x07FF): refused, nothing created.
        let frame = serve_frame(
            VfsOpcode::Open,
            1,
            pid,
            VfsHandle::INVALID,
            create_flags | 0x0800,
            u64::from(mode.raw()),
            b"/file",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        assert_eq!(r.result.raw(), invalid_flags);
        assert_eq!(r.payload_size, 0);
        assert_eq!(VfsHandle::new(get_u64(&r.payload, 0)), VfsHandle::INVALID);
        assert_eq!(serve_twin_probe_size(&mut srv, pid, 2, b"/file"), None);

        // Open with hostile bits only above bit 32: the u64 scalar
        // is malformed as a whole and must be refused the same way.
        let frame = serve_frame(
            VfsOpcode::Open,
            5,
            pid,
            VfsHandle::INVALID,
            (1u64 << 32) | create_flags,
            u64::from(mode.raw()),
            b"/file",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        assert_eq!(r.result.raw(), invalid_flags);
        assert_eq!(VfsHandle::new(get_u64(&r.payload, 0)), VfsHandle::INVALID);
        assert_eq!(serve_twin_probe_size(&mut srv, pid, 6, b"/file"), None);

        // Create with hostile high bits: same refusal class.
        let frame = serve_frame(
            VfsOpcode::Create,
            9,
            pid,
            VfsHandle::INVALID,
            (1u64 << 40) | create_flags,
            u64::from(mode.raw()),
            b"/newfile",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        assert_eq!(r.result.raw(), invalid_flags);
        assert_eq!(VfsHandle::new(get_u64(&r.payload, 0)), VfsHandle::INVALID);
        assert_eq!(serve_twin_probe_size(&mut srv, pid, 10, b"/newfile"), None);

        // Seed /file with HELLO through the valid serve path.
        let frame = serve_frame(
            VfsOpcode::Open,
            13,
            pid,
            VfsHandle::INVALID,
            create_flags,
            u64::from(mode.raw()),
            b"/file",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let h = VfsHandle::new(get_u64(&r.payload, 0));
        let frame = serve_frame(VfsOpcode::Write, 14, pid, h, 5, 0, b"", None);
        let r = serve_call(&mut srv, &frame, Some(b"HELLO"), &mut data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let frame = serve_frame(VfsOpcode::Close, 15, pid, h, 0, 0, b"", None);
        serve_call(&mut srv, &frame, None, &mut data);

        // Unlink with nonzero flags, low and high bits: refused,
        // the file stays at size 5.
        for (rid, aux0) in [(16u64, 1u64), (20u64, 1u64 << 32)] {
            let frame = serve_frame(VfsOpcode::Unlink, rid, pid, VfsHandle::INVALID, aux0, 0, b"/file", None);
            let r = serve_call(&mut srv, &frame, None, &mut data);
            assert_eq!(r.result.raw(), invalid_flags, "unlink rid {rid}");
            assert_eq!(r.payload_size, 0);
            assert_eq!(r.payload.len(), 0);
            assert_eq!(serve_twin_probe_size(&mut srv, pid, rid + 1, b"/file"), Some(5));
        }

        // Seed /newdir, then refuse rmdir with nonzero flags at
        // both widths: the directory stays.
        let frame = serve_frame(
            VfsOpcode::Mkdir,
            24,
            pid,
            VfsHandle::INVALID,
            0,
            u64::from(FileMode::new_directory(0o755).raw()),
            b"/newdir",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        for (rid, aux0) in [(28u64, 1u64), (32u64, 1u64 << 32)] {
            let frame = serve_frame(VfsOpcode::Rmdir, rid, pid, VfsHandle::INVALID, aux0, 0, b"/newdir", None);
            let r = serve_call(&mut srv, &frame, None, &mut data);
            assert_eq!(r.result.raw(), invalid_flags, "rmdir rid {rid}");
            assert!(serve_twin_probe_dir(&mut srv, pid, rid + 1, b"/newdir"));
        }

        // Rename without a second path: refused with
        // InvalidMessageSize before dispatch; source intact.
        let frame = serve_frame(VfsOpcode::Rename, 36, pid, VfsHandle::INVALID, 0, 0, b"/file", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        assert_eq!(r.result.raw(), VfsError::InvalidMessageSize.to_result_code().raw());
        assert_eq!(r.payload_size, 0);
        assert_eq!(serve_twin_probe_size(&mut srv, pid, 37, b"/file"), Some(5));
        assert_eq!(serve_twin_probe_size(&mut srv, pid, 40, b"/new"), None);

        // Rename with nonzero flags at both widths: refused, no move.
        for (rid, aux0) in [(44u64, 1u64), (50u64, 1u64 << 32)] {
            let frame = serve_frame(
                VfsOpcode::Rename,
                rid,
                pid,
                VfsHandle::INVALID,
                aux0,
                0,
                b"/file",
                Some(b"/new"),
            );
            let r = serve_call(&mut srv, &frame, None, &mut data);
            assert_eq!(r.result.raw(), invalid_flags, "rename rid {rid}");
            assert_eq!(serve_twin_probe_size(&mut srv, pid, rid + 1, b"/file"), Some(5));
            assert_eq!(serve_twin_probe_size(&mut srv, pid, rid + 3, b"/new"), None);
        }
    }

    // -- serve twin-server parity pins (wave35 lane2) -----------------------
    //
    // Opcode census from VfsOpcode (ipc.rs from_raw): Open, Close,
    // Read, Write, Seek, Stat, ReadDir, Create, Mkdir, Unlink,
    // Rename, Rmdir, OfferHandle, ClaimHandle, CancelHandle,
    // ObserveHandleMove, AcknowledgeHandleMove,
    // AcknowledgeHandleClaim.  There is no Truncate opcode:
    // truncation is the TRUNC open flag, pinned below.  Wave34
    // pinned Open/Create/Write/Read/Stat/ReadDir on the serve path
    // (with incidental Seek/Close); these pins add Mkdir, Unlink,
    // Rmdir, Rename (two-path) and deep Seek/Close/TRUNC, each as
    // a twin comparison: client-encoded request via the loopback
    // on twin A vs serve_wire_request on twin B, asserting equal
    // result codes, equal reply payload bytes, and equal fs views
    // (probe opens and root listings) after the operation.

    fn loop_twin_probe_size(
        t: &mut WireLoopbackTransport,
        pid: ProcessId,
        rid: u64,
        path: PathRef,
    ) -> Option<u64> {
        let rsp = t.send_open(&OpenRequest {
            header: hdr(VfsOpcode::Open, rid, pid, OpenRequest::payload_size()),
            path,
            flags: OpenFlags::RDONLY,
            mode: FileMode::empty(),
            _pad: [0; 2],
        });
        if rsp.header.result.is_err() {
            return None;
        }
        let h = rsp.handle;
        let st = t.send_stat(&StatRequest {
            header: hdr(VfsOpcode::Stat, rid + 1, pid, StatRequest::payload_size()),
            handle: h,
        });
        assert!(st.header.result.is_ok());
        let size = st.stat.size;
        let cl = t.send_close(&CloseRequest {
            header: hdr(VfsOpcode::Close, rid + 2, pid, CloseRequest::payload_size()),
            handle: h,
        });
        assert!(cl.header.result.is_ok());
        Some(size)
    }

    fn loop_twin_root_listing(
        t: &mut WireLoopbackTransport,
        pid: ProcessId,
        rid: u64,
    ) -> Vec<Vec<u8>> {
        let opened = t.send_open(&OpenRequest {
            header: hdr(VfsOpcode::Open, rid, pid, OpenRequest::payload_size()),
            path: PathRef::new(0x1100, 1),
            flags: OpenFlags::RDONLY | OpenFlags::DIRECTORY,
            mode: FileMode::new_directory(0o755),
            _pad: [0; 2],
        });
        assert!(opened.header.result.is_ok());
        let dh = opened.handle;
        let mut names: Vec<Vec<u8>> = Vec::new();
        for i in 0..128u64 {
            let rsp = t.send_readdir(&ReadDirRequest {
                header: hdr(VfsOpcode::ReadDir, rid + 1 + i, pid, ReadDirRequest::payload_size()),
                handle: dh,
            });
            assert!(rsp.header.result.is_ok());
            if rsp.has_entry == 0 {
                break;
            }
            let name_len = rsp.entry.name_len as usize;
            names.push(rsp.entry.name[..name_len].to_vec());
        }
        let cl = t.send_close(&CloseRequest {
            header: hdr(VfsOpcode::Close, rid + 200, pid, CloseRequest::payload_size()),
            handle: dh,
        });
        assert!(cl.header.result.is_ok());
        names.sort();
        names
    }

    fn serve_twin_root_listing(srv: &mut VfsServer, pid: ProcessId, rid: u64) -> Vec<Vec<u8>> {
        let mut data = [0u8; 128];
        let frame = serve_frame(
            VfsOpcode::Open,
            rid,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDONLY | OpenFlags::DIRECTORY).raw()),
            u64::from(FileMode::new_directory(0o755).raw()),
            b"/",
            None,
        );
        let r = serve_call(srv, &frame, None, &mut data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let dh = VfsHandle::new(get_u64(&r.payload, 0));
        let mut names: Vec<Vec<u8>> = Vec::new();
        for i in 0..128u64 {
            let frame = serve_frame(VfsOpcode::ReadDir, rid + 1 + i, pid, dh, 0, 0, b"", None);
            let r = serve_call(srv, &frame, None, &mut data);
            assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
            if r.payload[80] == 0 {
                break;
            }
            let name_len = get_u16(&r.payload, 2) as usize;
            names.push(r.payload[16..16 + name_len].to_vec());
        }
        let frame = serve_frame(VfsOpcode::Close, rid + 200, pid, dh, 0, 0, b"", None);
        let r = serve_call(srv, &frame, None, &mut data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        names.sort();
        names
    }

    fn assert_empty_twin(serve_r: &ServeReply, loop_header: &VfsReplyHeader) {
        assert_eq!(serve_r.result.raw(), loop_header.result.raw());
        assert_eq!(serve_r.payload_size, loop_header.payload_size);
        assert_eq!(serve_r.payload_size, 0);
        assert!(serve_r.payload.is_empty());
    }

    #[test]
    fn serve_mkdir_unlink_rmdir_rename_matches_loopback() {
        let (mut srv, pid) = make_server();
        let (mut t, _) = wire_transport_fixture();
        let mut data = [0u8; 128];
        let mode = FileMode::new_regular(0o644);
        let dir_mode = FileMode::new_directory(0o755);

        // Mkdir success on both twins, empty reply payload.
        let frame = serve_frame(
            VfsOpcode::Mkdir,
            1,
            pid,
            VfsHandle::INVALID,
            0,
            u64::from(dir_mode.raw()),
            b"/newdir",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_mkdir(&MkdirRequest {
            header: hdr(VfsOpcode::Mkdir, 1, pid, MkdirRequest::payload_size()),
            path: PathRef::new(0x1300, 7),
            mode: dir_mode,
            reserved: 0,
            _pad: [0; 4],
        });
        assert_empty_twin(&r, &loop_rsp.header);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());

        // Duplicate mkdir: AlreadyExists on both, payloads equal.
        let frame = serve_frame(
            VfsOpcode::Mkdir,
            2,
            pid,
            VfsHandle::INVALID,
            0,
            u64::from(dir_mode.raw()),
            b"/newdir",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_mkdir(&MkdirRequest {
            header: hdr(VfsOpcode::Mkdir, 2, pid, MkdirRequest::payload_size()),
            path: PathRef::new(0x1300, 7),
            mode: dir_mode,
            reserved: 0,
            _pad: [0; 4],
        });
        assert_empty_twin(&r, &loop_rsp.header);
        assert_eq!(r.result.raw(), VfsError::AlreadyExists.to_result_code().raw());

        // Seed /newfile with HELLO on both twins (unlink target).
        let frame = serve_frame(
            VfsOpcode::Create,
            3,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
            u64::from(mode.raw()),
            b"/newfile",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_create(&CreateRequest {
            header: hdr(VfsOpcode::Create, 3, pid, CreateRequest::payload_size()),
            path: PathRef::new(0x1200, 8),
            flags: OpenFlags::RDWR | OpenFlags::CREATE,
            mode,
            reserved: 0,
        });
        let h = VfsHandle::new(get_u64(&r.payload, 0));
        assert_eq!(h, loop_rsp.handle);
        let frame = serve_frame(VfsOpcode::Write, 4, pid, h, 5, 0, b"", None);
        let r = serve_call(&mut srv, &frame, Some(b"HELLO"), &mut data);
        let loop_rsp = t.send_write(&WriteRequest {
            header: hdr(VfsOpcode::Write, 4, pid, WriteRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x3000, 5),
        });
        assert_eq!(get_u64(&r.payload, 0), loop_rsp.bytes);
        assert_eq!(loop_rsp.bytes, 5);
        let frame = serve_frame(VfsOpcode::Close, 5, pid, h, 0, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_close(&CloseRequest {
            header: hdr(VfsOpcode::Close, 5, pid, CloseRequest::payload_size()),
            handle: h,
        });
        assert_empty_twin(&r, &loop_rsp.header);

        // Unlink success; fs views agree the file is gone.
        let frame = serve_frame(VfsOpcode::Unlink, 6, pid, VfsHandle::INVALID, 0, 0, b"/newfile", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_unlink(&UnlinkRequest {
            header: hdr(VfsOpcode::Unlink, 6, pid, UnlinkRequest::payload_size()),
            path: PathRef::new(0x1200, 8),
            flags: 0,
            _pad: [0; 4],
        });
        assert_empty_twin(&r, &loop_rsp.header);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(serve_twin_probe_size(&mut srv, pid, 10, b"/newfile"), None);
        assert_eq!(loop_twin_probe_size(&mut t, pid, 10, PathRef::new(0x1200, 8)), None);

        // Unlink of the now-missing file: NotFound on both.
        let frame = serve_frame(VfsOpcode::Unlink, 7, pid, VfsHandle::INVALID, 0, 0, b"/newfile", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_unlink(&UnlinkRequest {
            header: hdr(VfsOpcode::Unlink, 7, pid, UnlinkRequest::payload_size()),
            path: PathRef::new(0x1200, 8),
            flags: 0,
            _pad: [0; 4],
        });
        assert_empty_twin(&r, &loop_rsp.header);
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());

        // Rmdir success; fs views agree the directory is gone.
        let frame = serve_frame(VfsOpcode::Rmdir, 8, pid, VfsHandle::INVALID, 0, 0, b"/newdir", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_rmdir(&RmdirRequest {
            header: hdr(VfsOpcode::Rmdir, 8, pid, RmdirRequest::payload_size()),
            path: PathRef::new(0x1300, 7),
            flags: 0,
            _pad: [0; 4],
        });
        assert_empty_twin(&r, &loop_rsp.header);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert!(!serve_twin_probe_dir(&mut srv, pid, 20, b"/newdir"));
        let gone = t.send_open(&OpenRequest {
            header: hdr(VfsOpcode::Open, 20, pid, OpenRequest::payload_size()),
            path: PathRef::new(0x1300, 7),
            flags: OpenFlags::RDONLY | OpenFlags::DIRECTORY,
            mode: dir_mode,
            _pad: [0; 2],
        });
        assert_eq!(gone.header.result.raw(), VfsError::NotFound.to_result_code().raw());

        // Rmdir of the now-missing directory: NotFound on both.
        let frame = serve_frame(VfsOpcode::Rmdir, 9, pid, VfsHandle::INVALID, 0, 0, b"/newdir", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_rmdir(&RmdirRequest {
            header: hdr(VfsOpcode::Rmdir, 9, pid, RmdirRequest::payload_size()),
            path: PathRef::new(0x1300, 7),
            flags: 0,
            _pad: [0; 4],
        });
        assert_empty_twin(&r, &loop_rsp.header);
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());

        // Seed /old with HELLO on both twins (rename source).
        let frame = serve_frame(
            VfsOpcode::Create,
            11,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
            u64::from(mode.raw()),
            b"/old",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_create(&CreateRequest {
            header: hdr(VfsOpcode::Create, 11, pid, CreateRequest::payload_size()),
            path: PathRef::new(0x1400, 4),
            flags: OpenFlags::RDWR | OpenFlags::CREATE,
            mode,
            reserved: 0,
        });
        let h = VfsHandle::new(get_u64(&r.payload, 0));
        assert_eq!(h, loop_rsp.handle);
        let frame = serve_frame(VfsOpcode::Write, 12, pid, h, 5, 0, b"", None);
        let r = serve_call(&mut srv, &frame, Some(b"HELLO"), &mut data);
        let loop_rsp = t.send_write(&WriteRequest {
            header: hdr(VfsOpcode::Write, 12, pid, WriteRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x3000, 5),
        });
        assert_eq!(get_u64(&r.payload, 0), loop_rsp.bytes);
        let frame = serve_frame(VfsOpcode::Close, 13, pid, h, 0, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_close(&CloseRequest {
            header: hdr(VfsOpcode::Close, 13, pid, CloseRequest::payload_size()),
            handle: h,
        });
        assert_empty_twin(&r, &loop_rsp.header);

        // Rename /old to /new through the two-path frame kind on
        // the serve side; fs views agree on the move and size.
        let frame = serve_frame(
            VfsOpcode::Rename,
            14,
            pid,
            VfsHandle::INVALID,
            0,
            0,
            b"/old",
            Some(b"/new"),
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_rename(&RenameRequest {
            header: hdr(VfsOpcode::Rename, 14, pid, RenameRequest::payload_size()),
            old_path: PathRef::new(0x1400, 4),
            new_path: PathRef::new(0x1500, 4),
            flags: 0,
            _pad: [0; 4],
        });
        assert_empty_twin(&r, &loop_rsp.header);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(serve_twin_probe_size(&mut srv, pid, 30, b"/old"), None);
        assert_eq!(loop_twin_probe_size(&mut t, pid, 30, PathRef::new(0x1400, 4)), None);
        assert_eq!(serve_twin_probe_size(&mut srv, pid, 40, b"/new"), Some(5));
        assert_eq!(loop_twin_probe_size(&mut t, pid, 40, PathRef::new(0x1500, 4)), Some(5));

        // Rename with the source now missing: NotFound on both.
        let frame = serve_frame(
            VfsOpcode::Rename,
            15,
            pid,
            VfsHandle::INVALID,
            0,
            0,
            b"/old",
            Some(b"/new"),
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_rename(&RenameRequest {
            header: hdr(VfsOpcode::Rename, 15, pid, RenameRequest::payload_size()),
            old_path: PathRef::new(0x1400, 4),
            new_path: PathRef::new(0x1500, 4),
            flags: 0,
            _pad: [0; 4],
        });
        assert_empty_twin(&r, &loop_rsp.header);
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());

        // Final root listings are identical (sorted name sets).
        let serve_names = serve_twin_root_listing(&mut srv, pid, 50);
        let loop_names = loop_twin_root_listing(&mut t, pid, 50);
        assert_eq!(serve_names, loop_names);
        assert!(serve_names.iter().any(|n| n.as_slice() == b"new"));
        assert!(!serve_names.iter().any(|n| n.as_slice() == b"newfile"));
        assert!(!serve_names.iter().any(|n| n.as_slice() == b"newdir"));
        assert!(!serve_names.iter().any(|n| n.as_slice() == b"old"));
    }

    #[test]
    fn serve_seek_close_trunc_matches_loopback() {
        let (mut srv, pid) = make_server();
        let (mut t, _) = wire_transport_fixture();
        let mut data = [0u8; 128];
        let mode = FileMode::new_regular(0o644);

        // Seed /file with HELLO on both twins; offset sits at 5.
        let frame = serve_frame(
            VfsOpcode::Open,
            1,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
            u64::from(mode.raw()),
            b"/file",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_open(&open_file_req(1, pid));
        let h = VfsHandle::new(get_u64(&r.payload, 0));
        assert_eq!(h, loop_rsp.handle);
        let frame = serve_frame(VfsOpcode::Write, 2, pid, h, 5, 0, b"", None);
        let r = serve_call(&mut srv, &frame, Some(b"HELLO"), &mut data);
        let loop_rsp = t.send_write(&WriteRequest {
            header: hdr(VfsOpcode::Write, 2, pid, WriteRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x3000, 5),
        });
        assert_eq!(get_u64(&r.payload, 0), loop_rsp.bytes);

        // Seek Set/Cur/End: payload offset bytes equal twin offsets.
        for (rid, offset, whence) in [
            (3u64, 3i64, SeekWhence::Set),
            (4u64, 2i64, SeekWhence::Cur),
            (5u64, -5i64, SeekWhence::End),
            (6u64, 0i64, SeekWhence::End),
        ] {
            let frame = serve_frame(
                VfsOpcode::Seek,
                rid,
                pid,
                h,
                offset as u64,
                whence.raw() as u64,
                b"",
                None,
            );
            let r = serve_call(&mut srv, &frame, None, &mut data);
            let loop_rsp = t.send_seek(&SeekRequest {
                header: hdr(VfsOpcode::Seek, rid, pid, SeekRequest::payload_size()),
                handle: h,
                offset,
                whence,
                _pad: [0; 7],
            });
            assert_eq!(r.result.raw(), loop_rsp.header.result.raw(), "seek rid {rid}");
            assert_eq!(r.payload_size, 8);
            assert_eq!(get_u64(&r.payload, 0), loop_rsp.offset as u64, "seek rid {rid}");
        }

        // Negative Set seek: typed error on both, zero offset payload.
        let frame = serve_frame(
            VfsOpcode::Seek,
            7,
            pid,
            h,
            (-1i64) as u64,
            SeekWhence::Set.raw() as u64,
            b"",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_seek(&SeekRequest {
            header: hdr(VfsOpcode::Seek, 7, pid, SeekRequest::payload_size()),
            handle: h,
            offset: -1,
            whence: SeekWhence::Set,
            _pad: [0; 7],
        });
        assert!(loop_rsp.header.result.is_err());
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(get_u64(&r.payload, 0), loop_rsp.offset as u64);
        assert_eq!(loop_rsp.offset, 0);

        // Seek on a never-issued handle: same error on both.
        let bogus = VfsHandle::new(9999);
        let frame = serve_frame(VfsOpcode::Seek, 8, pid, bogus, 0, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_seek(&SeekRequest {
            header: hdr(VfsOpcode::Seek, 8, pid, SeekRequest::payload_size()),
            handle: bogus,
            offset: 0,
            whence: SeekWhence::Set,
            _pad: [0; 7],
        });
        assert!(loop_rsp.header.result.is_err());
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(get_u64(&r.payload, 0), loop_rsp.offset as u64);

        // Close the seeded handle, then double-close and
        // close-INVALID: empty payloads, equal codes throughout.
        let frame = serve_frame(VfsOpcode::Close, 9, pid, h, 0, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_close(&CloseRequest {
            header: hdr(VfsOpcode::Close, 9, pid, CloseRequest::payload_size()),
            handle: h,
        });
        assert_empty_twin(&r, &loop_rsp.header);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        for (rid, handle) in [(10u64, h), (11u64, VfsHandle::INVALID)] {
            let frame = serve_frame(VfsOpcode::Close, rid, pid, handle, 0, 0, b"", None);
            let r = serve_call(&mut srv, &frame, None, &mut data);
            let loop_rsp = t.send_close(&CloseRequest {
                header: hdr(VfsOpcode::Close, rid, pid, CloseRequest::payload_size()),
                handle,
            });
            assert!(loop_rsp.header.result.is_err(), "close rid {rid}");
            assert_empty_twin(&r, &loop_rsp.header);
        }

        // TRUNC flag reopen (no CREATE): size drops to zero on
        // both twins, handles match, and a read yields zero bytes.
        let frame = serve_frame(
            VfsOpcode::Open,
            12,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDWR | OpenFlags::TRUNC).raw()),
            u64::from(mode.raw()),
            b"/file",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_open(&OpenRequest {
            header: hdr(VfsOpcode::Open, 12, pid, OpenRequest::payload_size()),
            path: PathRef::new(0x1000, 5),
            flags: OpenFlags::RDWR | OpenFlags::TRUNC,
            mode,
            _pad: [0; 2],
        });
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let th = VfsHandle::new(get_u64(&r.payload, 0));
        assert_eq!(th, loop_rsp.handle);
        let frame = serve_frame(VfsOpcode::Stat, 13, pid, th, 0, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_stat(&StatRequest {
            header: hdr(VfsOpcode::Stat, 13, pid, StatRequest::payload_size()),
            handle: th,
        });
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(get_u64(&r.payload, 8), loop_rsp.stat.size);
        assert_eq!(loop_rsp.stat.size, 0);
        let frame = serve_frame(VfsOpcode::Read, 14, pid, th, 5, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_read(&ReadRequest {
            header: hdr(VfsOpcode::Read, 14, pid, ReadRequest::payload_size()),
            handle: th,
            buf: BufferRef::new(0x2000, 128),
        });
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(get_u64(&r.payload, 0), loop_rsp.bytes);
        assert_eq!(loop_rsp.bytes, 0);
        assert_eq!(r.outcome.data_len, 0);
        for (rid, handle) in [(15u64, th)] {
            let frame = serve_frame(VfsOpcode::Close, rid, pid, handle, 0, 0, b"", None);
            let r = serve_call(&mut srv, &frame, None, &mut data);
            let loop_rsp = t.send_close(&CloseRequest {
                header: hdr(VfsOpcode::Close, rid, pid, CloseRequest::payload_size()),
                handle,
            });
            assert_empty_twin(&r, &loop_rsp.header);
        }

        // TRUNC without CREATE on a missing file: NotFound on
        // both, and fs views agree nothing was created.
        let frame = serve_frame(
            VfsOpcode::Open,
            16,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDWR | OpenFlags::TRUNC).raw()),
            u64::from(mode.raw()),
            b"/nope",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_open(&OpenRequest {
            header: hdr(VfsOpcode::Open, 16, pid, OpenRequest::payload_size()),
            path: PathRef::new(0x1600, 5),
            flags: OpenFlags::RDWR | OpenFlags::TRUNC,
            mode,
            _pad: [0; 2],
        });
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());
        assert_eq!(VfsHandle::new(get_u64(&r.payload, 0)), VfsHandle::INVALID);
        assert_eq!(loop_rsp.handle, VfsHandle::INVALID);
        assert_eq!(serve_twin_probe_size(&mut srv, pid, 20, b"/nope"), None);
        assert_eq!(loop_twin_probe_size(&mut t, pid, 20, PathRef::new(0x1600, 5)), None);
    }
    // -- composed queue + serve pin (wave35 lane2) --------------------------
    //
    // VfsClient over a test-only transport whose client side only
    // encodes frames into a WordFrameQueue and whose server side is
    // driven frame-batch by serve_wire_request: each exchange queues
    // the whole request batch (request frames, plus the data trailer
    // for Write), the pump drains the batch, serves it on a bare
    // VfsServer, and queues the reply batch (reply frames, plus the
    // data trailer for Read).  This simulates the guest door loop
    // host-side with no inner typed dispatch anywhere in the path.

    struct QueueServeTransport {
        queue: WordFrameQueue,
        mem: MockUserMemory,
        server: VfsServer,
        // Wave39 lane2 fault hooks (tests only): count of pump
        // reply-leg send attempts, the attempt number to refuse,
        // and a one-shot reply request-id tamper delta.
        reply_send_attempts: u64,
        refuse_reply_send_at: Option<u64>,
        tamper_reply_rid_delta: Option<u64>,
    }

    impl QueueServeTransport {
        fn new(server: VfsServer, mem: MockUserMemory) -> Self {
            Self {
                queue: WordFrameQueue::new(),
                mem,
                server,
                reply_send_attempts: 0,
                refuse_reply_send_at: None,
                tamper_reply_rid_delta: None,
            }
        }

        // Refuse the n-th reply-leg frame send from now (1-based):
        // the pump returns WouldBlock before queueing that frame,
        // mirroring a guest serve_one reply send that fails and is
        // abandoned with yield+return while the entry loop lives.
        fn refuse_reply_send_in(&mut self, n: u64) {
            self.refuse_reply_send_at = Some(self.reply_send_attempts + n);
        }

        fn clear_reply_send_refusal(&mut self) {
            self.refuse_reply_send_at = None;
        }

        // One-shot: add delta to the request_id field of the next
        // reply batch the pump queues (client label-mismatch pin).
        fn tamper_next_reply_rid(&mut self, delta: u64) {
            self.tamper_reply_rid_delta = Some(delta);
        }

        fn queue(&self) -> &WordFrameQueue {
            &self.queue
        }

        fn memory(&self) -> &MockUserMemory {
            &self.mem
        }

        fn stage(&self, path: PathRef) -> VfsResult<Vec<u8>> {
            Ok(self.mem.read_path(path)?.as_bytes().to_vec())
        }

        // Server side of the door: drain one queued request batch,
        // serve every frame in it, queue the reply batch.
        fn pump(&mut self, write_len: Option<usize>) -> VfsResult<()> {
            let mut req = vec![0u8; WIRE_FRAME_BYTES];
            self.queue.recv_frame(&mut req)?;
            let frames = get_u32(&req, 60) as usize;
            // Mirror the guest serve loop bound (init
            // VFS_SERVER_MAX_FRAMES): a hostile frame_count is
            // refused before it can size the reassembly buffer.
            if frames == 0 || frames > WIRE_REQUEST_BUF_BYTES / WIRE_FRAME_BYTES {
                return Err(VfsError::InvalidMessageSize);
            }
            req.resize(frames * WIRE_FRAME_BYTES, 0);
            for chunk in req[WIRE_FRAME_BYTES..].chunks_mut(WIRE_FRAME_BYTES) {
                self.queue.recv_frame(chunk)?;
            }
            let write_data: Option<Vec<u8>> = match write_len {
                Some(len) => {
                    let total = data_encoded_len(len).ok_or(VfsError::InvalidMessageSize)?;
                    let mut wire = vec![0u8; total];
                    for chunk in wire.chunks_mut(WIRE_FRAME_BYTES) {
                        self.queue.recv_frame(chunk)?;
                    }
                    let mut out = vec![0u8; len];
                    decode_data(&wire, &mut out)?;
                    Some(out)
                }
                None => None,
            };
            let dec = decode_request(&req)?;
            let mut data_out = vec![0u8; WIRE_DATA_MAX_LEN];
            let mut reply = vec![0u8; WIRE_REPLY_BUF_BYTES];
            let outcome = serve_wire_request(
                &mut self.server,
                &dec,
                write_data.as_deref(),
                &mut data_out,
                &mut reply,
            )?;
            if let Some(delta) = self.tamper_reply_rid_delta.take() {
                let rid = get_u64(&reply, 16);
                put_u64(&mut reply, 16, rid.wrapping_add(delta));
            }
            for chunk in reply[..outcome.reply_len].chunks(WIRE_FRAME_BYTES) {
                self.reply_send_attempts += 1;
                if self.refuse_reply_send_at == Some(self.reply_send_attempts) {
                    return Err(VfsError::WouldBlock);
                }
                self.queue.send_frame(chunk)?;
            }
            if dec.opcode == VfsOpcode::Read {
                let rd = decode_reply(&reply[..outcome.reply_len])?;
                if rd.result.is_ok() {
                    let mut trailer = vec![0u8; WIRE_DATA_BUF_BYTES];
                    let n = encode_data(&mut trailer, &data_out[..outcome.data_len])?;
                    for chunk in trailer[..n].chunks(WIRE_FRAME_BYTES) {
                        self.queue.send_frame(chunk)?;
                    }
                }
            }
            Ok(())
        }

        // Client side of the door: encode and queue one request
        // batch, pump the server batch, then dequeue and decode
        // the reply batch (plus the Read data trailer on success).
        fn exchange(
            &mut self,
            opcode: VfsOpcode,
            wire: &WireRequest<'_>,
            second: Option<&[u8]>,
            write_payload: Option<&[u8]>,
        ) -> VfsResult<(VfsReplyHeader, [u8; WIRE_REPLY_MAX_PAYLOAD], Vec<u8>)> {
            let total = match second {
                Some(s) => encoded_len_two_path(wire.path.len(), s.len()).unwrap(),
                None => crate::wire_codec::encoded_len(wire.path.len()).unwrap(),
            };
            let mut buf = vec![0u8; total];
            match second {
                Some(s) => encode_request_two_path(&mut buf, wire, s)?,
                None => encode_request(&mut buf, wire)?,
            };
            for chunk in buf.chunks(WIRE_FRAME_BYTES) {
                self.queue.send_frame(chunk)?;
            }
            if let Some(payload) = write_payload {
                let mut wire_data = vec![0u8; WIRE_DATA_BUF_BYTES];
                let n = encode_data(&mut wire_data, payload)?;
                for chunk in wire_data[..n].chunks(WIRE_FRAME_BYTES) {
                    self.queue.send_frame(chunk)?;
                }
            }
            self.pump(write_payload.map(|p| p.len()))?;
            let mut reply = vec![0u8; WIRE_FRAME_BYTES];
            self.queue.recv_frame(&mut reply)?;
            let frames = get_u32(&reply, 44) as usize;
            reply.resize(frames * WIRE_FRAME_BYTES, 0);
            for chunk in reply[WIRE_FRAME_BYTES..].chunks_mut(WIRE_FRAME_BYTES) {
                self.queue.recv_frame(chunk)?;
            }
            let dec = decode_reply(&reply)?;
            if dec.opcode != opcode {
                return Err(VfsError::InvalidOpcode);
            }
            if dec.request_id != wire.request_id || dec.pid != wire.pid {
                return Err(VfsError::InvalidInput);
            }
            let header = if dec.result.is_err() {
                let err = VfsError::from_result_code(dec.result).unwrap_or(VfsError::InternalError);
                VfsReplyHeader::err(opcode, dec.request_id, dec.pid, err)
            } else {
                VfsReplyHeader::ok(opcode, dec.request_id, dec.pid, dec.payload_size)
            };
            let mut read_data: Vec<u8> = Vec::new();
            if opcode == VfsOpcode::Read && dec.result.is_ok() {
                let mut first = [0u8; WIRE_FRAME_BYTES];
                self.queue.recv_frame(&mut first)?;
                let total_len = get_u32(&first, 4) as usize;
                let total = data_encoded_len(total_len).ok_or(VfsError::InvalidMessageSize)?;
                let mut wire_bytes = first.to_vec();
                wire_bytes.resize(total, 0);
                for chunk in wire_bytes[WIRE_FRAME_BYTES..].chunks_mut(WIRE_FRAME_BYTES) {
                    self.queue.recv_frame(chunk)?;
                }
                read_data.resize(total_len, 0);
                decode_data(&wire_bytes, &mut read_data)?;
            }
            let mut copy = [0u8; WIRE_REPLY_MAX_PAYLOAD];
            copy[..dec.payload.len()].copy_from_slice(dec.payload);
            Ok((header, copy, read_data))
        }
    }

    impl VfsTransport for QueueServeTransport {
        fn send_open(&mut self, req: &OpenRequest) -> OpenResponse {
            if let Err(e) = header_gate(&req.header, VfsOpcode::Open, OpenRequest::payload_size()) {
                return err_open(req, e);
            }
            let stage = match self.stage(req.path) {
                Ok(v) => v,
                Err(e) => return err_open(req, e),
            };
            let wire = WireRequest {
                opcode: VfsOpcode::Open,
                request_id: req.header.request_id,
                pid: req.header.pid,
                handle: VfsHandle::INVALID,
                aux0: u64::from(req.flags.raw()),
                aux1: u64::from(req.mode.raw()),
                path: &stage,
            };
            let (header, buf, _) = match self.exchange(VfsOpcode::Open, &wire, None, None) {
                Ok(v) => v,
                Err(e) => return err_open(req, e),
            };
            let out = OpenResponse {
                header,
                handle: VfsHandle::new(get_u64(&buf, 0)),
            };
            match out.validate() {
                Ok(()) => out,
                Err(_) if out.header.result.is_err() => out,
                Err(e) => err_open(req, e),
            }
        }

        fn send_close(&mut self, req: &CloseRequest) -> CloseResponse {
            if let Err(e) = header_gate(&req.header, VfsOpcode::Close, CloseRequest::payload_size()) {
                return err_close(req, e);
            }
            let wire = WireRequest {
                opcode: VfsOpcode::Close,
                request_id: req.header.request_id,
                pid: req.header.pid,
                handle: req.handle,
                aux0: 0,
                aux1: 0,
                path: &[],
            };
            let (header, _, _) = match self.exchange(VfsOpcode::Close, &wire, None, None) {
                Ok(v) => v,
                Err(e) => return err_close(req, e),
            };
            let out = CloseResponse { header };
            match out.validate() {
                Ok(()) => out,
                Err(_) if out.header.result.is_err() => out,
                Err(e) => err_close(req, e),
            }
        }

        fn send_read(&mut self, req: &ReadRequest) -> ReadResponse {
            if let Err(e) = header_gate(&req.header, VfsOpcode::Read, ReadRequest::payload_size()) {
                return err_read(req, e);
            }
            if req.buf.flags != 0 {
                return err_read(req, VfsError::InvalidReservedField);
            }
            if let Err(e) = self.mem.validate_buffer_access(req.buf, true) {
                return err_read(req, e);
            }
            let wire = WireRequest {
                opcode: VfsOpcode::Read,
                request_id: req.header.request_id,
                pid: req.header.pid,
                handle: req.handle,
                aux0: u64::from(req.buf.len),
                aux1: 0,
                path: &[],
            };
            let (header, buf, read_data) = match self.exchange(VfsOpcode::Read, &wire, None, None) {
                Ok(v) => v,
                Err(e) => return err_read(req, e),
            };
            let bytes = get_u64(&buf, 0);
            if header.result.is_ok() {
                if read_data.len() as u64 != bytes {
                    return err_read(req, VfsError::InvalidInput);
                }
                if let Err(e) = self.mem.write_bytes(req.buf.ptr, bytes as u32, &read_data) {
                    return err_read(req, e);
                }
            }
            let out = ReadResponse { header, bytes };
            match out.validate() {
                Ok(()) => out,
                Err(_) if out.header.result.is_err() => out,
                Err(e) => err_read(req, e),
            }
        }

        fn send_write(&mut self, req: &WriteRequest) -> WriteResponse {
            if let Err(e) = header_gate(&req.header, VfsOpcode::Write, WriteRequest::payload_size()) {
                return err_write(req, e);
            }
            if req.buf.flags != 0 {
                return err_write(req, VfsError::InvalidReservedField);
            }
            let len = req.buf.len as usize;
            let mut snap = vec![0u8; len];
            if len > 0 {
                if let Err(e) = self.mem.validate_buffer_access(req.buf, false) {
                    return err_write(req, e);
                }
                if len > WIRE_DATA_MAX_LEN {
                    return err_write(req, VfsError::FileTooLarge);
                }
                if let Err(e) = self.mem.read_bytes(req.buf.ptr, req.buf.len, &mut snap) {
                    return err_write(req, e);
                }
            }
            let wire = WireRequest {
                opcode: VfsOpcode::Write,
                request_id: req.header.request_id,
                pid: req.header.pid,
                handle: req.handle,
                aux0: u64::from(req.buf.len),
                aux1: 0,
                path: &[],
            };
            let (header, buf, _) = match self.exchange(VfsOpcode::Write, &wire, None, Some(&snap)) {
                Ok(v) => v,
                Err(e) => return err_write(req, e),
            };
            let out = WriteResponse {
                header,
                bytes: get_u64(&buf, 0),
            };
            match out.validate() {
                Ok(()) => out,
                Err(_) if out.header.result.is_err() => out,
                Err(e) => err_write(req, e),
            }
        }

        fn send_seek(&mut self, req: &SeekRequest) -> SeekResponse {
            if let Err(e) = header_gate(&req.header, VfsOpcode::Seek, SeekRequest::payload_size()) {
                return err_seek(req, e);
            }
            let wire = WireRequest {
                opcode: VfsOpcode::Seek,
                request_id: req.header.request_id,
                pid: req.header.pid,
                handle: req.handle,
                aux0: req.offset as u64,
                aux1: req.whence.raw() as u64,
                path: &[],
            };
            let (header, buf, _) = match self.exchange(VfsOpcode::Seek, &wire, None, None) {
                Ok(v) => v,
                Err(e) => return err_seek(req, e),
            };
            let out = SeekResponse {
                header,
                offset: get_u64(&buf, 0) as i64,
            };
            match out.validate() {
                Ok(()) => out,
                Err(_) if out.header.result.is_err() => out,
                Err(e) => err_seek(req, e),
            }
        }

        fn send_stat(&mut self, req: &StatRequest) -> StatResponse {
            if let Err(e) = header_gate(&req.header, VfsOpcode::Stat, StatRequest::payload_size()) {
                return err_stat(req, e);
            }
            let wire = WireRequest {
                opcode: VfsOpcode::Stat,
                request_id: req.header.request_id,
                pid: req.header.pid,
                handle: req.handle,
                aux0: 0,
                aux1: 0,
                path: &[],
            };
            let (header, buf, _) = match self.exchange(VfsOpcode::Stat, &wire, None, None) {
                Ok(v) => v,
                Err(e) => return err_stat(req, e),
            };
            let out = StatResponse {
                header,
                stat: FileStat {
                    file_type: FileType::from_raw(buf[0]),
                    _pad: [0; 7],
                    size: get_u64(&buf, 8),
                    mode: FileMode::from_raw(get_u16(&buf, 16)),
                    link_count: get_u32(&buf, 20),
                    reserved: get_u32(&buf, 24),
                },
            };
            match out.validate() {
                Ok(()) => out,
                Err(_) if out.header.result.is_err() => out,
                Err(e) => err_stat(req, e),
            }
        }

        fn send_readdir(&mut self, req: &ReadDirRequest) -> ReadDirResponse {
            if let Err(e) = header_gate(&req.header, VfsOpcode::ReadDir, ReadDirRequest::payload_size()) {
                return err_readdir(req, e);
            }
            let wire = WireRequest {
                opcode: VfsOpcode::ReadDir,
                request_id: req.header.request_id,
                pid: req.header.pid,
                handle: req.handle,
                aux0: 0,
                aux1: 0,
                path: &[],
            };
            let (header, buf, _) = match self.exchange(VfsOpcode::ReadDir, &wire, None, None) {
                Ok(v) => v,
                Err(e) => return err_readdir(req, e),
            };
            let mut name = [0u8; crate::ipc::VFS_DIRENT_NAME_MAX];
            name.copy_from_slice(&buf[16..80]);
            let out = ReadDirResponse {
                header,
                entry: VfsDirEntry {
                    file_type: FileType::from_raw(buf[0]),
                    name_len: get_u16(&buf, 2),
                    reserved: get_u16(&buf, 4),
                    size: get_u64(&buf, 8),
                    name,
                },
                has_entry: buf[80],
                end_of_dir: buf[81],
                reserved: get_u16(&buf, 82),
            };
            match out.validate() {
                Ok(()) => out,
                Err(_) if out.header.result.is_err() => out,
                Err(e) => err_readdir(req, e),
            }
        }

        fn send_create(&mut self, req: &CreateRequest) -> CreateResponse {
            if let Err(e) = header_gate(&req.header, VfsOpcode::Create, CreateRequest::payload_size()) {
                return err_create(req, e);
            }
            if req.reserved != 0 {
                return err_create(req, VfsError::InvalidReservedField);
            }
            let stage = match self.stage(req.path) {
                Ok(v) => v,
                Err(e) => return err_create(req, e),
            };
            let wire = WireRequest {
                opcode: VfsOpcode::Create,
                request_id: req.header.request_id,
                pid: req.header.pid,
                handle: VfsHandle::INVALID,
                aux0: u64::from(req.flags.raw()),
                aux1: u64::from(req.mode.raw()),
                path: &stage,
            };
            let (header, buf, _) = match self.exchange(VfsOpcode::Create, &wire, None, None) {
                Ok(v) => v,
                Err(e) => return err_create(req, e),
            };
            let out = CreateResponse {
                header,
                handle: VfsHandle::new(get_u64(&buf, 0)),
            };
            match out.validate() {
                Ok(()) => out,
                Err(_) if out.header.result.is_err() => out,
                Err(e) => err_create(req, e),
            }
        }

        fn send_mkdir(&mut self, req: &MkdirRequest) -> MkdirResponse {
            if let Err(e) = header_gate(&req.header, VfsOpcode::Mkdir, MkdirRequest::payload_size()) {
                return err_mkdir(req, e);
            }
            if req.reserved != 0 {
                return err_mkdir(req, VfsError::InvalidReservedField);
            }
            let stage = match self.stage(req.path) {
                Ok(v) => v,
                Err(e) => return err_mkdir(req, e),
            };
            let wire = WireRequest {
                opcode: VfsOpcode::Mkdir,
                request_id: req.header.request_id,
                pid: req.header.pid,
                handle: VfsHandle::INVALID,
                aux0: 0,
                aux1: u64::from(req.mode.raw()),
                path: &stage,
            };
            let (header, _, _) = match self.exchange(VfsOpcode::Mkdir, &wire, None, None) {
                Ok(v) => v,
                Err(e) => return err_mkdir(req, e),
            };
            let out = MkdirResponse { header };
            match out.validate() {
                Ok(()) => out,
                Err(_) if out.header.result.is_err() => out,
                Err(e) => err_mkdir(req, e),
            }
        }

        fn send_unlink(&mut self, req: &UnlinkRequest) -> UnlinkResponse {
            if let Err(e) = header_gate(&req.header, VfsOpcode::Unlink, UnlinkRequest::payload_size()) {
                return err_unlink(req, e);
            }
            if req.flags != 0 {
                return err_unlink(req, VfsError::InvalidFlags);
            }
            let stage = match self.stage(req.path) {
                Ok(v) => v,
                Err(e) => return err_unlink(req, e),
            };
            let wire = WireRequest {
                opcode: VfsOpcode::Unlink,
                request_id: req.header.request_id,
                pid: req.header.pid,
                handle: VfsHandle::INVALID,
                aux0: u64::from(req.flags),
                aux1: 0,
                path: &stage,
            };
            let (header, _, _) = match self.exchange(VfsOpcode::Unlink, &wire, None, None) {
                Ok(v) => v,
                Err(e) => return err_unlink(req, e),
            };
            let out = UnlinkResponse { header };
            match out.validate() {
                Ok(()) => out,
                Err(_) if out.header.result.is_err() => out,
                Err(e) => err_unlink(req, e),
            }
        }

        fn send_rmdir(&mut self, req: &RmdirRequest) -> RmdirResponse {
            if let Err(e) = header_gate(&req.header, VfsOpcode::Rmdir, RmdirRequest::payload_size()) {
                return err_rmdir(req, e);
            }
            if req.flags != 0 {
                return err_rmdir(req, VfsError::InvalidFlags);
            }
            let stage = match self.stage(req.path) {
                Ok(v) => v,
                Err(e) => return err_rmdir(req, e),
            };
            let wire = WireRequest {
                opcode: VfsOpcode::Rmdir,
                request_id: req.header.request_id,
                pid: req.header.pid,
                handle: VfsHandle::INVALID,
                aux0: u64::from(req.flags),
                aux1: 0,
                path: &stage,
            };
            let (header, _, _) = match self.exchange(VfsOpcode::Rmdir, &wire, None, None) {
                Ok(v) => v,
                Err(e) => return err_rmdir(req, e),
            };
            let out = RmdirResponse { header };
            match out.validate() {
                Ok(()) => out,
                Err(_) if out.header.result.is_err() => out,
                Err(e) => err_rmdir(req, e),
            }
        }

        fn send_rename(&mut self, req: &RenameRequest) -> RenameResponse {
            if let Err(e) = header_gate(&req.header, VfsOpcode::Rename, RenameRequest::payload_size()) {
                return err_rename(req, e);
            }
            if req.flags != 0 {
                return err_rename(req, VfsError::InvalidFlags);
            }
            let old_stage = match self.stage(req.old_path) {
                Ok(v) => v,
                Err(e) => return err_rename(req, e),
            };
            let new_stage = match self.stage(req.new_path) {
                Ok(v) => v,
                Err(e) => return err_rename(req, e),
            };
            let wire = WireRequest {
                opcode: VfsOpcode::Rename,
                request_id: req.header.request_id,
                pid: req.header.pid,
                handle: VfsHandle::INVALID,
                aux0: u64::from(req.flags),
                aux1: 0,
                path: &old_stage,
            };
            let (header, _, _) =
                match self.exchange(VfsOpcode::Rename, &wire, Some(&new_stage), None) {
                    Ok(v) => v,
                    Err(e) => return err_rename(req, e),
                };
            let out = RenameResponse { header };
            match out.validate() {
                Ok(()) => out,
                Err(_) if out.header.result.is_err() => out,
                Err(e) => err_rename(req, e),
            }
        }

        fn send_offer_handle(&mut self, req: &OfferHandleRequest) -> OfferHandleResponse {
            if let Err(e) = header_gate(
                &req.header,
                VfsOpcode::OfferHandle,
                OfferHandleRequest::payload_size(),
            ) {
                return err_offer(req, e);
            }
            if req.reserved != 0 {
                return err_offer(req, VfsError::InvalidReservedField);
            }
            let wire = WireRequest {
                opcode: VfsOpcode::OfferHandle,
                request_id: req.header.request_id,
                pid: req.header.pid,
                handle: req.source_handle,
                aux0: req.target_pid.raw(),
                aux1: u64::from(req.requested_rights) | (u64::from(req.delivery_mode) << 32),
                path: &[],
            };
            let (header, buf, _) = match self.exchange(VfsOpcode::OfferHandle, &wire, None, None) {
                Ok(v) => v,
                Err(e) => return err_offer(req, e),
            };
            let out = OfferHandleResponse {
                header,
                delivery_id: get_u64(&buf, 0),
            };
            match out.validate() {
                Ok(()) => out,
                Err(_) if out.header.result.is_err() => out,
                Err(e) => err_offer(req, e),
            }
        }

        fn send_claim_handle(&mut self, req: &ClaimHandleRequest) -> ClaimHandleResponse {
            if let Err(e) = header_gate(
                &req.header,
                VfsOpcode::ClaimHandle,
                ClaimHandleRequest::payload_size(),
            ) {
                return err_claim(req, e);
            }
            let wire = WireRequest {
                opcode: VfsOpcode::ClaimHandle,
                request_id: req.header.request_id,
                pid: req.header.pid,
                handle: VfsHandle::INVALID,
                aux0: req.delivery_id,
                aux1: 0,
                path: &[],
            };
            let (header, buf, _) = match self.exchange(VfsOpcode::ClaimHandle, &wire, None, None) {
                Ok(v) => v,
                Err(e) => return err_claim(req, e),
            };
            let mut reserved = [0u8; 6];
            reserved.copy_from_slice(&buf[18..24]);
            let out = ClaimHandleResponse {
                header,
                handle: VfsHandle::new(get_u64(&buf, 0)),
                flags: get_u32(&buf, 8),
                granted_rights: get_u32(&buf, 12),
                mode: get_u16(&buf, 16),
                reserved,
            };
            match out.validate() {
                Ok(()) => out,
                Err(_) if out.header.result.is_err() => out,
                Err(e) => err_claim(req, e),
            }
        }

        fn send_cancel_handle(&mut self, req: &CancelHandleRequest) -> CancelHandleResponse {
            if let Err(e) = header_gate(
                &req.header,
                VfsOpcode::CancelHandle,
                CancelHandleRequest::payload_size(),
            ) {
                return err_cancel(req, e);
            }
            let wire = WireRequest {
                opcode: VfsOpcode::CancelHandle,
                request_id: req.header.request_id,
                pid: req.header.pid,
                handle: VfsHandle::INVALID,
                aux0: req.delivery_id,
                aux1: 0,
                path: &[],
            };
            let (header, _, _) = match self.exchange(VfsOpcode::CancelHandle, &wire, None, None) {
                Ok(v) => v,
                Err(e) => return err_cancel(req, e),
            };
            let out = CancelHandleResponse { header };
            match out.validate() {
                Ok(()) => out,
                Err(_) if out.header.result.is_err() => out,
                Err(e) => err_cancel(req, e),
            }
        }

        fn send_observe_handle_move(
            &mut self,
            req: &ObserveHandleMoveRequest,
        ) -> ObserveHandleMoveResponse {
            if let Err(e) = header_gate(
                &req.header,
                VfsOpcode::ObserveHandleMove,
                ObserveHandleMoveRequest::payload_size(),
            ) {
                return err_observe(req, e);
            }
            let wire = WireRequest {
                opcode: VfsOpcode::ObserveHandleMove,
                request_id: req.header.request_id,
                pid: req.header.pid,
                handle: VfsHandle::INVALID,
                aux0: req.delivery_id,
                aux1: req.source_handle,
                path: &[],
            };
            let (header, buf, _) =
                match self.exchange(VfsOpcode::ObserveHandleMove, &wire, None, None) {
                    Ok(v) => v,
                    Err(e) => return err_observe(req, e),
                };
            let out = ObserveHandleMoveResponse {
                header,
                delivery_id: get_u64(&buf, 0),
                source_handle: get_u64(&buf, 8),
                status: get_u16(&buf, 16),
                reserved0: get_u16(&buf, 18),
                reserved1: get_u32(&buf, 20),
            };
            match out.validate() {
                Ok(()) => out,
                Err(_) if out.header.result.is_err() => out,
                Err(e) => err_observe(req, e),
            }
        }

        fn send_acknowledge_handle_move(
            &mut self,
            req: &AcknowledgeHandleMoveRequest,
        ) -> AcknowledgeHandleMoveResponse {
            if let Err(e) = header_gate(
                &req.header,
                VfsOpcode::AcknowledgeHandleMove,
                AcknowledgeHandleMoveRequest::payload_size(),
            ) {
                return err_ack_move(req, e);
            }
            if req.reserved0 != 0 || req.reserved1 != 0 {
                return err_ack_move(req, VfsError::InvalidReservedField);
            }
            let wire = WireRequest {
                opcode: VfsOpcode::AcknowledgeHandleMove,
                request_id: req.header.request_id,
                pid: req.header.pid,
                handle: VfsHandle::new(req.source_handle),
                aux0: req.delivery_id,
                aux1: u64::from(req.status),
                path: &[],
            };
            let (header, _, _) =
                match self.exchange(VfsOpcode::AcknowledgeHandleMove, &wire, None, None) {
                    Ok(v) => v,
                    Err(e) => return err_ack_move(req, e),
                };
            let out = AcknowledgeHandleMoveResponse { header };
            match out.validate() {
                Ok(()) => out,
                Err(_) if out.header.result.is_err() => out,
                Err(e) => err_ack_move(req, e),
            }
        }

        fn send_acknowledge_handle_claim(
            &mut self,
            req: &AcknowledgeHandleClaimRequest,
        ) -> AcknowledgeHandleClaimResponse {
            if let Err(e) = header_gate(
                &req.header,
                VfsOpcode::AcknowledgeHandleClaim,
                AcknowledgeHandleClaimRequest::payload_size(),
            ) {
                return err_ack_claim(req, e);
            }
            let wire = WireRequest {
                opcode: VfsOpcode::AcknowledgeHandleClaim,
                request_id: req.header.request_id,
                pid: req.header.pid,
                handle: VfsHandle::new(req.target_handle),
                aux0: req.delivery_id,
                aux1: 0,
                path: &[],
            };
            let (header, _, _) = match self
                .exchange(VfsOpcode::AcknowledgeHandleClaim, &wire, None, None)
            {
                Ok(v) => v,
                Err(e) => return err_ack_claim(req, e),
            };
            let out = AcknowledgeHandleClaimResponse { header };
            match out.validate() {
                Ok(()) => out,
                Err(_) if out.header.result.is_err() => out,
                Err(e) => err_ack_claim(req, e),
            }
        }
    }

    #[test]
    fn serve_queue_client_create_write_read_readdir_4096() {
        let (srv, pid) = make_server();
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/bigfile").unwrap();
        mem.register_readonly(0x1100, b"/").unwrap();
        mem.register_writable(0x2000, 4096).unwrap();
        // Path-shaped payload with short components, so the
        // writable-region readback via read_path accepts it.
        let pattern4096: Vec<u8> = (0..4096)
            .map(|i| {
                if i % 64 == 0 {
                    b'/'
                } else {
                    b'a' + ((i / 64 + i % 64) % 26) as u8
                }
            })
            .collect();
        mem.register_readonly(0x3000, &pattern4096).unwrap();
        let mut client = VfsClient::new(pid, QueueServeTransport::new(srv, mem));

        // Create: 2 request frames (path) + 2 reply frames.
        let sent_before = client.transport_mut().queue().sent_frames();
        let fd = client
            .create(
                PathRef::new(0x1000, 8),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        {
            let q = client.transport_mut().queue();
            assert_eq!(q.sent_frames() - sent_before, 4);
            assert_eq!(q.sent_frames(), q.received_frames());
            assert_eq!(q.queued_frames(), 0);
        }

        // Write 4096: 1 request frame + 129 data frames + 2 reply.
        let sent_before = client.transport_mut().queue().sent_frames();
        assert_eq!(client.write(fd, BufferRef::new(0x3000, 4096)).unwrap(), 4096);
        {
            let q = client.transport_mut().queue();
            assert_eq!(q.sent_frames() - sent_before, 132);
            assert_eq!(q.sent_frames(), q.received_frames());
            assert_eq!(q.queued_frames(), 0);
        }
        assert_eq!(client.stat(fd).unwrap().size, 4096);

        // Read 4096 back through the reply trailer into client mem.
        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        let sent_before = client.transport_mut().queue().sent_frames();
        assert_eq!(client.read(fd, BufferRef::new(0x2000, 4096)).unwrap(), 4096);
        {
            let q = client.transport_mut().queue();
            assert_eq!(q.sent_frames() - sent_before, 132);
            assert_eq!(q.sent_frames(), q.received_frames());
            assert_eq!(q.queued_frames(), 0);
        }
        let delivered = client
            .transport_mut()
            .memory()
            .read_path(PathRef::new(0x2000, 4096))
            .unwrap()
            .as_bytes()
            .to_vec();
        assert_eq!(delivered, pattern4096);
        client.close(fd).unwrap();

        // Readdir through the same queue + serve door lists the file.
        let dir_fd = client
            .open(
                PathRef::new(0x1100, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();
        let mut names: Vec<Vec<u8>> = Vec::new();
        while let Some(entry) = client.readdir(dir_fd).unwrap() {
            let name_len = entry.name_len as usize;
            assert!(name_len <= crate::ipc::VFS_DIRENT_NAME_MAX);
            names.push(entry.name[..name_len].to_vec());
        }
        client.close(dir_fd).unwrap();
        assert!(
            names.iter().any(|n| n.as_slice() == b"bigfile"),
            "readdir must list the created file"
        );

        assert_eq!(client.open_fd_count(), 0);
        let q = client.transport_mut().queue();
        assert!(q.sent_frames() >= 129);
        assert_eq!(q.sent_frames(), q.received_frames());
        assert_eq!(q.queued_frames(), 0);
    }

    // -- serve delegation twin pins (wave36 lane2) --------------------------
    //
    // The six delegation serve arms (OfferHandle, ClaimHandle,
    // CancelHandle, ObserveHandleMove, AcknowledgeHandleMove,
    // AcknowledgeHandleClaim) driven through serve_wire_request on
    // twin B and through the typed WireLoopbackTransport surface on
    // twin A, replaying the run_delegation scenario step for step.
    // Every step asserts equal result codes and equal reply payload
    // fields, plus equal delivery ids and handle values across the
    // twins, so server-side handle state stays in lockstep.

    // Twin payload helpers: on success the fixed payload layout is
    // compared field by field; on error both paths carry a zero
    // payload size and zeroed typed fields, which is the equality
    // pinned here (error replies carry no payload on either path).

    fn assert_offer_twin(r: &ServeReply, loop_rsp: &OfferHandleResponse) {
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(r.payload_size, loop_rsp.header.payload_size);
        if loop_rsp.header.result.is_ok() {
            assert_eq!(r.payload_size, 8);
            assert_eq!(get_u64(&r.payload, 0), loop_rsp.delivery_id);
        } else {
            assert_eq!(r.payload_size, 0);
            assert_eq!(loop_rsp.delivery_id, 0);
        }
    }

    fn assert_claim_twin(r: &ServeReply, loop_rsp: &ClaimHandleResponse) {
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(r.payload_size, loop_rsp.header.payload_size);
        if loop_rsp.header.result.is_ok() {
            assert_eq!(r.payload_size, 24);
            assert_eq!(VfsHandle::new(get_u64(&r.payload, 0)), loop_rsp.handle);
            assert_eq!(get_u32(&r.payload, 8), loop_rsp.flags);
            assert_eq!(get_u32(&r.payload, 12), loop_rsp.granted_rights);
            assert_eq!(get_u16(&r.payload, 16), loop_rsp.mode);
            assert_eq!(&r.payload[18..24], &loop_rsp.reserved[..]);
        } else {
            assert_eq!(r.payload_size, 0);
            assert_eq!(loop_rsp.handle, VfsHandle::INVALID);
            assert_eq!(loop_rsp.flags, 0);
            assert_eq!(loop_rsp.granted_rights, 0);
            assert_eq!(loop_rsp.mode, 0);
        }
    }

    fn assert_observe_twin(r: &ServeReply, loop_rsp: &ObserveHandleMoveResponse) {
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(r.payload_size, loop_rsp.header.payload_size);
        if loop_rsp.header.result.is_ok() {
            assert_eq!(r.payload_size, 24);
            assert_eq!(get_u64(&r.payload, 0), loop_rsp.delivery_id);
            assert_eq!(get_u64(&r.payload, 8), loop_rsp.source_handle);
            assert_eq!(get_u16(&r.payload, 16), loop_rsp.status);
            assert_eq!(get_u16(&r.payload, 18), loop_rsp.reserved0);
            assert_eq!(get_u32(&r.payload, 20), loop_rsp.reserved1);
        } else {
            assert_eq!(r.payload_size, 0);
            assert_eq!(loop_rsp.delivery_id, 0);
            assert_eq!(loop_rsp.source_handle, 0);
            assert_eq!(loop_rsp.status, 0);
        }
    }

    #[test]
    fn serve_delegation_matches_loopback() {
        let (mut srv, src, tgt) = make_delegation_server();
        let (srv2, _, _) = make_delegation_server();
        let mut t = WireLoopbackTransport::new(InProcessVfsTransport::new(srv2, make_memory()));
        let mut data = [0u8; 128];

        // Open /file on both twins; handle values must agree.
        let frame = serve_frame(
            VfsOpcode::Open,
            100,
            src,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
            u64::from(FileMode::new_regular(0o644).raw()),
            b"/file",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_open(&open_file_req(100, src));
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let h = VfsHandle::new(get_u64(&r.payload, 0));
        assert_eq!(h, loop_rsp.handle);
        assert_ne!(h, VfsHandle::INVALID);

        // COPY offer: aux packing is handle=source, aux0=target pid,
        // aux1=rights low 32 bits and delivery mode above bit 32.
        let rights_copy = (VfsRights::READ_DATA | VfsRights::READ_METADATA).to_raw();
        let aux1_copy = u64::from(rights_copy)
            | (u64::from(crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY) << 32);
        let frame = serve_frame(VfsOpcode::OfferHandle, 1, src, h, tgt.raw(), aux1_copy, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_offer_handle(&OfferHandleRequest {
            header: hdr(VfsOpcode::OfferHandle, 1, src, OfferHandleRequest::payload_size()),
            source_handle: h,
            target_pid: tgt,
            requested_rights: rights_copy,
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_COPY,
            reserved: 0,
        });
        assert_offer_twin(&r, &loop_rsp);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let d_copy = loop_rsp.delivery_id;
        assert_ne!(d_copy, 0);
        assert_eq!(get_u64(&r.payload, 0), d_copy);

        // Observe the pending COPY delivery from the source pid.
        let frame = serve_frame(VfsOpcode::ObserveHandleMove, 2, src, VfsHandle::INVALID, d_copy, h.raw(), b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_observe_handle_move(&ObserveHandleMoveRequest {
            header: hdr(VfsOpcode::ObserveHandleMove, 2, src, ObserveHandleMoveRequest::payload_size()),
            delivery_id: d_copy,
            source_handle: h.raw(),
        });
        assert_observe_twin(&r, &loop_rsp);
        // Observing a COPY delivery is an error on both twins (the
        // error-branch equality above is the pin for this step).

        // Claim the COPY delivery from the target pid.
        let frame = serve_frame(VfsOpcode::ClaimHandle, 3, tgt, VfsHandle::INVALID, d_copy, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_claim_handle(&ClaimHandleRequest {
            header: hdr(VfsOpcode::ClaimHandle, 3, tgt, ClaimHandleRequest::payload_size()),
            delivery_id: d_copy,
        });
        assert_claim_twin(&r, &loop_rsp);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let claimed = loop_rsp.handle;
        assert_ne!(claimed, VfsHandle::INVALID);
        assert_eq!(VfsHandle::new(get_u64(&r.payload, 0)), claimed);

        // Acknowledge the claim from the target pid (empty twin).
        let frame = serve_frame(VfsOpcode::AcknowledgeHandleClaim, 4, tgt, claimed, d_copy, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_acknowledge_handle_claim(&AcknowledgeHandleClaimRequest {
            header: hdr(VfsOpcode::AcknowledgeHandleClaim, 4, tgt, AcknowledgeHandleClaimRequest::payload_size()),
            delivery_id: d_copy,
            target_handle: claimed.raw(),
        });
        assert_empty_twin(&r, &loop_rsp.header);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());

        // Stat through the claimed handle: fs views agree.
        let frame = serve_frame(VfsOpcode::Stat, 5, tgt, claimed, 0, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_stat(&StatRequest {
            header: hdr(VfsOpcode::Stat, 5, tgt, StatRequest::payload_size()),
            handle: claimed,
        });
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(r.payload_size, loop_rsp.header.payload_size);
        assert_eq!(get_u64(&r.payload, 8), loop_rsp.stat.size);

        // MOVE offer on the same source handle.
        let rights_move = VfsRights::READ_DATA.to_raw();
        let aux1_move = u64::from(rights_move)
            | (u64::from(crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE) << 32);
        let frame = serve_frame(VfsOpcode::OfferHandle, 6, src, h, tgt.raw(), aux1_move, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_offer_handle(&OfferHandleRequest {
            header: hdr(VfsOpcode::OfferHandle, 6, src, OfferHandleRequest::payload_size()),
            source_handle: h,
            target_pid: tgt,
            requested_rights: rights_move,
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE,
            reserved: 0,
        });
        assert_offer_twin(&r, &loop_rsp);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let d_move = loop_rsp.delivery_id;
        assert_ne!(d_move, 0);
        assert_ne!(d_move, d_copy);

        // Claim the MOVE delivery, then observe CLAIMED from source.
        let frame = serve_frame(VfsOpcode::ClaimHandle, 7, tgt, VfsHandle::INVALID, d_move, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_claim_handle(&ClaimHandleRequest {
            header: hdr(VfsOpcode::ClaimHandle, 7, tgt, ClaimHandleRequest::payload_size()),
            delivery_id: d_move,
        });
        assert_claim_twin(&r, &loop_rsp);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());

        let frame = serve_frame(VfsOpcode::ObserveHandleMove, 8, src, VfsHandle::INVALID, d_move, h.raw(), b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_observe_handle_move(&ObserveHandleMoveRequest {
            header: hdr(VfsOpcode::ObserveHandleMove, 8, src, ObserveHandleMoveRequest::payload_size()),
            delivery_id: d_move,
            source_handle: h.raw(),
        });
        assert_observe_twin(&r, &loop_rsp);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(loop_rsp.status, 2);
        assert_eq!(get_u16(&r.payload, 16), 2);

        // Acknowledge the move from the source pid (empty twin).
        let frame = serve_frame(
            VfsOpcode::AcknowledgeHandleMove,
            9,
            src,
            h,
            d_move,
            u64::from(crate::ipc::VFS_HANDLE_MOVE_STATUS_CLAIMED),
            b"",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_acknowledge_handle_move(&AcknowledgeHandleMoveRequest {
            header: hdr(VfsOpcode::AcknowledgeHandleMove, 9, src, AcknowledgeHandleMoveRequest::payload_size()),
            delivery_id: d_move,
            source_handle: h.raw(),
            status: crate::ipc::VFS_HANDLE_MOVE_STATUS_CLAIMED,
            reserved0: 0,
            reserved1: 0,
        });
        assert_empty_twin(&r, &loop_rsp.header);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());

        // Observable handle state probe: stat the moved source
        // handle on both twins; result codes must agree exactly.
        let frame = serve_frame(VfsOpcode::Stat, 90, src, h, 0, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_stat(&StatRequest {
            header: hdr(VfsOpcode::Stat, 90, src, StatRequest::payload_size()),
            handle: h,
        });
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        if r.result.raw() == VfsResultCode::SUCCESS.raw() {
            assert_eq!(get_u64(&r.payload, 8), loop_rsp.stat.size);
        }

        // Cancel flow on a fresh handle: open again on both twins.
        let frame = serve_frame(
            VfsOpcode::Open,
            10,
            src,
            VfsHandle::INVALID,
            u64::from(OpenFlags::RDWR.raw()),
            u64::from(FileMode::empty().raw()),
            b"/file",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_open(&OpenRequest {
            header: hdr(VfsOpcode::Open, 10, src, OpenRequest::payload_size()),
            path: PathRef::new(0x1000, 5),
            flags: OpenFlags::RDWR,
            mode: FileMode::empty(),
            _pad: [0; 2],
        });
        assert_eq!(r.result.raw(), loop_rsp.header.result.raw());
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let h2 = VfsHandle::new(get_u64(&r.payload, 0));
        assert_eq!(h2, loop_rsp.handle);

        let frame = serve_frame(VfsOpcode::OfferHandle, 11, src, h2, tgt.raw(), aux1_move, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_offer_handle(&OfferHandleRequest {
            header: hdr(VfsOpcode::OfferHandle, 11, src, OfferHandleRequest::payload_size()),
            source_handle: h2,
            target_pid: tgt,
            requested_rights: rights_move,
            delivery_mode: crate::ipc::VFS_HANDLE_DELIVERY_MODE_MOVE,
            reserved: 0,
        });
        assert_offer_twin(&r, &loop_rsp);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let d_cancel = loop_rsp.delivery_id;
        assert_ne!(d_cancel, 0);

        // Cancel, then observe and claim-after-cancel on both twins.
        let frame = serve_frame(VfsOpcode::CancelHandle, 12, src, VfsHandle::INVALID, d_cancel, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_cancel_handle(&CancelHandleRequest {
            header: hdr(VfsOpcode::CancelHandle, 12, src, CancelHandleRequest::payload_size()),
            delivery_id: d_cancel,
        });
        assert_empty_twin(&r, &loop_rsp.header);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());

        let frame = serve_frame(VfsOpcode::ObserveHandleMove, 13, src, VfsHandle::INVALID, d_cancel, h2.raw(), b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_observe_handle_move(&ObserveHandleMoveRequest {
            header: hdr(VfsOpcode::ObserveHandleMove, 13, src, ObserveHandleMoveRequest::payload_size()),
            delivery_id: d_cancel,
            source_handle: h2.raw(),
        });
        assert_observe_twin(&r, &loop_rsp);

        let frame = serve_frame(VfsOpcode::ClaimHandle, 14, tgt, VfsHandle::INVALID, d_cancel, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_claim_handle(&ClaimHandleRequest {
            header: hdr(VfsOpcode::ClaimHandle, 14, tgt, ClaimHandleRequest::payload_size()),
            delivery_id: d_cancel,
        });
        assert_claim_twin(&r, &loop_rsp);
        assert_ne!(r.result.raw(), VfsResultCode::SUCCESS.raw());

        // Bogus delivery id claim: equal error codes and payloads.
        let frame = serve_frame(VfsOpcode::ClaimHandle, 16, tgt, VfsHandle::INVALID, 999999, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_claim_handle(&ClaimHandleRequest {
            header: hdr(VfsOpcode::ClaimHandle, 16, tgt, ClaimHandleRequest::payload_size()),
            delivery_id: 999999,
        });
        assert_claim_twin(&r, &loop_rsp);
        assert_ne!(r.result.raw(), VfsResultCode::SUCCESS.raw());

        // Close the cancel-flow source handle (empty twin).
        let frame = serve_frame(VfsOpcode::Close, 15, src, h2, 0, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        let loop_rsp = t.send_close(&CloseRequest {
            header: hdr(VfsOpcode::Close, 15, src, CloseRequest::payload_size()),
            handle: h2,
        });
        assert_empty_twin(&r, &loop_rsp.header);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
    }

    // -- queue-composed multi-request session pin (wave36 lane2) ------------
    //
    // One VfsClient session over QueueServeTransport: create, write,
    // seek, read, readdir, close, unlink, then a final fs view
    // probe.  Each client call is exactly one frame batch through
    // QueueServeTransport.exchange, whose pump drains one queued
    // request batch, serves it with serve_wire_request on the bare
    // server, and queues the reply batch.  That pump is the shape
    // of the future guest entry loop (recv one queued batch, decode
    // and serve it, queue the reply batch, repeat) that later
    // Lane1 and vfs_boot work will run in the guest; this host pin
    // only models that loop bounded to one pump per exchange and
    // does not implement the guest loop itself.  After every call
    // the queue must be fully drained (sent equals received and
    // nothing queued), and the final fs view must show the session
    // file unlinked.

    #[test]
    fn serve_queue_session_create_write_seek_read_readdir_close_unlink() {
        let (srv, pid) = make_server();
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/session").unwrap();
        mem.register_readonly(0x1100, b"/").unwrap();
        mem.register_writable(0x2000, 128).unwrap();
        mem.register_readonly(0x3000, b"HELLO").unwrap();
        let mut client = VfsClient::new(pid, QueueServeTransport::new(srv, mem));

        // Create the session file (one request batch, one reply batch).
        let fd = client
            .create(
                PathRef::new(0x1000, 8),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        assert_eq!(client.transport_mut().queue().sent_frames(), client.transport_mut().queue().received_frames());
        assert_eq!(client.transport_mut().queue().queued_frames(), 0);

        // Write HELLO through the data trailer.
        assert_eq!(client.write(fd, BufferRef::new(0x3000, 5)).unwrap(), 5);
        assert_eq!(client.transport_mut().queue().sent_frames(), client.transport_mut().queue().received_frames());
        assert_eq!(client.transport_mut().queue().queued_frames(), 0);
        assert_eq!(client.stat(fd).unwrap().size, 5);
        assert_eq!(client.transport_mut().queue().sent_frames(), client.transport_mut().queue().received_frames());
        assert_eq!(client.transport_mut().queue().queued_frames(), 0);

        // Seek back to the start, then read HELLO back.
        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        assert_eq!(client.transport_mut().queue().sent_frames(), client.transport_mut().queue().received_frames());
        assert_eq!(client.transport_mut().queue().queued_frames(), 0);
        assert_eq!(client.read(fd, BufferRef::new(0x2000, 5)).unwrap(), 5);
        assert_eq!(client.transport_mut().queue().sent_frames(), client.transport_mut().queue().received_frames());
        assert_eq!(client.transport_mut().queue().queued_frames(), 0);
        let delivered = client
            .transport_mut()
            .memory()
            .read_path(PathRef::new(0x2000, 5))
            .unwrap()
            .as_bytes()
            .to_vec();
        assert_eq!(delivered, b"HELLO".to_vec());

        // Readdir of the root lists the session file.
        let dir_fd = client
            .open(
                PathRef::new(0x1100, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();
        assert_eq!(client.transport_mut().queue().sent_frames(), client.transport_mut().queue().received_frames());
        assert_eq!(client.transport_mut().queue().queued_frames(), 0);
        let mut names: Vec<Vec<u8>> = Vec::new();
        while let Some(entry) = client.readdir(dir_fd).unwrap() {
            let name_len = entry.name_len as usize;
            names.push(entry.name[..name_len].to_vec());
        }
        assert_eq!(client.transport_mut().queue().sent_frames(), client.transport_mut().queue().received_frames());
        assert_eq!(client.transport_mut().queue().queued_frames(), 0);
        assert!(names.iter().any(|n| n.as_slice() == b"session"));

        // Close both handles, then unlink the session file.
        client.close(dir_fd).unwrap();
        assert_eq!(client.transport_mut().queue().sent_frames(), client.transport_mut().queue().received_frames());
        assert_eq!(client.transport_mut().queue().queued_frames(), 0);
        client.close(fd).unwrap();
        assert_eq!(client.transport_mut().queue().sent_frames(), client.transport_mut().queue().received_frames());
        assert_eq!(client.transport_mut().queue().queued_frames(), 0);
        assert_eq!(client.open_fd_count(), 0);
        client.unlink(PathRef::new(0x1000, 8)).unwrap();
        assert_eq!(client.transport_mut().queue().sent_frames(), client.transport_mut().queue().received_frames());
        assert_eq!(client.transport_mut().queue().queued_frames(), 0);

        // Final fs view: root listing excludes the session file and
        // a fresh open by path fails with NotFound.
        let dir_fd = client
            .open(
                PathRef::new(0x1100, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap();
        let mut names: Vec<Vec<u8>> = Vec::new();
        while let Some(entry) = client.readdir(dir_fd).unwrap() {
            let name_len = entry.name_len as usize;
            names.push(entry.name[..name_len].to_vec());
        }
        client.close(dir_fd).unwrap();
        assert!(!names.iter().any(|n| n.as_slice() == b"session"));
        match client.open(
            PathRef::new(0x1000, 8),
            OpenFlags::RDONLY,
            FileMode::empty(),
        ) {
            Err(e) => assert_eq!(e, VfsError::NotFound),
            Ok(_) => panic!("unlinked session file must not open"),
        }
        assert_eq!(client.open_fd_count(), 0);
        let q = client.transport_mut().queue();
        assert_eq!(q.sent_frames(), q.received_frames());
        assert_eq!(q.queued_frames(), 0);
    }

    // -- queue batch boundary pins (wave37 lane2) --------------------------
    //
    // Guest entry-loop semantics over the QueueServeTransport
    // composition from wave35/36: raw frame batches are queued
    // with send_frame, drained by pump (one request batch per
    // pump, decode_data before serve_wire_request for Write), and
    // reply batches are received and checked label by label.
    // These helpers keep every raw exchange explicit about the
    // request id and pid it queued.

    struct QueueRawReply {
        opcode: VfsOpcode,
        request_id: u64,
        pid: ProcessId,
        result: VfsResultCode,
        payload_size: u32,
        payload: Vec<u8>,
    }

    fn queue_raw_send(t: &mut QueueServeTransport, batch: &[u8]) {
        for chunk in batch.chunks(WIRE_FRAME_BYTES) {
            t.queue.send_frame(chunk).unwrap();
        }
    }

    fn queue_raw_reply(t: &mut QueueServeTransport) -> QueueRawReply {
        let mut reply = vec![0u8; WIRE_FRAME_BYTES];
        t.queue.recv_frame(&mut reply).unwrap();
        let frames = get_u32(&reply, 44) as usize;
        reply.resize(frames * WIRE_FRAME_BYTES, 0);
        for chunk in reply[WIRE_FRAME_BYTES..].chunks_mut(WIRE_FRAME_BYTES) {
            t.queue.recv_frame(chunk).unwrap();
        }
        let dec = decode_reply(&reply).unwrap();
        QueueRawReply {
            opcode: dec.opcode,
            request_id: dec.request_id,
            pid: dec.pid,
            result: dec.result,
            payload_size: dec.payload_size,
            payload: dec.payload.to_vec(),
        }
    }

    fn queue_raw_assert_drained(t: &QueueServeTransport) {
        assert_eq!(t.queue.queued_frames(), 0);
        assert_eq!(t.queue.sent_frames(), t.queue.received_frames());
    }

    fn queue_raw_stat_size(
        t: &mut QueueServeTransport,
        pid: ProcessId,
        rid: u64,
        h: VfsHandle,
    ) -> u64 {
        let frame = serve_frame(VfsOpcode::Stat, rid, pid, h, 0, 0, b"", None);
        queue_raw_send(t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(t);
        assert_eq!(r.opcode, VfsOpcode::Stat);
        assert_eq!(r.request_id, rid);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 32);
        get_u64(&r.payload, 8)
    }

    fn queue_raw_read_content(
        t: &mut QueueServeTransport,
        pid: ProcessId,
        rid: u64,
        h: VfsHandle,
        len: usize,
    ) -> Vec<u8> {
        let frame = serve_frame(
            VfsOpcode::Seek,
            rid,
            pid,
            h,
            0,
            SeekWhence::Set.raw() as u64,
            b"",
            None,
        );
        queue_raw_send(t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(t);
        assert_eq!(r.request_id, rid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let frame = serve_frame(VfsOpcode::Read, rid + 1, pid, h, len as u64, 0, b"", None);
        queue_raw_send(t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(t);
        assert_eq!(r.opcode, VfsOpcode::Read);
        assert_eq!(r.request_id, rid + 1);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 0), len as u64);
        let mut first = [0u8; WIRE_FRAME_BYTES];
        t.queue.recv_frame(&mut first).unwrap();
        let total_len = get_u32(&first, 4) as usize;
        let total = data_encoded_len(total_len).unwrap();
        let mut wire_bytes = first.to_vec();
        wire_bytes.resize(total, 0);
        for chunk in wire_bytes[WIRE_FRAME_BYTES..].chunks_mut(WIRE_FRAME_BYTES) {
            t.queue.recv_frame(chunk).unwrap();
        }
        let mut out = vec![0u8; total_len];
        decode_data(&wire_bytes, &mut out).unwrap();
        assert_eq!(out.len(), len);
        out
    }

    fn queue_raw_create_hello(
        t: &mut QueueServeTransport,
        pid: ProcessId,
        rid: u64,
        path: &[u8],
    ) -> VfsHandle {
        let mode = FileMode::new_regular(0o644);
        let frame = serve_frame(
            VfsOpcode::Open,
            rid,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
            u64::from(mode.raw()),
            path,
            None,
        );
        queue_raw_send(t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(t);
        assert_eq!(r.request_id, rid);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let h = VfsHandle::new(get_u64(&r.payload, 0));
        assert_ne!(h, VfsHandle::INVALID);
        let frame = serve_frame(VfsOpcode::Write, rid + 1, pid, h, 5, 0, b"", None);
        queue_raw_send(t, &frame);
        let mut trailer = vec![0u8; WIRE_DATA_BUF_BYTES];
        let n = encode_data(&mut trailer, b"HELLO").unwrap();
        queue_raw_send(t, &trailer[..n]);
        t.pump(Some(5)).unwrap();
        let r = queue_raw_reply(t);
        assert_eq!(r.request_id, rid + 1);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 0), 5);
        h
    }

    // Pin 1: partial frame batch. A send of fewer than 8 words
    // is refused InvalidMessageSize and queues nothing (WordFrameQueue
    // contract), so the pump sees WouldBlock and serve never runs.
    // A multi-frame batch split across pump calls (only the first
    // of the declared frames queued) is consumed by the pump up to
    // the missing frame, then refused WouldBlock. Because the
    // pump body has no reassembly buffer (every recv uses ?), the
    // torn batch is abandoned rather than resumed: no reply is
    // queued and the CREATE is never dispatched.
    #[test]
    fn serve_queue_partial_frame_and_split_batch_refused_before_dispatch() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let mode = FileMode::new_regular(0o644);
        let frame = serve_frame(
            VfsOpcode::Open,
            601,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
            u64::from(mode.raw()),
            b"/splitfile",
            None,
        );
        assert_eq!(frame.len(), 2 * WIRE_FRAME_BYTES);
        let words = frame_to_words(&frame[..WIRE_FRAME_BYTES]).unwrap();
        assert_eq!(
            t.queue.send_words(&words[..7]),
            Err(VfsError::InvalidMessageSize)
        );
        assert_eq!(t.queue.queued_frames(), 0);
        assert_eq!(t.queue.sent_frames(), 0);
        assert_eq!(t.queue.received_frames(), 0);
        assert_eq!(t.pump(None), Err(VfsError::WouldBlock));
        assert_eq!(t.queue.sent_frames(), 0);
        assert_eq!(t.queue.received_frames(), 0);
        t.queue.send_frame(&frame[..WIRE_FRAME_BYTES]).unwrap();
        assert_eq!(t.queue.queued_frames(), 1);
        assert_eq!(t.pump(None), Err(VfsError::WouldBlock));
        assert_eq!(t.queue.sent_frames(), 1);
        assert_eq!(t.queue.received_frames(), 1);
        assert_eq!(t.queue.queued_frames(), 0);
        assert_eq!(
            serve_twin_probe_size(&mut t.server, pid, 610, b"/splitfile"),
            None
        );
        assert_eq!(t.queue.sent_frames(), 1);
        assert_eq!(t.queue.received_frames(), 1);
        assert_eq!(t.queue.queued_frames(), 0);
    }

    // Pin 2: request_id label demux on the queue. Every raw
    // exchange queues one batch, pumps once, and the first reply
    // batch received must carry the exact request id, pid, and
    // opcode queued, on success and on an error reply alike.
    #[test]
    fn serve_queue_reply_label_equals_request_id_per_exchange() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let mode = FileMode::new_regular(0o644);
        let frame = serve_frame(
            VfsOpcode::Open,
            201,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
            u64::from(mode.raw()),
            b"/label",
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Open);
        assert_eq!(r.request_id, 201);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 8);
        let h = VfsHandle::new(get_u64(&r.payload, 0));
        assert_ne!(h, VfsHandle::INVALID);
        queue_raw_assert_drained(&t);
        let frame = serve_frame(VfsOpcode::Stat, 202, pid, h, 0, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Stat);
        assert_eq!(r.request_id, 202);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 32);
        assert_eq!(get_u64(&r.payload, 8), 0);
        queue_raw_assert_drained(&t);
        let frame = serve_frame(
            VfsOpcode::Open,
            203,
            pid,
            VfsHandle::INVALID,
            u64::from(OpenFlags::RDONLY.raw()),
            0,
            b"/missing",
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Open);
        assert_eq!(r.request_id, 203);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());
        queue_raw_assert_drained(&t);
        let frame = serve_frame(VfsOpcode::Close, 204, pid, h, 0, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Close);
        assert_eq!(r.request_id, 204);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 0);
        queue_raw_assert_drained(&t);
    }

    // Pin 3: interleaved second client pid. Frame batches from
    // pid1 and pid2 are queued back-to-back before any pump runs.
    // The drain is two pump calls back-to-back (one request batch
    // per pump in this transport shape), run before any reply is
    // received, as a guest entry loop would drain a queued backlog.
    // Replies must arrive in queue order with their own request
    // id, pid, and opcode, in both interleavings.
    #[test]
    fn serve_queue_interleaved_pids_batched_back_to_back_route_in_order() {
        let (srv, pid1, pid2) = make_delegation_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let mode = FileMode::new_regular(0o644);
        let frame = serve_frame(
            VfsOpcode::Open,
            301,
            pid1,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
            u64::from(mode.raw()),
            b"/shared",
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.request_id, 301);
        assert_eq!(r.pid, pid1);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let h1 = VfsHandle::new(get_u64(&r.payload, 0));
        assert_ne!(h1, VfsHandle::INVALID);
        queue_raw_assert_drained(&t);
        let stat_a = serve_frame(VfsOpcode::Stat, 302, pid1, h1, 0, 0, b"", None);
        let open_b = serve_frame(
            VfsOpcode::Open,
            303,
            pid2,
            VfsHandle::INVALID,
            u64::from(OpenFlags::RDONLY.raw()),
            0,
            b"/shared",
            None,
        );
        queue_raw_send(&mut t, &stat_a);
        queue_raw_send(&mut t, &open_b);
        assert_eq!(
            t.queue.queued_frames(),
            stat_a.len() / WIRE_FRAME_BYTES + open_b.len() / WIRE_FRAME_BYTES
        );
        t.pump(None).unwrap();
        t.pump(None).unwrap();
        let ra = queue_raw_reply(&mut t);
        assert_eq!(ra.opcode, VfsOpcode::Stat);
        assert_eq!(ra.request_id, 302);
        assert_eq!(ra.pid, pid1);
        assert_eq!(ra.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(ra.payload_size, 32);
        assert_eq!(get_u64(&ra.payload, 8), 0);
        let rb = queue_raw_reply(&mut t);
        assert_eq!(rb.opcode, VfsOpcode::Open);
        assert_eq!(rb.request_id, 303);
        assert_eq!(rb.pid, pid2);
        assert_eq!(rb.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(rb.payload_size, 8);
        let h2 = VfsHandle::new(get_u64(&rb.payload, 0));
        assert_ne!(h2, VfsHandle::INVALID);
        assert_ne!(h2, h1);
        queue_raw_assert_drained(&t);
        let open_c = serve_frame(
            VfsOpcode::Open,
            304,
            pid2,
            VfsHandle::INVALID,
            u64::from(OpenFlags::RDONLY.raw()),
            0,
            b"/shared",
            None,
        );
        let stat_d = serve_frame(VfsOpcode::Stat, 305, pid1, h1, 0, 0, b"", None);
        queue_raw_send(&mut t, &open_c);
        queue_raw_send(&mut t, &stat_d);
        assert_eq!(
            t.queue.queued_frames(),
            open_c.len() / WIRE_FRAME_BYTES + stat_d.len() / WIRE_FRAME_BYTES
        );
        t.pump(None).unwrap();
        t.pump(None).unwrap();
        let rc = queue_raw_reply(&mut t);
        assert_eq!(rc.opcode, VfsOpcode::Open);
        assert_eq!(rc.request_id, 304);
        assert_eq!(rc.pid, pid2);
        assert_eq!(rc.result.raw(), VfsResultCode::SUCCESS.raw());
        let h3 = VfsHandle::new(get_u64(&rc.payload, 0));
        assert_ne!(h3, VfsHandle::INVALID);
        let rd = queue_raw_reply(&mut t);
        assert_eq!(rd.opcode, VfsOpcode::Stat);
        assert_eq!(rd.request_id, 305);
        assert_eq!(rd.pid, pid1);
        assert_eq!(rd.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&rd.payload, 8), 0);
        queue_raw_assert_drained(&t);
    }

    // Pin 4: oversize write of 4097 bytes over the queue. The
    // typed QueueServeTransport leg refuses at wire staging with
    // FileTooLarge before anything is queued (test region storage
    // is 8192, so the region validates; the 4096 data-plane cap is
    // the refusal). The wire leg queues a raw Write frame with
    // aux0 4097 and pumps it: serve_wire_request checks the cap
    // before the trailer match, so a FileTooLarge reply is queued
    // and nothing is dispatched. No trailer is queued on the wire
    // leg because encode_data itself refuses a 4097 payload. The
    // fs view (size and contents) is unchanged after both legs.
    #[test]
    fn serve_queue_oversize_write_4097_refused_filetoolarge_zero_mutation() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let h = queue_raw_create_hello(&mut t, pid, 401, b"/bigwrite");
        queue_raw_assert_drained(&t);
        let big = [b'x'; 4097];
        t.mem.register_readonly(0x4000, &big).unwrap();
        let sent_before = t.queue.sent_frames();
        let received_before = t.queue.received_frames();
        let rsp = t.send_write(&WriteRequest {
            header: hdr(VfsOpcode::Write, 403, pid, WriteRequest::payload_size()),
            handle: h,
            buf: BufferRef::new(0x4000, 4097),
        });
        assert_eq!(rsp.header.request_id, 403);
        assert_eq!(rsp.header.pid, pid);
        assert_eq!(
            rsp.header.result.raw(),
            VfsError::FileTooLarge.to_result_code().raw()
        );
        assert_eq!(rsp.bytes, 0);
        assert_eq!(t.queue.sent_frames(), sent_before);
        assert_eq!(t.queue.received_frames(), received_before);
        assert_eq!(t.queue.queued_frames(), 0);
        let frame = serve_frame(VfsOpcode::Write, 404, pid, h, 4097, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Write);
        assert_eq!(r.request_id, 404);
        assert_eq!(r.pid, pid);
        assert_eq!(
            r.result.raw(),
            VfsError::FileTooLarge.to_result_code().raw()
        );
        assert_eq!(r.payload_size, 0);
        assert_eq!(get_u64(&r.payload, 0), 0);
        queue_raw_assert_drained(&t);
        assert_eq!(queue_raw_stat_size(&mut t, pid, 405, h), 5);
        assert_eq!(
            queue_raw_read_content(&mut t, pid, 406, h, 5),
            b"HELLO".to_vec()
        );
        queue_raw_assert_drained(&t);
    }

    // Pin 5: data trailer checksum corruption over the queue.
    // The pump drains the Write request frames plus the trailer
    // frames and runs decode_data before serve_wire_request, so a
    // checksum mismatch is a typed InvalidInput refusal with no
    // reply queued and no dispatch. Leg A corrupts a payload byte
    // (per-chunk checksum mismatch); leg B corrupts the trailer
    // total checksum field itself (whole-payload mismatch). The
    // fs view (size and contents) is unchanged after each leg.
    #[test]
    fn serve_queue_data_trailer_checksum_corruption_refused_zero_mutation() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let h = queue_raw_create_hello(&mut t, pid, 501, b"/trail");
        queue_raw_assert_drained(&t);
        let frame = serve_frame(VfsOpcode::Write, 503, pid, h, 5, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        let mut trailer = vec![0u8; WIRE_DATA_BUF_BYTES];
        let n = encode_data(&mut trailer, b"HELLO").unwrap();
        trailer[2 * WIRE_FRAME_BYTES] ^= 0xFF;
        queue_raw_send(&mut t, &trailer[..n]);
        assert_eq!(t.pump(Some(5)), Err(VfsError::InvalidInput));
        queue_raw_assert_drained(&t);
        assert_eq!(queue_raw_stat_size(&mut t, pid, 504, h), 5);
        let frame = serve_frame(VfsOpcode::Write, 505, pid, h, 5, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        let mut trailer = vec![0u8; WIRE_DATA_BUF_BYTES];
        let n = encode_data(&mut trailer, b"HELLO").unwrap();
        trailer[12] ^= 0xFF;
        queue_raw_send(&mut t, &trailer[..n]);
        assert_eq!(t.pump(Some(5)), Err(VfsError::InvalidInput));
        queue_raw_assert_drained(&t);
        assert_eq!(queue_raw_stat_size(&mut t, pid, 506, h), 5);
        assert_eq!(
            queue_raw_read_content(&mut t, pid, 507, h, 5),
            b"HELLO".to_vec()
        );
        queue_raw_assert_drained(&t);
    }

    // -- data leg pins (wave38 lane2) ------------------------------------
    //
    // Raw queue exchanges with data trailers in both directions at
    // the 4096 data-plane maximum, short-read trailer length
    // semantics near EOF, and the frame-only guest call shape
    // (None write data, zero-length staging buffer) that the
    // wave37 entry loop relies on.

    fn queue_raw_seek_set(
        t: &mut QueueServeTransport,
        pid: ProcessId,
        rid: u64,
        h: VfsHandle,
        offset: u64,
    ) {
        let frame = serve_frame(
            VfsOpcode::Seek,
            rid,
            pid,
            h,
            offset,
            SeekWhence::Set.raw() as u64,
            b"",
            None,
        );
        queue_raw_send(t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(t);
        assert_eq!(r.opcode, VfsOpcode::Seek);
        assert_eq!(r.request_id, rid);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 0), offset);
        queue_raw_assert_drained(t);
    }

    fn queue_raw_seek_cur(
        t: &mut QueueServeTransport,
        pid: ProcessId,
        rid: u64,
        h: VfsHandle,
    ) -> u64 {
        let frame = serve_frame(
            VfsOpcode::Seek,
            rid,
            pid,
            h,
            0,
            SeekWhence::Cur.raw() as u64,
            b"",
            None,
        );
        queue_raw_send(t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(t);
        assert_eq!(r.opcode, VfsOpcode::Seek);
        assert_eq!(r.request_id, rid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        queue_raw_assert_drained(t);
        get_u64(&r.payload, 0)
    }

    fn queue_raw_write_trailer(
        t: &mut QueueServeTransport,
        pid: ProcessId,
        rid: u64,
        h: VfsHandle,
        payload: &[u8],
    ) {
        let frame = serve_frame(
            VfsOpcode::Write,
            rid,
            pid,
            h,
            payload.len() as u64,
            0,
            b"",
            None,
        );
        queue_raw_send(t, &frame);
        let trailer = encode_data_ok(payload);
        queue_raw_send(t, &trailer);
        t.pump(Some(payload.len())).unwrap();
        let r = queue_raw_reply(t);
        assert_eq!(r.opcode, VfsOpcode::Write);
        assert_eq!(r.request_id, rid);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 8);
        assert_eq!(get_u64(&r.payload, 0), payload.len() as u64);
        queue_raw_assert_drained(t);
    }

    fn queue_raw_recv_trailer(t: &mut QueueServeTransport) -> (u32, u32, Vec<u8>) {
        let mut first = [0u8; WIRE_FRAME_BYTES];
        t.queue.recv_frame(&mut first).unwrap();
        assert_eq!(get_u32(&first, 0), WIRE_DATA_MAGIC);
        let total_len = get_u32(&first, 4);
        let chunk_count = get_u32(&first, 8);
        let total = data_encoded_len(total_len as usize).unwrap();
        let mut wire_bytes = first.to_vec();
        wire_bytes.resize(total, 0);
        for chunk in wire_bytes[WIRE_FRAME_BYTES..].chunks_mut(WIRE_FRAME_BYTES) {
            t.queue.recv_frame(chunk).unwrap();
        }
        let mut out = vec![0xEEu8; total_len as usize];
        let decoded = decode_data(&wire_bytes, &mut out).unwrap();
        assert_eq!(decoded, total_len as usize);
        (total_len, chunk_count, out)
    }

    fn queue_raw_create_file(
        t: &mut QueueServeTransport,
        pid: ProcessId,
        rid: u64,
        path: &[u8],
    ) -> VfsHandle {
        let frame = serve_frame(
            VfsOpcode::Open,
            rid,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
            u64::from(FileMode::new_regular(0o644).raw()),
            path,
            None,
        );
        queue_raw_send(t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(t);
        assert_eq!(r.opcode, VfsOpcode::Open);
        assert_eq!(r.request_id, rid);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let h = VfsHandle::new(get_u64(&r.payload, 0));
        assert_ne!(h, VfsHandle::INVALID);
        queue_raw_assert_drained(t);
        h
    }

    #[test]
    fn serve_queue_data_trailer_4096_both_ways_byte_equal() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let pattern = data_pattern(4096);
        assert_eq!(pattern.len(), WIRE_DATA_MAX_LEN);
        assert_eq!(data_encoded_len(4096), Some(8256));
        let h = queue_raw_create_file(&mut t, pid, 701, b"/data4096");

        // Client data to serve: one request frame plus the encoded
        // 4096 trailer (129 frames) queued before the pump runs.
        // The pump decode_data step verifies both checksums before
        // serve_wire_request dispatches the write.
        let frame = serve_frame(VfsOpcode::Write, 702, pid, h, 4096, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        let trailer = encode_data_ok(&pattern);
        assert_eq!(trailer.len(), 8256);
        queue_raw_send(&mut t, &trailer);
        assert_eq!(t.queue.queued_frames(), 1 + 129);
        t.pump(Some(4096)).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Write);
        assert_eq!(r.request_id, 702);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 8);
        assert_eq!(get_u64(&r.payload, 0), 4096);
        queue_raw_assert_drained(&t);
        assert_eq!(queue_raw_stat_size(&mut t, pid, 703, h), 4096);

        // Serve data to client: seek to zero, read 4096 back. The
        // reply trailer queued by the pump is received frame by
        // frame and decode_data verifies the per-chunk and total
        // checksums client-side before the bytes are compared.
        queue_raw_seek_set(&mut t, pid, 704, h, 0);
        let frame = serve_frame(VfsOpcode::Read, 705, pid, h, 4096, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Read);
        assert_eq!(r.request_id, 705);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 8);
        assert_eq!(get_u64(&r.payload, 0), 4096);
        assert_eq!(t.queue.queued_frames(), 129);
        let (total_len, chunk_count, decoded) = queue_raw_recv_trailer(&mut t);
        assert_eq!(total_len, 4096);
        assert_eq!(chunk_count, 64);
        assert_eq!(decoded, pattern);
        queue_raw_assert_drained(&t);
        assert_eq!(queue_raw_seek_cur(&mut t, pid, 706, h), 4096);
    }

    #[test]
    fn serve_queue_short_read_near_eof_trailer_length_semantics() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let pattern = data_pattern(4096);
        let h = queue_raw_create_file(&mut t, pid, 801, b"/shortread");
        queue_raw_write_trailer(&mut t, pid, 802, h, &pattern);
        assert_eq!(queue_raw_stat_size(&mut t, pid, 803, h), 4096);

        // Direct serve body: seek to 4090 and request 4096. The
        // reply body and the staged data both carry only the six
        // bytes before EOF, and an encoded trailer over those six
        // bytes declares total_len 6 with one chunk (192 bytes).
        let mut data = vec![0u8; 4096];
        let frame = serve_frame(
            VfsOpcode::Seek,
            804,
            pid,
            h,
            4090,
            SeekWhence::Set.raw() as u64,
            b"",
            None,
        );
        let r = serve_call(&mut t.server, &frame, None, &mut data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 0), 4090);
        let frame = serve_frame(VfsOpcode::Read, 805, pid, h, 4096, 0, b"", None);
        let r = serve_call(&mut t.server, &frame, None, &mut data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 8);
        assert_eq!(get_u64(&r.payload, 0), 6);
        assert_eq!(r.outcome.data_len, 6);
        assert_eq!(&data[..6], &pattern[4090..]);
        let encoded6 = encode_data_ok(&data[..r.outcome.data_len]);
        assert_eq!(encoded6.len(), data_encoded_len(6).unwrap());
        assert_eq!(encoded6.len(), 192);
        assert_eq!(get_u32(&encoded6, 4), 6);
        assert_eq!(get_u32(&encoded6, 8), 1);
        let mut back6 = vec![0u8; 6];
        assert_eq!(decode_data(&encoded6, &mut back6).unwrap(), 6);
        assert_eq!(back6, pattern[4090..].to_vec());

        // Queue and pump body: the same short read queues a reply
        // body of six bytes plus a trailer whose header declares
        // total_len 6 and one chunk, spanning three frames.
        queue_raw_seek_set(&mut t, pid, 806, h, 4090);
        let frame = serve_frame(VfsOpcode::Read, 807, pid, h, 4096, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Read);
        assert_eq!(r.request_id, 807);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 8);
        assert_eq!(get_u64(&r.payload, 0), 6);
        assert_eq!(t.queue.queued_frames(), 3);
        let (total_len, chunk_count, decoded) = queue_raw_recv_trailer(&mut t);
        assert_eq!(total_len, 6);
        assert_eq!(chunk_count, 1);
        assert_eq!(decoded, pattern[4090..].to_vec());
        queue_raw_assert_drained(&t);

        // At EOF exactly: zero reply bytes and a header-only
        // trailer (total_len 0, zero chunks, one frame). The file
        // offset stays at EOF after the empty read.
        queue_raw_seek_set(&mut t, pid, 808, h, 4096);
        let frame = serve_frame(VfsOpcode::Read, 809, pid, h, 4096, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.request_id, 809);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 0), 0);
        assert_eq!(t.queue.queued_frames(), 1);
        let (total_len, chunk_count, decoded) = queue_raw_recv_trailer(&mut t);
        assert_eq!(total_len, 0);
        assert_eq!(chunk_count, 0);
        assert!(decoded.is_empty());
        queue_raw_assert_drained(&t);
        assert_eq!(queue_raw_seek_cur(&mut t, pid, 810, h), 4096);

        // Past EOF: the same zero-length trailer semantics hold and
        // the offset stays where the seek placed it.
        queue_raw_seek_set(&mut t, pid, 811, h, 5000);
        let frame = serve_frame(VfsOpcode::Read, 812, pid, h, 100, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.request_id, 812);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 0), 0);
        assert_eq!(t.queue.queued_frames(), 1);
        let (total_len, chunk_count, decoded) = queue_raw_recv_trailer(&mut t);
        assert_eq!(total_len, 0);
        assert_eq!(chunk_count, 0);
        assert!(decoded.is_empty());
        queue_raw_assert_drained(&t);
        assert_eq!(queue_raw_seek_cur(&mut t, pid, 813, h), 5000);
    }

    #[test]
    fn serve_frame_only_guest_shape_write_refused_read_zero_stage() {
        let (mut srv, pid) = make_server();
        let mut data = [0u8; 16];
        let mut no_data: [u8; 0] = [];
        let frame = serve_frame(
            VfsOpcode::Open,
            901,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
            u64::from(FileMode::new_regular(0o644).raw()),
            b"/guest",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let h = VfsHandle::new(get_u64(&r.payload, 0));
        assert_ne!(h, VfsHandle::INVALID);
        let frame = serve_frame(VfsOpcode::Write, 902, pid, h, 5, 0, b"", None);
        let r = serve_call(&mut srv, &frame, Some(b"HELLO"), &mut data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 0), 5);

        // Guest shape on Write: nonzero count, None data, zero
        // staging buffer. Serve refuses with a typed
        // InvalidMessageSize reply before dispatch. The file size,
        // the file offset, and the file bytes are all unchanged.
        let frame = serve_frame(
            VfsOpcode::Seek,
            903,
            pid,
            h,
            0,
            SeekWhence::Set.raw() as u64,
            b"",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut no_data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let frame = serve_frame(VfsOpcode::Write, 904, pid, h, 3, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut no_data);
        assert_eq!(
            r.result.raw(),
            VfsError::InvalidMessageSize.to_result_code().raw()
        );
        assert_eq!(r.payload_size, 0);
        assert_eq!(get_u64(&r.payload, 0), 0);
        assert_eq!(r.outcome.data_len, 0);
        assert!(r.outcome.reply_len > 0);
        let frame = serve_frame(
            VfsOpcode::Seek,
            905,
            pid,
            h,
            0,
            SeekWhence::Cur.raw() as u64,
            b"",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut no_data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 0), 0);
        let frame = serve_frame(VfsOpcode::Stat, 906, pid, h, 0, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut no_data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 8), 5);

        // Guest shape on Read: nonzero count, None data, zero
        // staging buffer. This shape is not refused: serve stages
        // zero bytes with a success reply and does not advance the
        // file offset. A staged read right after returns the same
        // bytes the refused write left in place.
        let frame = serve_frame(VfsOpcode::Read, 907, pid, h, 5, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut no_data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 8);
        assert_eq!(get_u64(&r.payload, 0), 0);
        assert_eq!(r.outcome.data_len, 0);
        let frame = serve_frame(
            VfsOpcode::Seek,
            908,
            pid,
            h,
            0,
            SeekWhence::Cur.raw() as u64,
            b"",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut no_data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 0), 0);
        let frame = serve_frame(VfsOpcode::Read, 909, pid, h, 5, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.outcome.data_len, 5);
        assert_eq!(&data[..5], b"HELLO");
        let frame = serve_frame(
            VfsOpcode::Seek,
            910,
            pid,
            h,
            0,
            SeekWhence::Cur.raw() as u64,
            b"",
            None,
        );
        let r = serve_call(&mut srv, &frame, None, &mut data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 0), 5);

        // Boundary of the guest shape: a zero-count Write with
        // None data and a zero buffer carries no bytes to stage,
        // so it serves successfully with zero bytes written and
        // no mutation of size or contents.
        let frame = serve_frame(VfsOpcode::Write, 911, pid, h, 0, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut no_data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 8);
        assert_eq!(get_u64(&r.payload, 0), 0);
        assert_eq!(r.outcome.data_len, 0);
        let frame = serve_frame(VfsOpcode::Stat, 912, pid, h, 0, 0, b"", None);
        let r = serve_call(&mut srv, &frame, None, &mut no_data);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 8), 5);
    }

    // -- reply-send refusal session (wave39 lane2) ---------------------
    //
    // Guest analogue: vfs_server_serve_one dispatches via
    // serve_wire_request, then send_words on the reply endpoint
    // either queues the reply batch or fails, in which case the
    // refusal arm yields and returns and the entry loop calls
    // serve_one again. The pump here is that server leg: dispatch
    // has already run when the reply send is refused, the batch
    // is abandoned, and the next pump serves normally. There is
    // no Unavailable variant in VfsError; the typed refusal this
    // harness surfaces is WouldBlock (the queue not-ready error),
    // propagated unchanged through exchange into the typed
    // response header, so the client observes WouldBlock.

    fn queue_session_mem() -> MockUserMemory {
        let mut mem = MockUserMemory::new();
        mem.register_readonly(0x1000, b"/replyrefuse").unwrap();
        mem.register_readonly(0x1100, b"/").unwrap();
        mem.register_writable(0x2000, 128).unwrap();
        mem.register_readonly(0x3000, b"HELLO").unwrap();
        mem
    }

    fn queue_session_create_write(client: &mut VfsClient<QueueServeTransport>) -> FileDescriptor {
        let fd = client
            .create(
                PathRef::new(0x1000, 12),
                OpenFlags::RDWR | OpenFlags::CREATE,
                FileMode::new_regular(0o644),
            )
            .unwrap();
        assert_eq!(client.write(fd, BufferRef::new(0x3000, 5)).unwrap(), 5);
        assert_eq!(client.transport_mut().queue().queued_frames(), 0);
        assert_eq!(
            client.transport_mut().queue().sent_frames(),
            client.transport_mut().queue().received_frames()
        );
        assert_eq!(client.stat(fd).unwrap().size, 5);
        fd
    }

    fn queue_session_open_root(client: &mut VfsClient<QueueServeTransport>) -> FileDescriptor {
        client
            .open(
                PathRef::new(0x1100, 1),
                OpenFlags::RDONLY | OpenFlags::DIRECTORY,
                FileMode::new_directory(0o755),
            )
            .unwrap()
    }

    fn queue_session_list_root(
        client: &mut VfsClient<QueueServeTransport>,
        dir_fd: FileDescriptor,
    ) -> Vec<Vec<u8>> {
        let mut names: Vec<Vec<u8>> = Vec::new();
        while let Some(entry) = client.readdir(dir_fd).unwrap() {
            let name_len = entry.name_len as usize;
            names.push(entry.name[..name_len].to_vec());
        }
        names
    }

    #[test]
    fn serve_queue_reply_send_refusal_abandons_reply_loop_survives() {
        let (srv, pid) = make_server();
        let mut client = VfsClient::new(pid, QueueServeTransport::new(srv, queue_session_mem()));
        let fd = queue_session_create_write(&mut client);
        let dir_fd = queue_session_open_root(&mut client);

        // Refuse the first reply frame of the readdir reply. The
        // pump has dispatched the readdir, then the reply send is
        // refused before any frame is queued; exchange propagates
        // the typed WouldBlock into the ReadDirResponse header.
        client.transport_mut().refuse_reply_send_in(1);
        match client.readdir(dir_fd) {
            Err(e) => assert_eq!(e, VfsError::WouldBlock),
            Ok(_) => panic!("refused reply send must surface as WouldBlock"),
        }
        assert_eq!(client.transport_mut().queue().queued_frames(), 0);
        assert_eq!(
            client.transport_mut().queue().sent_frames(),
            client.transport_mut().queue().received_frames()
        );

        // Filesystem state is unchanged by the abandoned reply:
        // same size, same contents, offset untouched by readdir.
        assert_eq!(client.stat(fd).unwrap().size, 5);
        assert_eq!(client.seek(fd, 0, SeekWhence::Set).unwrap(), 0);
        assert_eq!(client.read(fd, BufferRef::new(0x2000, 5)).unwrap(), 5);
        let delivered = client
            .transport_mut()
            .memory()
            .read_path(PathRef::new(0x2000, 5))
            .unwrap()
            .as_bytes()
            .to_vec();
        assert_eq!(delivered, b"HELLO".to_vec());

        // The server loop survives: clear the refusal, and the
        // next requests serve. The abandoned readdir dispatch
        // advanced the old dir handle offset, so list through a
        // fresh dir handle, which must see the session file.
        client.transport_mut().clear_reply_send_refusal();
        client.close(dir_fd).unwrap();
        let dir_fd = queue_session_open_root(&mut client);
        let names = queue_session_list_root(&mut client, dir_fd);
        assert!(names.iter().any(|n| n.as_slice() == b"replyrefuse"));
        client.close(dir_fd).unwrap();
        client.close(fd).unwrap();
        assert_eq!(client.open_fd_count(), 0);
        assert_eq!(client.transport_mut().queue().queued_frames(), 0);
        assert_eq!(
            client.transport_mut().queue().sent_frames(),
            client.transport_mut().queue().received_frames()
        );
    }

    #[test]
    fn serve_queue_reply_label_mismatch_refused_client_side() {
        let (srv, pid) = make_server();
        let mut client = VfsClient::new(pid, QueueServeTransport::new(srv, queue_session_mem()));
        let fd = queue_session_create_write(&mut client);
        let dir_fd = queue_session_open_root(&mut client);

        // Queue a reply batch whose request_id label is wrong by
        // one. The client leg of exchange decodes the whole batch,
        // then refuses on the label check (request_id or pid
        // mismatch is InvalidInput), before any payload is used.
        client.transport_mut().tamper_next_reply_rid(1);
        match client.readdir(dir_fd) {
            Err(e) => assert_eq!(e, VfsError::InvalidInput),
            Ok(_) => panic!("wrong reply label must be refused client-side"),
        }
        // The tampered batch was fully consumed before refusal, so
        // the queue is drained and balanced.
        assert_eq!(client.transport_mut().queue().queued_frames(), 0);
        assert_eq!(
            client.transport_mut().queue().sent_frames(),
            client.transport_mut().queue().received_frames()
        );

        // Filesystem state unchanged and the next requests serve:
        // stat still reports the written file, and a fresh dir
        // handle lists it (the tamper was one-shot).
        assert_eq!(client.stat(fd).unwrap().size, 5);
        client.close(dir_fd).unwrap();
        let dir_fd = queue_session_open_root(&mut client);
        let names = queue_session_list_root(&mut client, dir_fd);
        assert!(names.iter().any(|n| n.as_slice() == b"replyrefuse"));
        client.close(dir_fd).unwrap();
        client.close(fd).unwrap();
        assert_eq!(client.open_fd_count(), 0);
        assert_eq!(client.transport_mut().queue().queued_frames(), 0);
        assert_eq!(
            client.transport_mut().queue().sent_frames(),
            client.transport_mut().queue().received_frames()
        );
    }

    // -- guest Read leg session (wave40 lane2) --------------------------
    //
    // Host-side model of the staged guest Read leg over the queue:
    // Open (create) plus Write setup, then one Read request batch,
    // one pump drain, and the reply batch followed by the data
    // trailer batch in the same drain. The client side receives
    // the reply first (label checked against the queued rid), then
    // the trailer frames, and decode_data verifies the per-chunk
    // and total checksums before the bytes are compared.

    #[test]
    fn serve_queue_guest_read_leg_reply_then_trailer_one_pump() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let pattern = data_pattern(600);
        let h = queue_raw_create_file(&mut t, pid, 3901, b"/guestread");
        queue_raw_write_trailer(&mut t, pid, 3902, h, &pattern);
        assert_eq!(queue_raw_stat_size(&mut t, pid, 3903, h), 600);
        queue_raw_seek_set(&mut t, pid, 3904, h, 100);

        // One Read batch queued, one pump drain. Before anything
        // is received, the queue holds the reply frames first and
        // the trailer frames second: 2 reply frames plus the
        // 9 frames of a 200-byte trailer (4 chunks).
        let frame = serve_frame(VfsOpcode::Read, 3905, pid, h, 200, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let reply_frames = reply_encoded_len(8).unwrap() / WIRE_FRAME_BYTES;
        let trailer_frames = data_encoded_len(200).unwrap() / WIRE_FRAME_BYTES;
        assert_eq!(reply_frames, 2);
        assert_eq!(trailer_frames, 9);
        assert_eq!(t.queue.queued_frames(), reply_frames + trailer_frames);

        // Reply batch first: label is the queued rid and pid.
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Read);
        assert_eq!(r.request_id, 3905);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 8);
        assert_eq!(get_u64(&r.payload, 0), 200);
        assert_eq!(t.queue.queued_frames(), trailer_frames);

        // Trailer frames second, received frame by frame. The
        // client decode_data step verifies both checksums: the
        // good wire bytes decode byte-equal to the file slice,
        // and a one-byte mutation in the first payload frame is
        // refused InvalidInput.
        let mut first = [0u8; WIRE_FRAME_BYTES];
        t.queue.recv_frame(&mut first).unwrap();
        assert_eq!(get_u32(&first, 0), WIRE_DATA_MAGIC);
        assert_eq!(get_u32(&first, 4), 200);
        assert_eq!(get_u32(&first, 8), 4);
        let total_len = get_u32(&first, 4) as usize;
        let total = data_encoded_len(total_len).unwrap();
        let mut wire_bytes = first.to_vec();
        wire_bytes.resize(total, 0);
        for chunk in wire_bytes[WIRE_FRAME_BYTES..].chunks_mut(WIRE_FRAME_BYTES) {
            t.queue.recv_frame(chunk).unwrap();
        }
        let mut out = vec![0u8; total_len];
        assert_eq!(decode_data(&wire_bytes, &mut out).unwrap(), 200);
        assert_eq!(out, pattern[100..300].to_vec());
        let mut corrupted = wire_bytes.clone();
        corrupted[2 * WIRE_FRAME_BYTES] ^= 0xFF;
        let mut scratch = vec![0u8; total_len];
        assert_eq!(
            decode_data(&corrupted, &mut scratch),
            Err(VfsError::InvalidInput)
        );
        queue_raw_assert_drained(&t);
        // Offset advanced by the bytes returned (200), from 100.
        assert_eq!(queue_raw_seek_cur(&mut t, pid, 3906, h), 300);
    }

    #[test]
    fn serve_queue_read_beyond_staging_eff_min_short_stage() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let pattern = data_pattern(4096);
        let h = queue_raw_create_file(&mut t, pid, 3911, b"/bigread");
        queue_raw_write_trailer(&mut t, pid, 3912, h, &pattern);
        queue_raw_seek_set(&mut t, pid, 3913, h, 0);

        // Pump staging is the 4096 data-plane maximum. A Read
        // asking for 8192 stages only eff bytes: the reply
        // payload, the trailer total_len, and the offset advance
        // all report the staged count, never the requested one.
        let frame = serve_frame(VfsOpcode::Read, 3914, pid, h, 8192, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        assert_eq!(t.queue.queued_frames(), 2 + 129);
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Read);
        assert_eq!(r.request_id, 3914);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 8);
        assert_eq!(get_u64(&r.payload, 0), 4096);
        let (total_len, chunk_count, decoded) = queue_raw_recv_trailer(&mut t);
        assert_eq!(total_len, 4096);
        assert_eq!(chunk_count, 64);
        assert_eq!(decoded, pattern);
        queue_raw_assert_drained(&t);
        assert_eq!(queue_raw_seek_cur(&mut t, pid, 3915, h), 4096);

        // The staged ceiling is not an EOF short read: asking
        // again from EOF stages zero bytes (header-only trailer)
        // and the offset stays at EOF.
        let frame = serve_frame(VfsOpcode::Read, 3916, pid, h, 8192, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.request_id, 3916);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 0), 0);
        assert_eq!(t.queue.queued_frames(), 1);
        let (total_len, chunk_count, decoded) = queue_raw_recv_trailer(&mut t);
        assert_eq!(total_len, 0);
        assert_eq!(chunk_count, 0);
        assert!(decoded.is_empty());
        queue_raw_assert_drained(&t);
        assert_eq!(queue_raw_seek_cur(&mut t, pid, 3917, h), 4096);

        // Direct serve pin for the staging-length term of the
        // minimum: a 16-byte staging buffer with a 100-byte
        // request stages 16 bytes per read and advances by 16,
        // leaving the remainder for the next read.
        let mut small = [0u8; 16];
        let frame = serve_frame(
            VfsOpcode::Seek,
            3918,
            pid,
            h,
            0,
            SeekWhence::Set.raw() as u64,
            b"",
            None,
        );
        let r = serve_call(&mut t.server, &frame, None, &mut small);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 0), 0);
        let frame = serve_frame(VfsOpcode::Read, 3919, pid, h, 100, 0, b"", None);
        let r = serve_call(&mut t.server, &frame, None, &mut small);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 8);
        assert_eq!(get_u64(&r.payload, 0), 16);
        assert_eq!(r.outcome.data_len, 16);
        assert_eq!(&small[..], &pattern[..16]);
        let encoded = encode_data_ok(&small);
        let mut back = vec![0u8; 16];
        assert_eq!(decode_data(&encoded, &mut back).unwrap(), 16);
        assert_eq!(back, pattern[..16].to_vec());
        let frame = serve_frame(
            VfsOpcode::Seek,
            3920,
            pid,
            h,
            0,
            SeekWhence::Cur.raw() as u64,
            b"",
            None,
        );
        let r = serve_call(&mut t.server, &frame, None, &mut small);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 0), 16);
        let frame = serve_frame(VfsOpcode::Read, 3921, pid, h, 100, 0, b"", None);
        let r = serve_call(&mut t.server, &frame, None, &mut small);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.outcome.data_len, 16);
        assert_eq!(&small[..], &pattern[16..32]);
    }

    // Read data leg over the in-process queue transport: the
    // client queues one Read batch, the server pump queues the
    // reply batch first and the data trailer second, and the
    // client drains the reply (decode_reply, via queue_raw_reply)
    // then the trailer (decode_data, via queue_raw_recv_trailer)
    // and compares the payload bytes to the known file contents.
    #[test]
    fn serve_queue_read_data_leg_known_bytes_reply_then_trailer() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let known: &[u8] = b"wave42-read-data-leg-known-bytes-0123456789";
        let h = queue_raw_create_file(&mut t, pid, 3991, b"/readleg");
        queue_raw_write_trailer(&mut t, pid, 3992, h, known);
        queue_raw_seek_set(&mut t, pid, 3993, h, 0);

        let frame = serve_frame(
            VfsOpcode::Read,
            3994,
            pid,
            h,
            known.len() as u64,
            0,
            b"",
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let reply_frames = reply_encoded_len(8).unwrap() / WIRE_FRAME_BYTES;
        let trailer_frames = data_encoded_len(known.len()).unwrap() / WIRE_FRAME_BYTES;
        assert_eq!(t.queue.queued_frames(), reply_frames + trailer_frames);

        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Read);
        assert_eq!(r.request_id, 3994);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 8);
        assert_eq!(get_u64(&r.payload, 0), known.len() as u64);
        assert_eq!(t.queue.queued_frames(), trailer_frames);

        let (total_len, chunk_count, decoded) = queue_raw_recv_trailer(&mut t);
        assert_eq!(total_len, known.len() as u32);
        assert_eq!(chunk_count, 1);
        assert_eq!(decoded, known);
        queue_raw_assert_drained(&t);
        assert_eq!(queue_raw_seek_cur(&mut t, pid, 3995, h), known.len() as u64);
    }

    // -- Lane1 cat spec steps (wave42 lane2 support) -------------------
    //
    // (1) handle_payload/u64_payload roundtrip as the client parse
    // (`VfsHandle::new(get_u64(.., 0))` / `get_u64(.., 0)`, see
    // QueueServeTransport::send_open/send_read) would see it after
    // an encode_reply/decode_reply frame roundtrip, including the
    // INVALID (raw 0) refusal shape: error result, header
    // payload_size 0, 8-byte zero body that parses to INVALID/0.
    #[test]
    fn wire_handle_u64_payload_roundtrip_client_parse_incl_invalid0_refusal() {
        let pid = ProcessId::new(1);
        for v in [0u64, 1, 42, 0xDEAD_BEEF, u64::MAX] {
            assert_eq!(get_u64(&u64_payload(v), 0), v);
            assert_eq!(u64_payload(v), v.to_le_bytes());
            let h = VfsHandle::new(v);
            assert_eq!(handle_payload(h), u64_payload(v));
            assert_eq!(VfsHandle::new(get_u64(&handle_payload(h), 0)), h);
            assert_eq!(h.is_valid(), v != 0);
        }
        assert_eq!(VfsHandle::INVALID.raw(), 0);
        assert_eq!(handle_payload(VfsHandle::INVALID), [0u8; 8]);

        // Success shapes through the reply frame: Open handle and
        // Read byte count (u64_payload) both parse back exactly.
        for (opcode, value) in [
            (VfsOpcode::Open, 77u64),
            (VfsOpcode::Read, 4096),
            (VfsOpcode::Write, 0),
        ] {
            let payload = if opcode == VfsOpcode::Open {
                handle_payload(VfsHandle::new(value))
            } else {
                u64_payload(value)
            };
            let mut wire = [0u8; WIRE_REPLY_BUF_BYTES];
            let n = encode_reply(
                &mut wire,
                opcode,
                501,
                pid,
                VfsResultCode::SUCCESS,
                8,
                &payload,
            )
            .unwrap();
            let dec = decode_reply(&wire[..n]).unwrap();
            assert_eq!(dec.opcode, opcode);
            assert_eq!(dec.request_id, 501);
            assert_eq!(dec.pid, pid);
            assert_eq!(dec.result.raw(), VfsResultCode::SUCCESS.raw());
            assert_eq!(dec.payload_size, 8);
            assert_eq!(dec.payload.len(), 8);
            assert_eq!(get_u64(dec.payload, 0), value);
            if opcode == VfsOpcode::Open {
                assert_eq!(VfsHandle::new(get_u64(dec.payload, 0)), VfsHandle::new(value));
            }
        }

        // Refusal shape as the client sees it: err_header carries
        // payload_size 0 while the body is still the 8-byte zeroed
        // serializer output, parsing to INVALID (Open) / 0 (Read).
        for opcode in [VfsOpcode::Open, VfsOpcode::Read] {
            let err = VfsError::NotFound;
            let payload = if opcode == VfsOpcode::Open {
                handle_payload(VfsHandle::INVALID)
            } else {
                u64_payload(0)
            };
            let mut wire = [0u8; WIRE_REPLY_BUF_BYTES];
            let n = encode_reply(
                &mut wire,
                opcode,
                502,
                pid,
                err.to_result_code(),
                0,
                &payload,
            )
            .unwrap();
            let dec = decode_reply(&wire[..n]).unwrap();
            assert!(dec.result.is_err());
            assert_eq!(dec.result.raw(), err.to_result_code().raw());
            assert_eq!(dec.payload_size, 0);
            assert_eq!(dec.payload.len(), 8);
            assert_eq!(get_u64(dec.payload, 0), 0);
            if opcode == VfsOpcode::Open {
                let parsed = VfsHandle::new(get_u64(dec.payload, 0));
                assert_eq!(parsed, VfsHandle::INVALID);
                assert!(!parsed.is_valid());
            }
        }
    }

    // (2) Multi-Read EOF (cat loop) on the queue transport: a file
    // larger than one Read request is drained by sequential Reads
    // of 256 bytes until a short read; concatenated trailer bytes
    // equal the file, the short read terminates the loop at EOF,
    // and a further Read at EOF returns zero bytes.
    #[test]
    fn serve_queue_cat_multi_read_eof_short_and_zero_terminate() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let pattern = data_pattern(1000);
        let h = queue_raw_create_file(&mut t, pid, 4101, b"/catmulti");
        queue_raw_write_trailer(&mut t, pid, 4102, h, &pattern);
        assert_eq!(queue_raw_stat_size(&mut t, pid, 4103, h), 1000);
        queue_raw_seek_set(&mut t, pid, 4104, h, 0);

        const STAGE: u64 = 256;
        let mut rid = 4105u64;
        let mut gathered: Vec<u8> = Vec::new();
        let mut reads = 0u32;
        let final_n: u64;
        loop {
            let frame = serve_frame(VfsOpcode::Read, rid, pid, h, STAGE, 0, b"", None);
            queue_raw_send(&mut t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(&mut t);
            assert_eq!(r.opcode, VfsOpcode::Read);
            assert_eq!(r.request_id, rid);
            assert_eq!(r.pid, pid);
            assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
            assert_eq!(r.payload_size, 8);
            let n = get_u64(&r.payload, 0);
            let (total_len, _chunks, decoded) = queue_raw_recv_trailer(&mut t);
            assert_eq!(total_len as u64, n);
            assert_eq!(decoded.len() as u64, n);
            gathered.extend_from_slice(&decoded);
            queue_raw_assert_drained(&t);
            reads += 1;
            rid += 1;
            assert!(reads <= 10, "cat loop must terminate on a short read");
            if n < STAGE {
                final_n = n;
                break;
            }
        }
        assert_eq!(reads, 4);
        assert_eq!(final_n, 1000 % STAGE);
        assert_eq!(gathered, pattern);
        assert_eq!(queue_raw_seek_cur(&mut t, pid, rid, h), 1000);
        rid += 1;

        // Terminating zero read at EOF: zero bytes, empty trailer,
        // offset unchanged.
        let frame = serve_frame(VfsOpcode::Read, rid, pid, h, STAGE, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.request_id, rid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 0), 0);
        let (total_len, chunk_count, decoded) = queue_raw_recv_trailer(&mut t);
        assert_eq!(total_len, 0);
        assert_eq!(chunk_count, 0);
        assert!(decoded.is_empty());
        queue_raw_assert_drained(&t);
        assert_eq!(queue_raw_seek_cur(&mut t, pid, rid + 1, h), 1000);
    }

    // (3) Full cat lifecycle on the queue transport, mirroring the
    // shell `cat` sequence: open RDONLY and capture the handle from
    // the Open reply payload, read in 256-byte stages until a short
    // read, close, then a second Read on the closed handle is
    // refused (BadHandle, zero bytes, no trailer) and an Open of a
    // missing path is refused (NotFound, INVALID handle payload).
    #[test]
    fn serve_queue_cat_open_read_until_short_close_then_refused() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let pattern = data_pattern(600);
        let wh = queue_raw_create_file(&mut t, pid, 4201, b"/catlife");
        queue_raw_write_trailer(&mut t, pid, 4202, wh, &pattern);
        let frame = serve_frame(VfsOpcode::Close, 4203, pid, wh, 0, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Close);
        assert_eq!(r.request_id, 4203);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 0);
        queue_raw_assert_drained(&t);

        // Cat open: capture the handle from the reply payload.
        let frame = serve_frame(
            VfsOpcode::Open,
            4204,
            pid,
            VfsHandle::INVALID,
            u64::from(OpenFlags::RDONLY.raw()),
            0,
            b"/catlife",
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Open);
        assert_eq!(r.request_id, 4204);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 8);
        let h = VfsHandle::new(get_u64(&r.payload, 0));
        assert_ne!(h, VfsHandle::INVALID);
        assert_eq!(h.raw(), get_u64(&r.payload, 0));
        queue_raw_assert_drained(&t);

        // Read until short, gathering the data-trailer bytes.
        const STAGE: u64 = 256;
        let mut rid = 4205u64;
        let mut gathered: Vec<u8> = Vec::new();
        let mut reads = 0u32;
        let final_n: u64;
        loop {
            let frame = serve_frame(VfsOpcode::Read, rid, pid, h, STAGE, 0, b"", None);
            queue_raw_send(&mut t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(&mut t);
            assert_eq!(r.opcode, VfsOpcode::Read);
            assert_eq!(r.request_id, rid);
            assert_eq!(r.pid, pid);
            assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
            assert_eq!(r.payload_size, 8);
            let n = get_u64(&r.payload, 0);
            let (total_len, _chunks, decoded) = queue_raw_recv_trailer(&mut t);
            assert_eq!(total_len as u64, n);
            assert_eq!(decoded.len() as u64, n);
            gathered.extend_from_slice(&decoded);
            queue_raw_assert_drained(&t);
            reads += 1;
            rid += 1;
            assert!(reads <= 10, "cat loop must terminate on a short read");
            if n < STAGE {
                final_n = n;
                break;
            }
        }
        assert_eq!(reads, 3);
        assert_eq!(final_n, 600 % STAGE);
        assert_eq!(gathered, pattern);

        // Close the cat handle.
        let frame = serve_frame(VfsOpcode::Close, rid, pid, h, 0, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Close);
        assert_eq!(r.request_id, rid);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 0);
        queue_raw_assert_drained(&t);
        rid += 1;

        // Second Read on the closed handle is refused: BadHandle,
        // zero bytes in the payload, and no data trailer queued.
        let frame = serve_frame(VfsOpcode::Read, rid, pid, h, STAGE, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Read);
        assert_eq!(r.request_id, rid);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsError::BadHandle.to_result_code().raw());
        assert_eq!(r.payload_size, 0);
        assert_eq!(r.payload.len(), 8);
        assert_eq!(get_u64(&r.payload, 0), 0);
        queue_raw_assert_drained(&t);
        rid += 1;

        // Open of a missing path is refused with the INVALID shape:
        // NotFound result and an INVALID (zero) handle payload.
        let frame = serve_frame(
            VfsOpcode::Open,
            rid,
            pid,
            VfsHandle::INVALID,
            u64::from(OpenFlags::RDONLY.raw()),
            0,
            b"/catmissing",
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Open);
        assert_eq!(r.request_id, rid);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());
        assert_eq!(r.payload_size, 0);
        assert_eq!(r.payload.len(), 8);
        assert_eq!(VfsHandle::new(get_u64(&r.payload, 0)), VfsHandle::INVALID);
        assert_eq!(get_u64(&r.payload, 0), VfsHandle::INVALID.raw());
        queue_raw_assert_drained(&t);
    }

    // Wave12 lane2: queue-transport write roundtrip. Create a
    // file, write known bytes through the queue write-trailer
    // helper, close, reopen the same path, and read the bytes
    // back, pinning byte equality and the seek position at each
    // step (fresh handle at 0, advanced past the payload after
    // the write and again after the readback).
    #[test]
    fn serve_queue_write_roundtrip_reopen_readback_seek() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let payload = data_pattern(200);
        let path: &[u8] = b"/roundtrip";
        let mut rid = 5001u64;

        // Create, then write the known bytes via the trailer.
        let h1 = queue_raw_create_file(&mut t, pid, rid, path);
        rid += 1;
        queue_raw_write_trailer(&mut t, pid, rid, h1, &payload);
        rid += 1;
        assert_eq!(queue_raw_seek_cur(&mut t, pid, rid, h1), 200);
        rid += 1;
        assert_eq!(queue_raw_stat_size(&mut t, pid, rid, h1), 200);
        rid += 1;

        // Close the writer handle.
        let frame = serve_frame(VfsOpcode::Close, rid, pid, h1, 0, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Close);
        assert_eq!(r.request_id, rid);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 0);
        queue_raw_assert_drained(&t);
        rid += 1;

        // Reopen the same path read-write (no CREATE): the fresh
        // handle starts at offset 0 and sees the written size.
        let frame = serve_frame(
            VfsOpcode::Open,
            rid,
            pid,
            VfsHandle::INVALID,
            u64::from(OpenFlags::RDWR.raw()),
            0,
            path,
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Open);
        assert_eq!(r.request_id, rid);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let h2 = VfsHandle::new(get_u64(&r.payload, 0));
        assert_ne!(h2, VfsHandle::INVALID);
        queue_raw_assert_drained(&t);
        rid += 1;
        assert_eq!(queue_raw_seek_cur(&mut t, pid, rid, h2), 0);
        rid += 1;
        assert_eq!(queue_raw_stat_size(&mut t, pid, rid, h2), 200);
        rid += 1;

        // Read the payload back through the reply trailer and
        // pin byte equality plus the advanced seek position.
        let back = queue_raw_read_content(&mut t, pid, rid, h2, payload.len());
        rid += 2;
        assert_eq!(back, payload);
        assert_eq!(queue_raw_seek_cur(&mut t, pid, rid, h2), 200);
    }

    // Integrated queue serve dispatch (wave46 lane2): create a
    // file through the serve_frame queue path, write known bytes
    // WITH a data trailer via queue_raw_write_trailer, then read
    // the bytes back through the same serve path (seek to zero,
    // one Read batch, reply batch then trailer batch in one pump
    // drain) and pin byte equality plus full reply draining.
    #[test]
    fn serve_queue_integrated_create_trailer_write_readback_byte_equal_drained() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let payload = data_pattern(173);
        let h = queue_raw_create_file(&mut t, pid, 6001, b"/integrated");
        queue_raw_write_trailer(&mut t, pid, 6002, h, &payload);
        assert_eq!(queue_raw_stat_size(&mut t, pid, 6003, h), 173);
        queue_raw_seek_set(&mut t, pid, 6004, h, 0);

        // Read back through the serve path: one Read batch queued,
        // one pump drain queues the reply batch first and the
        // 173-byte trailer batch (3 chunks, 7 frames) second.
        let frame = serve_frame(VfsOpcode::Read, 6005, pid, h, 173, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let reply_frames = reply_encoded_len(8).unwrap() / WIRE_FRAME_BYTES;
        let trailer_frames = data_encoded_len(173).unwrap() / WIRE_FRAME_BYTES;
        assert_eq!(reply_frames, 2);
        assert_eq!(trailer_frames, 7);
        assert_eq!(t.queue.queued_frames(), reply_frames + trailer_frames);
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Read);
        assert_eq!(r.request_id, 6005);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 8);
        assert_eq!(get_u64(&r.payload, 0), 173);
        assert_eq!(t.queue.queued_frames(), trailer_frames);
        let (total_len, chunk_count, decoded) = queue_raw_recv_trailer(&mut t);
        assert_eq!(total_len, 173);
        assert_eq!(chunk_count, 3);
        assert_eq!(decoded, payload);
        queue_raw_assert_drained(&t);
        assert_eq!(queue_raw_seek_cur(&mut t, pid, 6006, h), 173);
        queue_raw_assert_drained(&t);
    }

    // Integrated queue serve dispatch negative (wave46 lane2): a
    // Write frame with aux0 nonzero queued with NO data trailer
    // is refused pre-dispatch. The pump serves with write_data
    // None, so the serve_wire_request Write arm (Some data with
    // len equal aux0 required) returns an InvalidMessageSize
    // error reply and handle_write never runs: size, contents,
    // and offset are unchanged, and the queue drains fully.
    #[test]
    fn serve_queue_integrated_write_missing_trailer_refused_pre_dispatch() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let h = queue_raw_create_file(&mut t, pid, 6101, b"/integratedneg");
        queue_raw_write_trailer(&mut t, pid, 6102, h, b"HELLO");
        queue_raw_seek_set(&mut t, pid, 6103, h, 0);

        // Queue only the Write frame (aux0 = 5) with no trailer
        // frames behind it, and pump with write_len None (the
        // frame-only guest shape).
        let frame = serve_frame(VfsOpcode::Write, 6104, pid, h, 5, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Write);
        assert_eq!(r.request_id, 6104);
        assert_eq!(r.pid, pid);
        assert_eq!(
            r.result.raw(),
            VfsError::InvalidMessageSize.to_result_code().raw()
        );
        assert_eq!(r.payload_size, 0);
        assert_eq!(get_u64(&r.payload, 0), 0);
        queue_raw_assert_drained(&t);

        // Pre-dispatch refusal: nothing was written and the
        // offset did not advance.
        assert_eq!(queue_raw_stat_size(&mut t, pid, 6105, h), 5);
        assert_eq!(queue_raw_seek_cur(&mut t, pid, 6106, h), 0);
        assert_eq!(
            queue_raw_read_content(&mut t, pid, 6107, h, 5),
            b"HELLO".to_vec()
        );
        queue_raw_assert_drained(&t);
    }

    // Integrated queue serve dispatch refusals (wave47 lane2):
    // a Write WITH a well-formed data trailer on a closed handle
    // is refused BadHandle, a double Close is refused BadHandle,
    // and a Write with trailer on an RDONLY handle is refused
    // PermissionDenied -- all through the serve_frame queue path,
    // with zero mutation and a fully drained queue after each
    // refusal. Read-on-closed was pinned in wave44; the write
    // side of the closed/read-only lifecycle was not.
    #[test]
    fn serve_queue_write_closed_and_rdonly_refused_zero_mutation() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let h = queue_raw_create_file(&mut t, pid, 6201, b"/refusewrite");
        queue_raw_write_trailer(&mut t, pid, 6202, h, b"HELLO");

        // Close the writer handle.
        let frame = serve_frame(VfsOpcode::Close, 6203, pid, h, 0, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Close);
        assert_eq!(r.request_id, 6203);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 0);
        queue_raw_assert_drained(&t);

        // Write with a well-formed trailer on the closed handle:
        // refused BadHandle, zero bytes reported, queue drained.
        let frame = serve_frame(VfsOpcode::Write, 6204, pid, h, 5, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        queue_raw_send(&mut t, &encode_data_ok(b"WORLD"));
        t.pump(Some(5)).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Write);
        assert_eq!(r.request_id, 6204);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsError::BadHandle.to_result_code().raw());
        assert_eq!(r.payload_size, 0);
        assert_eq!(get_u64(&r.payload, 0), 0);
        queue_raw_assert_drained(&t);

        // Double Close on the same handle: refused BadHandle.
        let frame = serve_frame(VfsOpcode::Close, 6205, pid, h, 0, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Close);
        assert_eq!(r.request_id, 6205);
        assert_eq!(r.result.raw(), VfsError::BadHandle.to_result_code().raw());
        assert_eq!(r.payload_size, 0);
        queue_raw_assert_drained(&t);

        // Reopen RDONLY: the closed-handle write mutated nothing.
        let frame = serve_frame(
            VfsOpcode::Open,
            6206,
            pid,
            VfsHandle::INVALID,
            u64::from(OpenFlags::RDONLY.raw()),
            0,
            b"/refusewrite",
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Open);
        assert_eq!(r.request_id, 6206);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let rh = VfsHandle::new(get_u64(&r.payload, 0));
        assert_ne!(rh, VfsHandle::INVALID);
        queue_raw_assert_drained(&t);
        assert_eq!(queue_raw_stat_size(&mut t, pid, 6207, rh), 5);

        // Write with trailer on the RDONLY handle: refused
        // PermissionDenied, offset and contents unchanged, and
        // the handle remains usable for reading afterwards.
        let frame = serve_frame(VfsOpcode::Write, 6208, pid, rh, 5, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        queue_raw_send(&mut t, &encode_data_ok(b"WORLD"));
        t.pump(Some(5)).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Write);
        assert_eq!(r.request_id, 6208);
        assert_eq!(r.pid, pid);
        assert_eq!(
            r.result.raw(),
            VfsError::PermissionDenied.to_result_code().raw()
        );
        assert_eq!(r.payload_size, 0);
        assert_eq!(get_u64(&r.payload, 0), 0);
        queue_raw_assert_drained(&t);
        assert_eq!(queue_raw_seek_cur(&mut t, pid, 6209, rh), 0);
        assert_eq!(
            queue_raw_read_content(&mut t, pid, 6210, rh, 5),
            b"HELLO".to_vec()
        );
        queue_raw_assert_drained(&t);
    }

    // Integrated queue serve Seek/Stat refusals (wave47 lane2,
    // second task): negative-result seeks (Set/Cur/End) are
    // refused InvalidInput with the offset unchanged, a seek
    // beyond EOF succeeds and reads back zero bytes, and Seek
    // and Stat on a closed handle are refused BadHandle -- all
    // through the serve_frame queue path with a drained queue
    // after each exchange. Read/Write/Close on closed handles
    // were pinned in wave44/47; Seek and Stat were not, and no
    // queue test drove a negative seek offset.
    #[test]
    fn serve_queue_seek_negative_and_closed_stat_refused_zero_mutation() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let h = queue_raw_create_file(&mut t, pid, 6301, b"/seekrefuse");
        queue_raw_write_trailer(&mut t, pid, 6302, h, b"HELLO");
        queue_raw_seek_set(&mut t, pid, 6303, h, 2);

        // Negative-result seeks from offset 2 in a 5-byte file:
        // Set -1, Cur -3 and End -6 all land before byte 0.
        for (rid, offset, whence) in [
            (6304u64, -1i64, SeekWhence::Set),
            (6305, -3, SeekWhence::Cur),
            (6306, -6, SeekWhence::End),
        ] {
            let frame = serve_frame(
                VfsOpcode::Seek,
                rid,
                pid,
                h,
                offset as u64,
                whence.raw() as u64,
                b"",
                None,
            );
            queue_raw_send(&mut t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(&mut t);
            assert_eq!(r.opcode, VfsOpcode::Seek);
            assert_eq!(r.request_id, rid);
            assert_eq!(r.pid, pid);
            assert_eq!(
                r.result.raw(),
                VfsError::InvalidInput.to_result_code().raw()
            );
            assert_eq!(r.payload_size, 0);
            assert_eq!(get_u64(&r.payload, 0), 0);
            queue_raw_assert_drained(&t);
            // Refusal moved nothing.
            assert_eq!(queue_raw_seek_cur(&mut t, pid, rid + 100, h), 2);
        }

        // Boundary: End -5 lands exactly on byte 0 and succeeds.
        let frame = serve_frame(
            VfsOpcode::Seek,
            6310,
            pid,
            h,
            (-5i64) as u64,
            SeekWhence::End.raw() as u64,
            b"",
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Seek);
        assert_eq!(r.request_id, 6310);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 0), 0);
        queue_raw_assert_drained(&t);

        // Beyond EOF is allowed: seek to 100 in a 5-byte file,
        // then Read returns zero bytes with an empty trailer and
        // the offset stays at 100.
        queue_raw_seek_set(&mut t, pid, 6311, h, 100);
        let frame = serve_frame(VfsOpcode::Read, 6312, pid, h, 5, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Read);
        assert_eq!(r.request_id, 6312);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 0), 0);
        let (total_len, chunk_count, decoded) = queue_raw_recv_trailer(&mut t);
        assert_eq!(total_len, 0);
        assert_eq!(chunk_count, 0);
        assert!(decoded.is_empty());
        queue_raw_assert_drained(&t);
        assert_eq!(queue_raw_seek_cur(&mut t, pid, 6313, h), 100);
        assert_eq!(queue_raw_stat_size(&mut t, pid, 6314, h), 5);

        // Close, then Seek and Stat on the closed handle are
        // refused BadHandle with zero payload.
        let frame = serve_frame(VfsOpcode::Close, 6315, pid, h, 0, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Close);
        assert_eq!(r.request_id, 6315);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        queue_raw_assert_drained(&t);

        for (rid, opcode, aux0, aux1) in [
            (6316u64, VfsOpcode::Seek, 0u64, SeekWhence::Set.raw() as u64),
            (6317, VfsOpcode::Stat, 0, 0),
        ] {
            let frame = serve_frame(opcode, rid, pid, h, aux0, aux1, b"", None);
            queue_raw_send(&mut t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(&mut t);
            assert_eq!(r.opcode, opcode);
            assert_eq!(r.request_id, rid);
            assert_eq!(r.pid, pid);
            assert_eq!(r.result.raw(), VfsError::BadHandle.to_result_code().raw());
            assert_eq!(r.payload_size, 0);
            assert_eq!(get_u64(&r.payload, 0), 0);
            queue_raw_assert_drained(&t);
        }

        // The file itself is untouched by every refusal above.
        let frame = serve_frame(
            VfsOpcode::Open,
            6318,
            pid,
            VfsHandle::INVALID,
            u64::from(OpenFlags::RDONLY.raw()),
            0,
            b"/seekrefuse",
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Open);
        assert_eq!(r.request_id, 6318);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let rh = VfsHandle::new(get_u64(&r.payload, 0));
        assert_ne!(rh, VfsHandle::INVALID);
        queue_raw_assert_drained(&t);
        assert_eq!(
            queue_raw_read_content(&mut t, pid, 6319, rh, 5),
            b"HELLO".to_vec()
        );
        queue_raw_assert_drained(&t);
    }

    // Integrated queue serve stale-handle aliasing (wave47 lane2,
    // third task): after Close, opening a DIFFERENT file must not
    // resurrect the stale handle value, and every operation
    // through the stale handle (Read, Write with trailer, Seek,
    // Stat, Close) is refused BadHandle without touching either
    // file. Stale rejection was pinned at the typed server level
    // (test_server_stale_handle_rejected) and closed-handle
    // refusals on the queue path in wave44/47, but no queue test
    // closed, reopened another file, and then drove the stale
    // handle -- the aliasing shape a guest could actually hit.
    #[test]
    fn serve_queue_stale_handle_after_close_reopen_refused_no_alias() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let ha = queue_raw_create_file(&mut t, pid, 6401, b"/stale-a");
        queue_raw_write_trailer(&mut t, pid, 6402, ha, b"HELLO");

        // Close file A; ha is stale from here on.
        let frame = serve_frame(VfsOpcode::Close, 6403, pid, ha, 0, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Close);
        assert_eq!(r.request_id, 6403);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        queue_raw_assert_drained(&t);

        // Open a different file B. Handle values are monotonic and
        // never reused (only table slots recycle), so the fresh
        // handle cannot alias the stale one.
        let hb = queue_raw_create_file(&mut t, pid, 6404, b"/stale-b");
        assert_ne!(hb, ha);
        assert!(hb.raw() > ha.raw());
        queue_raw_write_trailer(&mut t, pid, 6405, hb, b"WORLD");

        // Stale Read: BadHandle, zero bytes, no data trailer.
        let frame = serve_frame(VfsOpcode::Read, 6406, pid, ha, 5, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Read);
        assert_eq!(r.request_id, 6406);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsError::BadHandle.to_result_code().raw());
        assert_eq!(r.payload_size, 0);
        assert_eq!(get_u64(&r.payload, 0), 0);
        queue_raw_assert_drained(&t);

        // Stale Write with a well-formed trailer: BadHandle, and
        // the trailer is consumed, not left queued.
        let frame = serve_frame(VfsOpcode::Write, 6407, pid, ha, 5, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        queue_raw_send(&mut t, &encode_data_ok(b"PWNED"));
        t.pump(Some(5)).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Write);
        assert_eq!(r.request_id, 6407);
        assert_eq!(r.pid, pid);
        assert_eq!(r.result.raw(), VfsError::BadHandle.to_result_code().raw());
        assert_eq!(r.payload_size, 0);
        assert_eq!(get_u64(&r.payload, 0), 0);
        queue_raw_assert_drained(&t);

        // Stale Seek, Stat and Close: BadHandle, zero payload
        // size. Seek/Stat refusals carry an 8-byte zeroed payload;
        // the Close refusal payload is empty.
        for (rid, opcode, aux0, aux1) in [
            (6408u64, VfsOpcode::Seek, 0u64, SeekWhence::Set.raw() as u64),
            (6409, VfsOpcode::Stat, 0, 0),
            (6410, VfsOpcode::Close, 0, 0),
        ] {
            let frame = serve_frame(opcode, rid, pid, ha, aux0, aux1, b"", None);
            queue_raw_send(&mut t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(&mut t);
            assert_eq!(r.opcode, opcode);
            assert_eq!(r.request_id, rid);
            assert_eq!(r.pid, pid);
            assert_eq!(r.result.raw(), VfsError::BadHandle.to_result_code().raw());
            assert_eq!(r.payload_size, 0);
            if opcode == VfsOpcode::Close {
                assert!(r.payload.is_empty());
            } else {
                assert_eq!(get_u64(&r.payload, 0), 0);
            }
            queue_raw_assert_drained(&t);
        }

        // File B is untouched by every stale operation: size and
        // offset still reflect only its own write, contents are
        // still WORLD (the stale PWNED write landed nowhere).
        assert_eq!(queue_raw_stat_size(&mut t, pid, 6411, hb), 5);
        assert_eq!(queue_raw_seek_cur(&mut t, pid, 6412, hb), 5);
        assert_eq!(
            queue_raw_read_content(&mut t, pid, 6413, hb, 5),
            b"WORLD".to_vec()
        );
        queue_raw_assert_drained(&t);

        // File A is likewise untouched: reopening it RDONLY reads
        // back the original HELLO under yet another fresh handle.
        let frame = serve_frame(
            VfsOpcode::Open,
            6415,
            pid,
            VfsHandle::INVALID,
            u64::from(OpenFlags::RDONLY.raw()),
            0,
            b"/stale-a",
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.opcode, VfsOpcode::Open);
        assert_eq!(r.request_id, 6415);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let rh = VfsHandle::new(get_u64(&r.payload, 0));
        assert_ne!(rh, ha);
        assert_ne!(rh, hb);
        queue_raw_assert_drained(&t);
        assert_eq!(
            queue_raw_read_content(&mut t, pid, 6416, rh, 5),
            b"HELLO".to_vec()
        );
        queue_raw_assert_drained(&t);
    }

    // Functional directory lifecycle through the queue serve path:
    // mkdir, create inside it, exhaustive readdir, rename,
    // non-empty rmdir refusal, unlink, rmdir. Mkdir/Rmdir/Rename
    // were previously exercised only via direct serve_call twins,
    // never as queued frames with reply routing.
    #[test]
    fn serve_queue_directory_lifecycle_mkdir_readdir_rename_rmdir() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let dir_mode = FileMode::new_directory(0o755);

        // One queued path operation with an empty-payload reply.
        fn path_op(
            t: &mut QueueServeTransport,
            pid: ProcessId,
            rid: u64,
            opcode: VfsOpcode,
            aux0: u64,
            aux1: u64,
            path: &[u8],
            second: Option<&[u8]>,
        ) -> QueueRawReply {
            let frame = serve_frame(
                opcode,
                rid,
                pid,
                VfsHandle::INVALID,
                aux0,
                aux1,
                path,
                second,
            );
            queue_raw_send(t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(t);
            assert_eq!(r.opcode, opcode);
            assert_eq!(r.request_id, rid);
            assert_eq!(r.pid, pid);
            queue_raw_assert_drained(t);
            r
        }

        // Mkdir /qd succeeds; a duplicate is AlreadyExists.
        let r = path_op(
            &mut t,
            pid,
            6501,
            VfsOpcode::Mkdir,
            0,
            u64::from(dir_mode.raw()),
            b"/qd",
            None,
        );
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 0);
        let r = path_op(
            &mut t,
            pid,
            6502,
            VfsOpcode::Mkdir,
            0,
            u64::from(dir_mode.raw()),
            b"/qd",
            None,
        );
        assert_eq!(
            r.result.raw(),
            VfsError::AlreadyExists.to_result_code().raw()
        );

        // Create in a missing parent directory is refused and
        // creates nothing (the parent still does not open).
        let frame = serve_frame(
            VfsOpcode::Open,
            6503,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
            u64::from(FileMode::new_regular(0o644).raw()),
            b"/missing/x",
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.request_id, 6503);
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());
        queue_raw_assert_drained(&t);

        // Two files inside /qd, then close both.
        let ha = queue_raw_create_file(&mut t, pid, 6504, b"/qd/a");
        queue_raw_write_trailer(&mut t, pid, 6505, ha, b"HELLO");
        let hb = queue_raw_create_file(&mut t, pid, 6506, b"/qd/b");
        queue_raw_write_trailer(&mut t, pid, 6507, hb, b"WORLD");
        for (rid, h) in [(6508u64, ha), (6509, hb)] {
            let frame = serve_frame(VfsOpcode::Close, rid, pid, h, 0, 0, b"", None);
            queue_raw_send(&mut t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(&mut t);
            assert_eq!(r.request_id, rid);
            assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
            queue_raw_assert_drained(&t);
        }

        // Open /qd as a directory and read entries to exhaustion:
        // exactly {a, b}, then end_of_dir with no entry, and a
        // further ReadDir stays at end_of_dir.
        let frame = serve_frame(
            VfsOpcode::Open,
            6510,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDONLY | OpenFlags::DIRECTORY).raw()),
            u64::from(dir_mode.raw()),
            b"/qd",
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.request_id, 6510);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let dh = VfsHandle::new(get_u64(&r.payload, 0));
        assert_ne!(dh, VfsHandle::INVALID);
        queue_raw_assert_drained(&t);

        let mut names: Vec<Vec<u8>> = Vec::new();
        let mut rid = 6511u64;
        loop {
            let frame = serve_frame(VfsOpcode::ReadDir, rid, pid, dh, 0, 0, b"", None);
            queue_raw_send(&mut t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(&mut t);
            assert_eq!(r.opcode, VfsOpcode::ReadDir);
            assert_eq!(r.request_id, rid);
            assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
            assert_eq!(r.payload.len(), 88);
            queue_raw_assert_drained(&t);
            rid += 1;
            if r.payload[80] != 0 {
                let name_len = get_u16(&r.payload, 2) as usize;
                names.push(r.payload[16..16 + name_len].to_vec());
            }
            if r.payload[81] != 0 {
                break;
            }
            assert!(rid < 6520, "readdir must terminate");
        }
        names.sort();
        assert_eq!(names, vec![b"a".to_vec(), b"b".to_vec()]);

        // One more ReadDir past exhaustion: still end_of_dir.
        let frame = serve_frame(VfsOpcode::ReadDir, rid, pid, dh, 0, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload[80], 0);
        assert_ne!(r.payload[81], 0);
        queue_raw_assert_drained(&t);

        let frame = serve_frame(VfsOpcode::Close, 6521, pid, dh, 0, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        queue_raw_assert_drained(&t);

        // Rename /qd/a to /qd/c through the two-path frame kind.
        let r = path_op(
            &mut t,
            pid,
            6522,
            VfsOpcode::Rename,
            0,
            0,
            b"/qd/a",
            Some(b"/qd/c"),
        );
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 0);

        // Old name is gone; new name reads back HELLO.
        let frame = serve_frame(
            VfsOpcode::Open,
            6523,
            pid,
            VfsHandle::INVALID,
            u64::from(OpenFlags::RDONLY.raw()),
            0,
            b"/qd/a",
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());
        queue_raw_assert_drained(&t);

        let frame = serve_frame(
            VfsOpcode::Open,
            6524,
            pid,
            VfsHandle::INVALID,
            u64::from(OpenFlags::RDONLY.raw()),
            0,
            b"/qd/c",
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let hc = VfsHandle::new(get_u64(&r.payload, 0));
        queue_raw_assert_drained(&t);
        assert_eq!(
            queue_raw_read_content(&mut t, pid, 6525, hc, 5),
            b"HELLO".to_vec()
        );
        let frame = serve_frame(VfsOpcode::Close, 6527, pid, hc, 0, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        queue_raw_assert_drained(&t);

        // Rmdir of the non-empty directory is refused and the
        // directory survives; after unlinking both files rmdir
        // succeeds and the directory no longer opens.
        let r = path_op(&mut t, pid, 6528, VfsOpcode::Rmdir, 0, 0, b"/qd", None);
        assert_eq!(
            r.result.raw(),
            VfsError::DirectoryNotEmpty.to_result_code().raw()
        );
        for (rid, path) in [(6529u64, b"/qd/c".as_slice()), (6530, b"/qd/b".as_slice())] {
            let r = path_op(&mut t, pid, rid, VfsOpcode::Unlink, 0, 0, path, None);
            assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
            assert_eq!(r.payload_size, 0);
        }
        let r = path_op(&mut t, pid, 6531, VfsOpcode::Rmdir, 0, 0, b"/qd", None);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload_size, 0);

        let frame = serve_frame(
            VfsOpcode::Open,
            6532,
            pid,
            VfsHandle::INVALID,
            u64::from((OpenFlags::RDONLY | OpenFlags::DIRECTORY).raw()),
            u64::from(dir_mode.raw()),
            b"/qd",
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());
        queue_raw_assert_drained(&t);
    }

    // Path traversal / normalisation at the wire level through
    // the queue serve path. Path normalisation is unit-pinned in
    // path.rs, but no queued frame had ever carried `..`, `.`,
    // duplicate slashes, a relative path, or a malformed path:
    // this pins that the serve path normalises (and clamps at
    // the root) instead of resolving raw components, so no
    // wire path can escape the namespace root.
    #[test]
    fn serve_queue_path_traversal_clamped_and_malformed_refused() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let dir_mode = FileMode::new_directory(0o755);
        let file_mode = FileMode::new_regular(0o644);

        // One queued Open; returns the raw reply, drained.
        fn open_op(
            t: &mut QueueServeTransport,
            pid: ProcessId,
            rid: u64,
            flags: OpenFlags,
            mode: FileMode,
            path: &[u8],
        ) -> QueueRawReply {
            let frame = serve_frame(
                VfsOpcode::Open,
                rid,
                pid,
                VfsHandle::INVALID,
                u64::from(flags.raw()),
                u64::from(mode.raw()),
                path,
                None,
            );
            queue_raw_send(t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(t);
            assert_eq!(r.opcode, VfsOpcode::Open);
            assert_eq!(r.request_id, rid);
            assert_eq!(r.pid, pid);
            queue_raw_assert_drained(t);
            r
        }

        fn close_op(t: &mut QueueServeTransport, pid: ProcessId, rid: u64, h: VfsHandle) {
            let frame = serve_frame(VfsOpcode::Close, rid, pid, h, 0, 0, b"", None);
            queue_raw_send(t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(t);
            assert_eq!(r.request_id, rid);
            assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
            queue_raw_assert_drained(t);
        }

        // Setup: /qt/keep = HELLO, /top = WORLD, both closed.
        let frame = serve_frame(
            VfsOpcode::Mkdir,
            6601,
            pid,
            VfsHandle::INVALID,
            0,
            u64::from(dir_mode.raw()),
            b"/qt",
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        queue_raw_assert_drained(&t);
        let hk = queue_raw_create_file(&mut t, pid, 6602, b"/qt/keep");
        queue_raw_write_trailer(&mut t, pid, 6603, hk, b"HELLO");
        close_op(&mut t, pid, 6604, hk);
        let ht = queue_raw_create_file(&mut t, pid, 6605, b"/top");
        queue_raw_write_trailer(&mut t, pid, 6606, ht, b"WORLD");
        close_op(&mut t, pid, 6607, ht);

        // Traversal spellings that normalise inside the root all
        // open the same file and read the same bytes: `..`
        // cancelling a component, `..` clamped at the root
        // (once and repeatedly), duplicate slashes, `.`
        // components, a trailing slash on a file, and a relative
        // path resolved against the namespace root.
        let mut rid = 6610u64;
        for (path, expected) in [
            (b"/qt/../top".as_slice(), b"WORLD".as_slice()),
            (b"/../top".as_slice(), b"WORLD".as_slice()),
            (b"/qt/../../top".as_slice(), b"WORLD".as_slice()),
            (b"//qt///keep".as_slice(), b"HELLO".as_slice()),
            (b"/qt/./keep".as_slice(), b"HELLO".as_slice()),
            (b"/qt/keep/.".as_slice(), b"HELLO".as_slice()),
            (b"/qt/keep/".as_slice(), b"HELLO".as_slice()),
            (b"qt/keep".as_slice(), b"HELLO".as_slice()),
            (b"./qt/keep".as_slice(), b"HELLO".as_slice()),
        ] {
            let r = open_op(&mut t, pid, rid, OpenFlags::RDONLY, file_mode, path);
            assert_eq!(
                r.result.raw(),
                VfsResultCode::SUCCESS.raw(),
                "path {path:?} must normalise inside the root"
            );
            let h = VfsHandle::new(get_u64(&r.payload, 0));
            assert_ne!(h, VfsHandle::INVALID);
            assert_eq!(
                queue_raw_read_content(&mut t, pid, rid + 1, h, 5),
                expected.to_vec(),
                "path {path:?} must resolve to the expected file"
            );
            close_op(&mut t, pid, rid + 3, h);
            rid += 10;
        }

        // A create spelled with excess `..` clamps at the root:
        // it lands at /evil (visible under that exact name), it
        // does not escape anywhere else.
        let r = open_op(
            &mut t,
            pid,
            6710,
            OpenFlags::RDWR | OpenFlags::CREATE,
            file_mode,
            b"/qt/../../evil",
        );
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let he = VfsHandle::new(get_u64(&r.payload, 0));
        close_op(&mut t, pid, 6711, he);
        let r = open_op(&mut t, pid, 6712, OpenFlags::RDONLY, file_mode, b"/evil");
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let he = VfsHandle::new(get_u64(&r.payload, 0));
        close_op(&mut t, pid, 6713, he);
        let frame = serve_frame(
            VfsOpcode::Unlink,
            6714,
            pid,
            VfsHandle::INVALID,
            0,
            0,
            b"/../evil",
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        queue_raw_assert_drained(&t);
        let r = open_op(&mut t, pid, 6715, OpenFlags::RDONLY, file_mode, b"/evil");
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());

        // Malformed wire paths are refused InvalidPath (the
        // legacy normalisation view) and create nothing:
        // leading relative `..` (would escape its base), a lone
        // `.`, the empty path, an embedded NUL, a control byte,
        // an overlong component (256 > 255), and too many
        // components (129 > 128).
        let overlong_component = {
            let mut p = vec![b'/'];
            p.extend_from_slice(&[b'a'; 256]);
            p
        };
        let too_many_components = {
            let mut p = Vec::new();
            for _ in 0..129 {
                p.extend_from_slice(b"/a");
            }
            p
        };
        let mut rid = 6720u64;
        for path in [
            b"../top".as_slice(),
            b"qt/../../top".as_slice(),
            b".".as_slice(),
            b"".as_slice(),
            b"/qt/\0keep".as_slice(),
            b"/qt/\x01keep".as_slice(),
            overlong_component.as_slice(),
            too_many_components.as_slice(),
        ] {
            let r = open_op(
                &mut t,
                pid,
                rid,
                OpenFlags::RDWR | OpenFlags::CREATE,
                file_mode,
                path,
            );
            assert_eq!(
                r.result.raw(),
                VfsError::InvalidPath.to_result_code().raw(),
                "malformed path {path:?} must be refused"
            );
            rid += 1;
        }

        // Boundary: a 255-byte component is syntactically valid,
        // so it reaches lookup and is NotFound, not InvalidPath.
        let max_component = {
            let mut p = vec![b'/'];
            p.extend_from_slice(&[b'b'; 255]);
            p
        };
        let r = open_op(
            &mut t,
            pid,
            6740,
            OpenFlags::RDONLY,
            file_mode,
            &max_component,
        );
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());

        // Zero mutation from every refusal above: both setup
        // files still read back byte-identical.
        let r = open_op(&mut t, pid, 6741, OpenFlags::RDONLY, file_mode, b"/qt/keep");
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let h = VfsHandle::new(get_u64(&r.payload, 0));
        assert_eq!(
            queue_raw_read_content(&mut t, pid, 6742, h, 5),
            b"HELLO".to_vec()
        );
        close_op(&mut t, pid, 6744, h);
        let r = open_op(&mut t, pid, 6745, OpenFlags::RDONLY, file_mode, b"/top");
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let h = VfsHandle::new(get_u64(&r.payload, 0));
        assert_eq!(
            queue_raw_read_content(&mut t, pid, 6746, h, 5),
            b"WORLD".to_vec()
        );
        close_op(&mut t, pid, 6748, h);
    }

    // Rename edge semantics at the wire level through the queue
    // serve path. Rename onto an existing target, into a
    // directory's own subtree, from a missing source, and to a
    // malformed path are pinned at the fs_mock/inprocess layers,
    // but no queued two-path frame had ever carried them: this
    // pins that the serve path refuses each with the typed error
    // and zero mutation, while cross-directory, clamped-
    // traversal, and same-path-different-spelling renames work.
    #[test]
    fn serve_queue_rename_edges_refused_zero_mutation_cross_dir_ok() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());

        fn rename_op(
            t: &mut QueueServeTransport,
            pid: ProcessId,
            rid: u64,
            old: &[u8],
            new: &[u8],
        ) -> QueueRawReply {
            let frame = serve_frame(
                VfsOpcode::Rename,
                rid,
                pid,
                VfsHandle::INVALID,
                0,
                0,
                old,
                Some(new),
            );
            queue_raw_send(t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(t);
            assert_eq!(r.opcode, VfsOpcode::Rename);
            assert_eq!(r.request_id, rid);
            assert_eq!(r.pid, pid);
            assert_eq!(r.payload_size, 0);
            queue_raw_assert_drained(t);
            r
        }

        fn mkdir_op(t: &mut QueueServeTransport, pid: ProcessId, rid: u64, path: &[u8]) {
            let frame = serve_frame(
                VfsOpcode::Mkdir,
                rid,
                pid,
                VfsHandle::INVALID,
                0,
                u64::from(FileMode::new_directory(0o755).raw()),
                path,
                None,
            );
            queue_raw_send(t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(t);
            assert_eq!(r.request_id, rid);
            assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
            queue_raw_assert_drained(t);
        }

        // Open RDONLY and read 5 bytes; None when the open is
        // refused (with the typed error checked by the caller
        // through open_result).
        fn open_result(
            t: &mut QueueServeTransport,
            pid: ProcessId,
            rid: u64,
            path: &[u8],
        ) -> QueueRawReply {
            let frame = serve_frame(
                VfsOpcode::Open,
                rid,
                pid,
                VfsHandle::INVALID,
                u64::from(OpenFlags::RDONLY.raw()),
                u64::from(FileMode::new_regular(0o644).raw()),
                path,
                None,
            );
            queue_raw_send(t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(t);
            assert_eq!(r.request_id, rid);
            queue_raw_assert_drained(t);
            r
        }

        fn read5(t: &mut QueueServeTransport, pid: ProcessId, rid: u64, path: &[u8]) -> Vec<u8> {
            let r = open_result(t, pid, rid, path);
            assert_eq!(
                r.result.raw(),
                VfsResultCode::SUCCESS.raw(),
                "path {path:?} must open"
            );
            let h = VfsHandle::new(get_u64(&r.payload, 0));
            let content = queue_raw_read_content(t, pid, rid + 1, h, 5);
            let frame = serve_frame(VfsOpcode::Close, rid + 3, pid, h, 0, 0, b"", None);
            queue_raw_send(t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(t);
            assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
            queue_raw_assert_drained(t);
            content
        }

        // Setup: /qr/a = HELLO, /qr/b = WORLD, /qr/sub and
        // /other directories, everything closed.
        mkdir_op(&mut t, pid, 6801, b"/qr");
        mkdir_op(&mut t, pid, 6802, b"/qr/sub");
        mkdir_op(&mut t, pid, 6803, b"/other");
        let ha = queue_raw_create_file(&mut t, pid, 6804, b"/qr/a");
        queue_raw_write_trailer(&mut t, pid, 6805, ha, b"HELLO");
        let hb = queue_raw_create_file(&mut t, pid, 6806, b"/qr/b");
        queue_raw_write_trailer(&mut t, pid, 6807, hb, b"WORLD");
        for (rid, h) in [(6808u64, ha), (6809, hb)] {
            let frame = serve_frame(VfsOpcode::Close, rid, pid, h, 0, 0, b"", None);
            queue_raw_send(&mut t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(&mut t);
            assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
            queue_raw_assert_drained(&t);
        }

        // Onto an existing target is AlreadyExists in every
        // type combination: file->file, file->dir, dir->file.
        for (rid, old, new) in [
            (6810u64, b"/qr/a".as_slice(), b"/qr/b".as_slice()),
            (6811, b"/qr/a".as_slice(), b"/other".as_slice()),
            (6812, b"/other".as_slice(), b"/qr/a".as_slice()),
        ] {
            let r = rename_op(&mut t, pid, rid, old, new);
            assert_eq!(
                r.result.raw(),
                VfsError::AlreadyExists.to_result_code().raw(),
                "rename {old:?} -> {new:?} must refuse AlreadyExists"
            );
        }

        // A directory into its own subtree is InvalidPath, and
        // that refusal wins over AlreadyExists when the target
        // inside the subtree also exists.
        let r = rename_op(&mut t, pid, 6813, b"/qr", b"/qr/sub/qr2");
        assert_eq!(r.result.raw(), VfsError::InvalidPath.to_result_code().raw());
        let r = rename_op(&mut t, pid, 6814, b"/qr", b"/qr/sub");
        assert_eq!(r.result.raw(), VfsError::InvalidPath.to_result_code().raw());

        // Missing source, missing destination parent, and a
        // destination parent that is a file.
        let r = rename_op(&mut t, pid, 6815, b"/qr/nope", b"/qr/c");
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());
        let r = open_result(&mut t, pid, 6816, b"/qr/c");
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());
        let r = rename_op(&mut t, pid, 6817, b"/qr/a", b"/missing/c");
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());
        let r = rename_op(&mut t, pid, 6818, b"/qr/a", b"/qr/b/c");
        assert_eq!(
            r.result.raw(),
            VfsError::NotDirectory.to_result_code().raw()
        );

        // Malformed source or destination is InvalidPath, as is
        // renaming the root or renaming onto the root.
        for (rid, old, new) in [
            (6820u64, b"../a".as_slice(), b"/qr/c".as_slice()),
            (6821, b"/qr/a".as_slice(), b"../evil".as_slice()),
            (6822, b"/qr/a".as_slice(), b"".as_slice()),
            (6823, b"/qr/\0a".as_slice(), b"/qr/c".as_slice()),
            (6824, b"/".as_slice(), b"/root2".as_slice()),
            (6825, b"/qr/a".as_slice(), b"/".as_slice()),
        ] {
            let r = rename_op(&mut t, pid, rid, old, new);
            assert_eq!(
                r.result.raw(),
                VfsError::InvalidPath.to_result_code().raw(),
                "rename {old:?} -> {new:?} must refuse InvalidPath"
            );
        }

        // Zero mutation from every refusal above.
        assert_eq!(read5(&mut t, pid, 6830, b"/qr/a"), b"HELLO".to_vec());
        assert_eq!(read5(&mut t, pid, 6840, b"/qr/b"), b"WORLD".to_vec());

        // Cross-directory rename succeeds and moves the content.
        let r = rename_op(&mut t, pid, 6850, b"/qr/a", b"/other/a");
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let r = open_result(&mut t, pid, 6851, b"/qr/a");
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());
        assert_eq!(read5(&mut t, pid, 6860, b"/other/a"), b"HELLO".to_vec());

        // Same path under a different spelling is a no-op
        // success, content intact.
        let r = rename_op(&mut t, pid, 6870, b"/other/a", b"/other/./a");
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(read5(&mut t, pid, 6880, b"/other/a"), b"HELLO".to_vec());

        // A destination spelled with excess `..` clamps at the
        // root: /qr/b lands at /moved, never outside.
        let r = rename_op(&mut t, pid, 6890, b"/qr/b", b"/qr/../../moved");
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let r = open_result(&mut t, pid, 6891, b"/qr/b");
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());
        assert_eq!(read5(&mut t, pid, 6900, b"/moved"), b"WORLD".to_vec());
    }

    #[test]
    fn serve_queue_unlink_rmdir_while_open_deferred_reclaim_no_alias() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());

        fn path_op(
            t: &mut QueueServeTransport,
            pid: ProcessId,
            rid: u64,
            opcode: VfsOpcode,
            path: &[u8],
        ) -> QueueRawReply {
            let frame = serve_frame(opcode, rid, pid, VfsHandle::INVALID, 0, 0, path, None);
            queue_raw_send(t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(t);
            assert_eq!(r.opcode, opcode);
            assert_eq!(r.request_id, rid);
            assert_eq!(r.pid, pid);
            assert_eq!(r.payload_size, 0);
            queue_raw_assert_drained(t);
            r
        }

        fn open_result(
            t: &mut QueueServeTransport,
            pid: ProcessId,
            rid: u64,
            flags: OpenFlags,
            path: &[u8],
        ) -> QueueRawReply {
            let frame = serve_frame(
                VfsOpcode::Open,
                rid,
                pid,
                VfsHandle::INVALID,
                u64::from(flags.raw()),
                u64::from(FileMode::new_regular(0o644).raw()),
                path,
                None,
            );
            queue_raw_send(t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(t);
            assert_eq!(r.request_id, rid);
            queue_raw_assert_drained(t);
            r
        }

        fn close_op(t: &mut QueueServeTransport, pid: ProcessId, rid: u64, h: VfsHandle) {
            let frame = serve_frame(VfsOpcode::Close, rid, pid, h, 0, 0, b"", None);
            queue_raw_send(t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(t);
            assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
            queue_raw_assert_drained(t);
        }

        // Setup: /qu/f = HELLO held open RDWR, /qu/d empty dir.
        let frame = serve_frame(
            VfsOpcode::Mkdir,
            7001,
            pid,
            VfsHandle::INVALID,
            0,
            u64::from(FileMode::new_directory(0o755).raw()),
            b"/qu",
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        assert_eq!(
            queue_raw_reply(&mut t).result.raw(),
            VfsResultCode::SUCCESS.raw()
        );
        queue_raw_assert_drained(&t);
        let frame = serve_frame(
            VfsOpcode::Mkdir,
            7002,
            pid,
            VfsHandle::INVALID,
            0,
            u64::from(FileMode::new_directory(0o755).raw()),
            b"/qu/d",
            None,
        );
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        assert_eq!(
            queue_raw_reply(&mut t).result.raw(),
            VfsResultCode::SUCCESS.raw()
        );
        queue_raw_assert_drained(&t);
        let h_old = queue_raw_create_file(&mut t, pid, 7003, b"/qu/f");
        queue_raw_write_trailer(&mut t, pid, 7004, h_old, b"HELLO");

        // Type confusion is refused both ways, zero mutation.
        let r = path_op(&mut t, pid, 7010, VfsOpcode::Unlink, b"/qu");
        assert_eq!(r.result.raw(), VfsError::IsDirectory.to_result_code().raw());
        let r = path_op(&mut t, pid, 7011, VfsOpcode::Unlink, b"/qu/d");
        assert_eq!(r.result.raw(), VfsError::IsDirectory.to_result_code().raw());
        let r = path_op(&mut t, pid, 7012, VfsOpcode::Rmdir, b"/qu/f");
        assert_eq!(
            r.result.raw(),
            VfsError::NotDirectory.to_result_code().raw()
        );
        assert_eq!(
            queue_raw_read_content(&mut t, pid, 7013, h_old, 5),
            b"HELLO".to_vec()
        );

        // Unlink while open succeeds; the name is gone but the
        // node lives until the last close (deferred reclaim).
        let r = path_op(&mut t, pid, 7020, VfsOpcode::Unlink, b"/qu/f");
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let r = open_result(&mut t, pid, 7021, OpenFlags::RDONLY, b"/qu/f");
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());
        assert_eq!(queue_raw_stat_size(&mut t, pid, 7022, h_old), 5);
        queue_raw_seek_set(&mut t, pid, 7023, h_old, 0);
        queue_raw_write_trailer(&mut t, pid, 7024, h_old, b"WORLD!");
        assert_eq!(queue_raw_stat_size(&mut t, pid, 7025, h_old), 6);
        assert_eq!(
            queue_raw_read_content(&mut t, pid, 7026, h_old, 6),
            b"WORLD!".to_vec()
        );

        // Recreating the same name makes a distinct node: writes
        // through the new handle never alias the unlinked one.
        let h_new = queue_raw_create_file(&mut t, pid, 7030, b"/qu/f");
        assert_ne!(h_new, h_old);
        queue_raw_write_trailer(&mut t, pid, 7031, h_new, b"NEW!!");
        assert_eq!(
            queue_raw_read_content(&mut t, pid, 7032, h_old, 6),
            b"WORLD!".to_vec()
        );
        assert_eq!(
            queue_raw_read_content(&mut t, pid, 7034, h_new, 5),
            b"NEW!!".to_vec()
        );
        close_op(&mut t, pid, 7036, h_old);
        close_op(&mut t, pid, 7037, h_new);
        let r = open_result(&mut t, pid, 7038, OpenFlags::RDONLY, b"/qu/f");
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let h_re = VfsHandle::new(get_u64(&r.payload, 0));
        assert_eq!(
            queue_raw_read_content(&mut t, pid, 7039, h_re, 5),
            b"NEW!!".to_vec()
        );
        close_op(&mut t, pid, 7041, h_re);

        // Rmdir while a directory handle is open: name removed,
        // handle stays usable to end_of_dir, close reclaims.
        let r = open_result(
            &mut t,
            pid,
            7050,
            OpenFlags::RDONLY | OpenFlags::DIRECTORY,
            b"/qu/d",
        );
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let dh = VfsHandle::new(get_u64(&r.payload, 0));
        let r = path_op(&mut t, pid, 7051, VfsOpcode::Rmdir, b"/qu/d");
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let r = open_result(
            &mut t,
            pid,
            7052,
            OpenFlags::RDONLY | OpenFlags::DIRECTORY,
            b"/qu/d",
        );
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());
        let frame = serve_frame(VfsOpcode::ReadDir, 7053, pid, dh, 0, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(r.payload[80], 0, "no entry in removed empty dir");
        assert_ne!(r.payload[81], 0, "end_of_dir on removed dir handle");
        queue_raw_assert_drained(&t);
        close_op(&mut t, pid, 7054, dh);
        let frame = serve_frame(VfsOpcode::ReadDir, 7055, pid, dh, 0, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.result.raw(), VfsError::BadHandle.to_result_code().raw());
        queue_raw_assert_drained(&t);

        // Missing targets and the root are refused typed.
        let r = path_op(&mut t, pid, 7060, VfsOpcode::Unlink, b"/qu/nope");
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());
        let r = path_op(&mut t, pid, 7061, VfsOpcode::Rmdir, b"/qu/nope");
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());
        // Root unlink reports IsDirectory at the serve layer
        // (the root resolves as a directory before the fs_mock
        // root guard); root rmdir reports Busy (mount point).
        let r = path_op(&mut t, pid, 7062, VfsOpcode::Unlink, b"/");
        assert_eq!(r.result.raw(), VfsError::IsDirectory.to_result_code().raw());
        let r = path_op(&mut t, pid, 7063, VfsOpcode::Rmdir, b"/");
        assert_eq!(r.result.raw(), VfsError::Busy.to_result_code().raw());
    }

    // Integrated queue serve capacity caps (wave47 lane2, eighth
    // task): the mock filesystem caps (8 dir entries, 8 data
    // slots, 4096-byte files, 14 allocatable nodes) were pinned
    // at fs_mock/inprocess/block seams, but no queue frame had
    // ever carried a NoSpace refusal. This pins every cap
    // through serve_frame + QueueServeTransport: refusals are
    // typed, mutate nothing, leak no slot/node/dir entry, and
    // freeing capacity makes the same operation succeed.
    #[test]
    fn serve_queue_capacity_caps_refused_no_space_zero_mutation_recovery() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());

        fn raw_op(
            t: &mut QueueServeTransport,
            pid: ProcessId,
            rid: u64,
            opcode: VfsOpcode,
            handle: VfsHandle,
            aux0: u64,
            aux1: u64,
            path: &[u8],
        ) -> QueueRawReply {
            let frame = serve_frame(opcode, rid, pid, handle, aux0, aux1, path, None);
            queue_raw_send(t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(t);
            assert_eq!(r.opcode, opcode);
            assert_eq!(r.request_id, rid);
            assert_eq!(r.pid, pid);
            queue_raw_assert_drained(t);
            r
        }

        fn mkdir_result(
            t: &mut QueueServeTransport,
            pid: ProcessId,
            rid: u64,
            path: &[u8],
        ) -> QueueRawReply {
            raw_op(
                t,
                pid,
                rid,
                VfsOpcode::Mkdir,
                VfsHandle::INVALID,
                0,
                u64::from(FileMode::new_directory(0o755).raw()),
                path,
            )
        }

        fn create_result(
            t: &mut QueueServeTransport,
            pid: ProcessId,
            rid: u64,
            path: &[u8],
        ) -> QueueRawReply {
            raw_op(
                t,
                pid,
                rid,
                VfsOpcode::Open,
                VfsHandle::INVALID,
                u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
                u64::from(FileMode::new_regular(0o644).raw()),
                path,
            )
        }

        fn write_result(
            t: &mut QueueServeTransport,
            pid: ProcessId,
            rid: u64,
            h: VfsHandle,
            payload: &[u8],
        ) -> QueueRawReply {
            let frame = serve_frame(
                VfsOpcode::Write,
                rid,
                pid,
                h,
                payload.len() as u64,
                0,
                b"",
                None,
            );
            queue_raw_send(t, &frame);
            queue_raw_send(t, &encode_data_ok(payload));
            t.pump(Some(payload.len())).unwrap();
            let r = queue_raw_reply(t);
            assert_eq!(r.opcode, VfsOpcode::Write);
            assert_eq!(r.request_id, rid);
            assert_eq!(r.pid, pid);
            queue_raw_assert_drained(t);
            r
        }

        // Dir-entry cap: /qc holds exactly 8 files; the 9th
        // create and a mkdir inside the full dir are NoSpace.
        let r = mkdir_result(&mut t, pid, 8001, b"/qc");
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let names: [&[u8]; 8] = [
            b"/qc/f0", b"/qc/f1", b"/qc/f2", b"/qc/f3", b"/qc/f4", b"/qc/f5", b"/qc/f6", b"/qc/f7",
        ];
        let mut handles = [VfsHandle::INVALID; 8];
        for (i, name) in names.iter().enumerate() {
            handles[i] = queue_raw_create_file(&mut t, pid, 8010 + i as u64, name);
        }
        let r = create_result(&mut t, pid, 8020, b"/qc/f8");
        assert_eq!(r.result.raw(), VfsError::NoSpace.to_result_code().raw());
        let r = mkdir_result(&mut t, pid, 8021, b"/qc/sub");
        assert_eq!(r.result.raw(), VfsError::NoSpace.to_result_code().raw());
        // Zero mutation: f8 was not created.
        let r = raw_op(
            &mut t,
            pid,
            8022,
            VfsOpcode::Open,
            VfsHandle::INVALID,
            u64::from(OpenFlags::RDONLY.raw()),
            0,
            b"/qc/f8",
        );
        assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());

        // Data-slot cap: one byte in each of the 8 files takes
        // every data slot; a write to a 9th (empty) file in the
        // root is refused NoSpace with zero bytes, size and
        // offset unchanged -- no partial write.
        for (i, h) in handles.iter().enumerate() {
            queue_raw_write_trailer(&mut t, pid, 8030 + i as u64, *h, b"X");
        }
        let h_extra = queue_raw_create_file(&mut t, pid, 8040, b"/extra");
        let r = write_result(&mut t, pid, 8041, h_extra, b"Y");
        assert_eq!(r.result.raw(), VfsError::NoSpace.to_result_code().raw());
        assert_eq!(r.payload_size, 0);
        assert_eq!(get_u64(&r.payload, 0), 0);
        assert_eq!(queue_raw_stat_size(&mut t, pid, 8042, h_extra), 0);
        assert_eq!(queue_raw_seek_cur(&mut t, pid, 8043, h_extra), 0);

        // File-size cap crossing via queue: seek to 4095 in f0
        // (size 1) and write 2 bytes -- FileTooLarge, no partial
        // byte lands, size and contents unchanged.
        queue_raw_seek_set(&mut t, pid, 8050, handles[0], 4095);
        let r = write_result(&mut t, pid, 8051, handles[0], b"YZ");
        assert_eq!(
            r.result.raw(),
            VfsError::FileTooLarge.to_result_code().raw()
        );
        assert_eq!(r.payload_size, 0);
        assert_eq!(queue_raw_stat_size(&mut t, pid, 8052, handles[0]), 1);
        assert_eq!(
            queue_raw_read_content(&mut t, pid, 8053, handles[0], 1),
            b"X".to_vec()
        );

        // Recovery: closing and unlinking f7 frees its data
        // slot, node and dir entry. The refused write now
        // succeeds, and f8 can be created in /qc -- proving the
        // earlier refusals leaked nothing.
        let r = raw_op(&mut t, pid, 8060, VfsOpcode::Close, handles[7], 0, 0, b"");
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let r = raw_op(
            &mut t,
            pid,
            8061,
            VfsOpcode::Unlink,
            VfsHandle::INVALID,
            0,
            0,
            b"/qc/f7",
        );
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        queue_raw_write_trailer(&mut t, pid, 8062, h_extra, b"Y");
        assert_eq!(queue_raw_stat_size(&mut t, pid, 8063, h_extra), 1);
        let h_f8 = queue_raw_create_file(&mut t, pid, 8064, b"/qc/f8");
        let r = raw_op(&mut t, pid, 8065, VfsOpcode::Close, h_f8, 0, 0, b"");
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());

        // Node cap: 10 nodes are allocated (qc, f0..f6, extra,
        // f8) of 14 allocatable; a 4-deep dir chain fills the
        // table and the next mkdir is NoSpace. Removing the
        // deepest dir makes the same mkdir succeed.
        for (i, path) in [b"/a".as_slice(), b"/a/b", b"/a/b/c", b"/a/b/c/d"]
            .iter()
            .enumerate()
        {
            let r = mkdir_result(&mut t, pid, 8070 + i as u64, path);
            assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        }
        let r = mkdir_result(&mut t, pid, 8074, b"/a/b/c/d/e");
        assert_eq!(r.result.raw(), VfsError::NoSpace.to_result_code().raw());
        let r = raw_op(
            &mut t,
            pid,
            8075,
            VfsOpcode::Rmdir,
            VfsHandle::INVALID,
            0,
            0,
            b"/a/b/c/d",
        );
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        let r = mkdir_result(&mut t, pid, 8076, b"/a/b/c/d");
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
    }

    // Malformed wire frames at the queue serve boundary (wave47
    // lane2, ninth task): unknown opcodes, oversized path_len,
    // lying frame_count, unbound pid and trailer length
    // mismatches had decode/serve-level pins, but no raw queue
    // batch had carried them through the pump. Every leg must
    // fail closed -- typed refusal, no reply or a typed error
    // reply, zero fs mutation -- and the queue must recover: a
    // torn batch's leftover frame is consumed as a refused
    // header by the next pump, never dispatched, and a
    // well-formed exchange succeeds afterwards. The pump now
    // bounds frame_count like the guest serve loop
    // (1..=130 frames) before sizing its reassembly buffer; a
    // hostile u32::MAX count previously sized a 256 GiB resize.
    #[test]
    fn serve_queue_malformed_wire_frames_refused_fail_closed_no_desync() {
        let (srv, pid) = make_server();
        let mut t = QueueServeTransport::new(srv, MockUserMemory::new());
        let h = queue_raw_create_hello(&mut t, pid, 9000, b"/mf");
        assert_eq!(queue_raw_stat_size(&mut t, pid, 9002, h), 5);

        fn create_frame(pid: ProcessId, rid: u64, path: &[u8]) -> Vec<u8> {
            serve_frame(
                VfsOpcode::Open,
                rid,
                pid,
                VfsHandle::INVALID,
                u64::from((OpenFlags::RDWR | OpenFlags::CREATE).raw()),
                u64::from(FileMode::new_regular(0o644).raw()),
                path,
                None,
            )
        }

        fn probe_missing(t: &mut QueueServeTransport, pid: ProcessId, rid: u64, path: &[u8]) {
            let frame = serve_frame(
                VfsOpcode::Open,
                rid,
                pid,
                VfsHandle::INVALID,
                u64::from(OpenFlags::RDONLY.raw()),
                0,
                path,
                None,
            );
            queue_raw_send(t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(t);
            assert_eq!(r.request_id, rid);
            assert_eq!(r.result.raw(), VfsError::NotFound.to_result_code().raw());
            queue_raw_assert_drained(t);
        }

        // Unknown opcode (99 and 0): decode refuses before
        // dispatch, no reply is queued, nothing is created.
        for (rid, raw_op) in [(9010u64, 99u16), (9011, 0)] {
            let mut frame = create_frame(pid, rid, b"/evil");
            put_u16(&mut frame, 6, raw_op);
            queue_raw_send(&mut t, &frame);
            assert_eq!(t.pump(None), Err(VfsError::InvalidOpcode));
            queue_raw_assert_drained(&t);
        }
        probe_missing(&mut t, pid, 9012, b"/evil");

        // Oversized path_len (cap + 1 and u32::MAX): refused
        // PathTooLong at decode, before any path slicing.
        for (rid, path_len) in [(9020u64, (WIRE_MAX_PATH_LEN + 1) as u32), (9021, u32::MAX)] {
            let mut frame = create_frame(pid, rid, b"/evil2");
            put_u32(&mut frame, 56, path_len);
            queue_raw_send(&mut t, &frame);
            assert_eq!(t.pump(None), Err(VfsError::PathTooLong));
            queue_raw_assert_drained(&t);
        }
        probe_missing(&mut t, pid, 9022, b"/evil2");

        // Lying frame_count: 0, below the implied 2, past the
        // 130-frame staging cap, and u32::MAX. The pump refuses
        // after the header frame; the leftover path frame is
        // consumed by the next pump as a header whose own
        // frame_count field is zero, refused the same way, and
        // never dispatched.
        for (rid, frames) in [(9030u64, 0u32), (9031, 1), (9032, 131), (9033, u32::MAX)] {
            let mut frame = create_frame(pid, rid, b"/evil3");
            put_u32(&mut frame, 60, frames);
            queue_raw_send(&mut t, &frame);
            assert_eq!(t.pump(None), Err(VfsError::InvalidMessageSize));
            assert_eq!(t.queue.queued_frames(), 1, "path frame left over");
            assert_eq!(t.pump(None), Err(VfsError::InvalidMessageSize));
            queue_raw_assert_drained(&t);
        }
        probe_missing(&mut t, pid, 9034, b"/evil3");

        // Unbound pid (999 and 0): typed ProcessNotBound error
        // reply echoing the rid/pid label, INVALID handle,
        // nothing created.
        for (rid, bad_pid) in [(9040u64, ProcessId::new(999)), (9041, ProcessId::new(0))] {
            let frame = create_frame(bad_pid, rid, b"/evil4");
            queue_raw_send(&mut t, &frame);
            t.pump(None).unwrap();
            let r = queue_raw_reply(&mut t);
            assert_eq!(r.opcode, VfsOpcode::Open);
            assert_eq!(r.request_id, rid);
            assert_eq!(r.pid, bad_pid);
            assert_eq!(
                r.result.raw(),
                VfsError::ProcessNotBound.to_result_code().raw()
            );
            assert_eq!(r.payload_size, 0);
            assert_eq!(VfsHandle::new(get_u64(&r.payload, 0)), VfsHandle::INVALID);
            queue_raw_assert_drained(&t);
        }
        probe_missing(&mut t, pid, 9042, b"/evil4");

        // Request id zero is a valid stateless label: served
        // normally and echoed verbatim.
        let frame = serve_frame(VfsOpcode::Stat, 0, pid, h, 0, 0, b"", None);
        queue_raw_send(&mut t, &frame);
        t.pump(None).unwrap();
        let r = queue_raw_reply(&mut t);
        assert_eq!(r.request_id, 0);
        assert_eq!(r.result.raw(), VfsResultCode::SUCCESS.raw());
        assert_eq!(get_u64(&r.payload, 8), 5);
        queue_raw_assert_drained(&t);

        // Trailer length mismatch against aux0, both ways:
        // typed InvalidMessageSize error reply, zero mutation.
        for (rid, aux0, payload) in [(9050u64, 5u64, &b"HEL"[..]), (9051, 3, &b"HELLO"[..])] {
            let frame = serve_frame(VfsOpcode::Write, rid, pid, h, aux0, 0, b"", None);
            queue_raw_send(&mut t, &frame);
            queue_raw_send(&mut t, &encode_data_ok(payload));
            t.pump(Some(payload.len())).unwrap();
            let r = queue_raw_reply(&mut t);
            assert_eq!(r.opcode, VfsOpcode::Write);
            assert_eq!(r.request_id, rid);
            assert_eq!(
                r.result.raw(),
                VfsError::InvalidMessageSize.to_result_code().raw()
            );
            assert_eq!(r.payload_size, 0);
            assert_eq!(get_u64(&r.payload, 0), 0);
            queue_raw_assert_drained(&t);
        }
        assert_eq!(queue_raw_stat_size(&mut t, pid, 9052, h), 5);

        // Trailer header total_len lies (4 for a 5-byte chunk,
        // and u32::MAX): decode_data refuses in the pump before
        // dispatch, no reply queued, queue drained.
        for (rid, total_len) in [(9060u64, 4u32), (9061, u32::MAX)] {
            let frame = serve_frame(VfsOpcode::Write, rid, pid, h, 5, 0, b"", None);
            queue_raw_send(&mut t, &frame);
            let mut trailer = encode_data_ok(b"HELLO");
            put_u32(&mut trailer, 4, total_len);
            queue_raw_send(&mut t, &trailer);
            assert_eq!(t.pump(Some(5)), Err(VfsError::InvalidMessageSize));
            queue_raw_assert_drained(&t);
        }
        assert_eq!(queue_raw_stat_size(&mut t, pid, 9062, h), 5);
        assert_eq!(
            queue_raw_read_content(&mut t, pid, 9063, h, 5),
            b"HELLO".to_vec()
        );

        // Recovery: a well-formed write still lands after every
        // malformed batch above -- no desync, no leaked state.
        queue_raw_seek_set(&mut t, pid, 9070, h, 5);
        queue_raw_write_trailer(&mut t, pid, 9071, h, b"!");
        assert_eq!(queue_raw_stat_size(&mut t, pid, 9072, h), 6);
        assert_eq!(
            queue_raw_read_content(&mut t, pid, 9073, h, 6),
            b"HELLO!".to_vec()
        );
        queue_raw_assert_drained(&t);
    }
}
