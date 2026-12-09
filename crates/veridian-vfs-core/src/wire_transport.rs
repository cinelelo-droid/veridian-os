//! Host-side loopback VFS transport over the pure wire codec (B2 step 2).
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
//!
//! The transport is **host-side only**: it touches no syscall, no
//! guest endpoint, and no kernel path.  The guest transport it
//! prepares for does not exist yet, and the `init` guest-boot flags
//! (`GUEST_TRANSPORT_PRESENT` / `GUEST_SERVER_CONSTRUCTIBLE`) remain
//! `false`.
//!
//! # Scope and limitations (codec v1)
//!
//! * Buffer *contents* never cross the wire.  Following the codec's
//!   `aux0` convention, only the byte count travels for `Read`/`Write`;
//!   the data itself stays in the inner transport's mock memory.  The
//!   loopback therefore proves header/path framing, not a data plane.
//! * `PathRef`/`BufferRef` pointers are address-space tokens, not
//!   data.  Path *bytes* cross the wire inline (staged from mock
//!   memory exactly as `InProcessVfsTransport` stages them); the
//!   rebuilt typed request re-points at the original mock address so
//!   the inner transport re-resolves identically.
//! * One path per codec message: `Rename`'s second path travels in a
//!   transport-defined extension trailer ([`WIRE_RENAME_EXT_MAGIC`])
//!   appended after the codec message, still word-framed.  A future
//!   codec frame-kind should replace this trailer.
//! * Requests that fail the typed gates (`VfsMessageHeader::validate`,
//!   opcode/payload-size match, reserved-field zero checks mirroring
//!   each request's `validate()`) are rejected at the wire stage with
//!   that typed error instead of being dispatched.  For every request
//!   that passes the typed `validate()`s, the reply through this
//!   transport is identical to direct dispatch.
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
use crate::mock_transport::VfsTransport;
use crate::path::VFS_MAX_PATH_LEN;
use crate::types::{
    BufferRef, FileMode, FileStat, FileType, OpenFlags, PathRef, ProcessId, SeekWhence, VfsHandle,
};
use crate::wire_codec::{
    decode_request, encode_request, encoded_len, frame_to_words, words_to_frame, WireRequest,
    WIRE_FRAME_BYTES, WIRE_MAX_PATH_LEN,
};

/// Frame-0 magic for reply messages: the ASCII bytes `VFS2` LE.
pub const WIRE_REPLY_MAGIC: u32 = 0x3253_4656;
/// Header-frame magic for the Rename second-path extension trailer:
/// the ASCII bytes `VFS3` read little-endian.
pub const WIRE_RENAME_EXT_MAGIC: u32 = 0x3353_4656;
/// Maximum serialized reply payload this framing carries, in bytes.
/// The largest typed payload (ReadDir, 84 bytes) fits comfortably;
/// anything larger is rejected before slicing.
pub const WIRE_REPLY_MAX_PAYLOAD: usize = 256;

const fn padded_len(n: usize) -> usize {
    n.wrapping_add(WIRE_FRAME_BYTES - 1) / WIRE_FRAME_BYTES * WIRE_FRAME_BYTES
}

/// Exact encoded length of a Rename extension trailer for a
/// `path_len`-byte second path (one header frame + padded path).
pub const fn rename_ext_encoded_len(path_len: usize) -> Option<usize> {
    WIRE_FRAME_BYTES.checked_add(padded_len(path_len))
}

/// Exact encoded length of a reply message with a `payload_len`-byte
/// payload, or `None` on overflow.
pub const fn reply_encoded_len(payload_len: usize) -> Option<usize> {
    WIRE_FRAME_BYTES.checked_add(padded_len(payload_len))
}

/// Largest request message the loopback stages: the codec maximum
/// plus a maximum Rename extension trailer.
pub const WIRE_REQUEST_BUF_BYTES: usize = 8320;
/// Largest reply message the loopback stages.
pub const WIRE_REPLY_BUF_BYTES: usize = 320;

const _: () = assert!(WIRE_REQUEST_BUF_BYTES
    >= encoded_len(WIRE_MAX_PATH_LEN).unwrap() + rename_ext_encoded_len(WIRE_MAX_PATH_LEN).unwrap());
const _: () = assert!(WIRE_REPLY_BUF_BYTES >= reply_encoded_len(WIRE_REPLY_MAX_PAYLOAD).unwrap());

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

/// Push every frame in `buf` through `frame_to_words` + `words_to_frame`
/// and back, in place.  `buf.len()` must be a whole number of frames
/// (guaranteed by the encoders); size errors are impossible and the
/// transforms are total.
fn words_round_trip(buf: &mut [u8]) {
    for frame in buf.chunks_mut(WIRE_FRAME_BYTES) {
        if let Ok(words) = frame_to_words(frame) {
            let _ = words_to_frame(&words, frame);
        }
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
    new_path_len: Option<usize>,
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

/// Host-side loopback transport: codec round-trip around an inner
/// [`InProcessVfsTransport`].  See the module docs for the pipeline
/// and the v1 limitations.  Buffers are heap-boxed (following the
/// `MockUserMemory` precedent) so moving the transport copies
/// pointers, not kilobytes of staging.
#[derive(Debug, Clone)]
pub struct WireLoopbackTransport {
    inner: InProcessVfsTransport,
    req_buf: Box<[u8]>,
    reply_buf: Box<[u8]>,
    next_reply_fault: Option<WireFault>,
}

impl WireLoopbackTransport {
    /// Wrap `inner` as the typed dispatch target.
    pub fn new(inner: InProcessVfsTransport) -> Self {
        Self {
            inner,
            req_buf: alloc::boxed::Box::new([0u8; WIRE_REQUEST_BUF_BYTES]),
            reply_buf: alloc::boxed::Box::new([0u8; WIRE_REPLY_BUF_BYTES]),
            next_reply_fault: None,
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

    /// Schedule a one-shot corruption of the next reply's wire bytes.
    /// Test-only fault injection; production loopback use never sets
    /// a fault.
    pub fn inject_reply_fault(&mut self, fault: WireFault) {
        self.next_reply_fault = Some(fault);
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

    /// Encode `wire` (plus an optional Rename second path) into the
    /// request staging buffer, round-trip every frame through the
    /// word stage, decode, and verify the decoded fields and path
    /// bytes are exactly what was encoded.  Any mismatch is
    /// `InvalidInput` — unreachable without a codec bug, since the
    /// request side carries no injected fault.
    fn wire_round_trip(
        &mut self,
        wire: &WireRequest<'_>,
        ext_new_path: Option<&[u8]>,
    ) -> VfsResult<DecodedOwnedRequest> {
        let codec_len = encode_request(&mut self.req_buf, wire)?;
        words_round_trip(&mut self.req_buf[..codec_len]);
        let mut total_len = codec_len;
        if let Some(new_path) = ext_new_path {
            let ext_len =
                rename_ext_encoded_len(new_path.len()).ok_or(VfsError::PathTooLong)?;
            let ext = &mut self.req_buf[codec_len..codec_len + ext_len];
            for b in ext.iter_mut() {
                *b = 0;
            }
            put_u32(ext, 0, WIRE_RENAME_EXT_MAGIC);
            put_u32(ext, 4, new_path.len() as u32);
            put_u32(ext, 8, (ext_len / WIRE_FRAME_BYTES) as u32);
            ext[WIRE_FRAME_BYTES..WIRE_FRAME_BYTES + new_path.len()].copy_from_slice(new_path);
            words_round_trip(&mut self.req_buf[..codec_len + ext_len]);
            total_len = codec_len + ext_len;
        }
        let dec = decode_request(&self.req_buf[..codec_len])?;
        if dec.opcode != wire.opcode
            || dec.request_id != wire.request_id
            || dec.pid != wire.pid
            || dec.handle != wire.handle
            || dec.aux0 != wire.aux0
            || dec.aux1 != wire.aux1
            || dec.path != wire.path
        {
            return Err(VfsError::InvalidInput);
        }
        let mut new_path_len = None;
        if let Some(new_path) = ext_new_path {
            let got = self.decode_rename_ext(codec_len, total_len)?;
            if got != new_path {
                return Err(VfsError::InvalidInput);
            }
            new_path_len = Some(new_path.len());
        }
        Ok(DecodedOwnedRequest {
            opcode: dec.opcode,
            request_id: dec.request_id,
            pid: dec.pid,
            handle: dec.handle,
            aux0: dec.aux0,
            aux1: dec.aux1,
            path_len: dec.path.len(),
            new_path_len,
        })
    }

    /// Decode and validate the Rename extension trailer at
    /// `start..end`; returns the second-path bytes borrowing the
    /// staging buffer.
    fn decode_rename_ext(&self, start: usize, end: usize) -> VfsResult<&[u8]> {
        let ext = &self.req_buf[start..end];
        if ext.len() < WIRE_FRAME_BYTES || !ext.len().is_multiple_of(WIRE_FRAME_BYTES) {
            return Err(VfsError::InvalidMessageSize);
        }
        if get_u32(ext, 0) != WIRE_RENAME_EXT_MAGIC {
            return Err(VfsError::InvalidInput);
        }
        let path_len = get_u32(ext, 4) as usize;
        if path_len > WIRE_MAX_PATH_LEN {
            return Err(VfsError::PathTooLong);
        }
        let expected = rename_ext_encoded_len(path_len).ok_or(VfsError::PathTooLong)?;
        if get_u32(ext, 8) as usize != expected / WIRE_FRAME_BYTES || ext.len() != expected {
            return Err(VfsError::InvalidMessageSize);
        }
        if ext[12..64].iter().any(|&b| b != 0) {
            return Err(VfsError::InvalidReservedField);
        }
        let path_end = WIRE_FRAME_BYTES + path_len;
        if ext[path_end..expected].iter().any(|&b| b != 0) {
            return Err(VfsError::InvalidInput);
        }
        Ok(&ext[WIRE_FRAME_BYTES..path_end])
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
        words_round_trip(&mut self.reply_buf[..n]);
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
        let mut payload = [0u8; 8];
        put_u64(&mut payload, 0, rsp.handle.raw());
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
        let mut payload = [0u8; 8];
        put_u64(&mut payload, 0, rsp.bytes);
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
        let mut payload = [0u8; 8];
        put_u64(&mut payload, 0, rsp.bytes);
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
        let mut payload = [0u8; 8];
        put_u64(&mut payload, 0, rsp.offset as u64);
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
        // FileStat payload (32 bytes): file_type@0, size@8, mode@16,
        // link_count@20, reserved@24; padding bytes stay zero.
        let mut payload = [0u8; 32];
        payload[0] = rsp.stat.file_type.raw();
        put_u64(&mut payload, 8, rsp.stat.size);
        put_u16(&mut payload, 16, rsp.stat.mode.raw());
        put_u32(&mut payload, 20, rsp.stat.link_count);
        put_u32(&mut payload, 24, rsp.stat.reserved);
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
        let mut payload = [0u8; 8];
        put_u64(&mut payload, 0, rsp.handle.raw());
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
        let mut payload = [0u8; 8];
        put_u64(&mut payload, 0, rsp.delivery_id);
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
        // Payload (24 bytes): handle@0, flags@8, granted_rights@12,
        // mode@16, reserved@18..24.
        let mut payload = [0u8; 24];
        put_u64(&mut payload, 0, rsp.handle.raw());
        put_u32(&mut payload, 8, rsp.flags);
        put_u32(&mut payload, 12, rsp.granted_rights);
        put_u16(&mut payload, 16, rsp.mode);
        payload[18..24].copy_from_slice(&rsp.reserved);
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
        // Payload (24 bytes): delivery_id@0, source_handle@8,
        // status@16, reserved0@18, reserved1@20.
        let mut payload = [0u8; 24];
        put_u64(&mut payload, 0, rsp.delivery_id);
        put_u64(&mut payload, 8, rsp.source_handle);
        put_u16(&mut payload, 16, rsp.status);
        put_u16(&mut payload, 18, rsp.reserved0);
        put_u32(&mut payload, 20, rsp.reserved1);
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

fn recon_header(dec: &DecodedOwnedRequest, opcode: VfsOpcode, payload_size: u32) -> VfsMessageHeader {
    VfsMessageHeader::new(opcode, dec.request_id, dec.pid, payload_size)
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
        let wire_flags = match open_flags_from_wire(dec.aux0 as u32) {
            Ok(f) => f,
            Err(e) => return err_open(req, e),
        };
        let recon = OpenRequest {
            header: recon_header(&dec, VfsOpcode::Open, OpenRequest::payload_size()),
            path: req.path,
            flags: wire_flags,
            mode: FileMode::from_raw(dec.aux1 as u16),
            _pad: [0; 2],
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
        let recon = CloseRequest {
            header: recon_header(&dec, VfsOpcode::Close, CloseRequest::payload_size()),
            handle: dec.handle,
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
        let recon = ReadRequest {
            header: recon_header(&dec, VfsOpcode::Read, ReadRequest::payload_size()),
            handle: dec.handle,
            buf: BufferRef {
                ptr: req.buf.ptr,
                len: dec.aux0 as u32,
                flags: 0,
            },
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
        let recon = WriteRequest {
            header: recon_header(&dec, VfsOpcode::Write, WriteRequest::payload_size()),
            handle: dec.handle,
            buf: BufferRef {
                ptr: req.buf.ptr,
                len: dec.aux0 as u32,
                flags: 0,
            },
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
        let recon = SeekRequest {
            header: recon_header(&dec, VfsOpcode::Seek, SeekRequest::payload_size()),
            handle: dec.handle,
            offset: dec.aux0 as i64,
            whence: SeekWhence::from_raw(dec.aux1 as i32).unwrap_or(SeekWhence::Set),
            _pad: [0; 7],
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
        let recon = StatRequest {
            header: recon_header(&dec, VfsOpcode::Stat, StatRequest::payload_size()),
            handle: dec.handle,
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
        let recon = ReadDirRequest {
            header: recon_header(&dec, VfsOpcode::ReadDir, ReadDirRequest::payload_size()),
            handle: dec.handle,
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
        let wire_flags = match open_flags_from_wire(dec.aux0 as u32) {
            Ok(f) => f,
            Err(e) => return err_create(req, e),
        };
        let recon = CreateRequest {
            header: recon_header(&dec, VfsOpcode::Create, CreateRequest::payload_size()),
            path: req.path,
            flags: wire_flags,
            mode: FileMode::from_raw(dec.aux1 as u16),
            reserved: 0,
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
        let recon = MkdirRequest {
            header: recon_header(&dec, VfsOpcode::Mkdir, MkdirRequest::payload_size()),
            path: req.path,
            mode: FileMode::from_raw(dec.aux1 as u16),
            reserved: 0,
            _pad: [0; 4],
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
        let recon = UnlinkRequest {
            header: recon_header(&dec, VfsOpcode::Unlink, UnlinkRequest::payload_size()),
            path: req.path,
            flags: dec.aux0 as u32,
            _pad: [0; 4],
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
        let recon = RmdirRequest {
            header: recon_header(&dec, VfsOpcode::Rmdir, RmdirRequest::payload_size()),
            path: req.path,
            flags: dec.aux0 as u32,
            _pad: [0; 4],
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
        let recon = RenameRequest {
            header: recon_header(&dec, VfsOpcode::Rename, RenameRequest::payload_size()),
            old_path: req.old_path,
            new_path: req.new_path,
            flags: dec.aux0 as u32,
            _pad: [0; 4],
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
        let recon = OfferHandleRequest {
            header: recon_header(&dec, VfsOpcode::OfferHandle, OfferHandleRequest::payload_size()),
            source_handle: dec.handle,
            target_pid: ProcessId::new(dec.aux0),
            requested_rights: dec.aux1 as u32,
            delivery_mode: (dec.aux1 >> 32) as u16,
            reserved: 0,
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
        let recon = ClaimHandleRequest {
            header: recon_header(&dec, VfsOpcode::ClaimHandle, ClaimHandleRequest::payload_size()),
            delivery_id: dec.aux0,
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
        let recon = CancelHandleRequest {
            header: recon_header(&dec, VfsOpcode::CancelHandle, CancelHandleRequest::payload_size()),
            delivery_id: dec.aux0,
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
        let recon = ObserveHandleMoveRequest {
            header: recon_header(
                &dec,
                VfsOpcode::ObserveHandleMove,
                ObserveHandleMoveRequest::payload_size(),
            ),
            delivery_id: dec.aux0,
            source_handle: dec.aux1,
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
        let recon = AcknowledgeHandleMoveRequest {
            header: recon_header(
                &dec,
                VfsOpcode::AcknowledgeHandleMove,
                AcknowledgeHandleMoveRequest::payload_size(),
            ),
            delivery_id: dec.aux0,
            source_handle: dec.handle.raw(),
            status: dec.aux1 as u16,
            reserved0: 0,
            reserved1: 0,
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
        let recon = AcknowledgeHandleClaimRequest {
            header: recon_header(
                &dec,
                VfsOpcode::AcknowledgeHandleClaim,
                AcknowledgeHandleClaimRequest::payload_size(),
            ),
            delivery_id: dec.aux0,
            target_handle: dec.handle.raw(),
        };
        let rsp = self.inner.send_acknowledge_handle_claim(&recon);
        self.finish_ack_claim(req, &rsp)
    }
}

#[cfg(test)]
extern crate std;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::VfsClient;
    use crate::memory::MockUserMemory;
    use crate::mount::{FsDriverId, MountFlags};
    use crate::namespace::NamespaceFlags;
    use crate::path::normalize_path_bytes;
    use crate::security::{VfsCredentials, VfsRights, SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
    use crate::server::{MockFsDriver, VfsServer};
    use std::string::String;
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

        // Create /old, rename to /new (extension trailer), reopen.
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
}
