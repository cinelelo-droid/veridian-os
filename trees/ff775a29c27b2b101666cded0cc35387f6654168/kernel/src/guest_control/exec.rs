#![allow(dead_code)]
#![forbid(unsafe_code)]
#![allow(clippy::missing_errors_doc)]
#![allow(clippy::must_use_candidate)]

//! # GCP-EXEC draft adapter half (lane 05 — linux-bridge)
//!
//! This module is the kernel-side adapter glue for the **draft** guest exec
//! extension (`docs/phase-11_5-gcp-exec-proposal.md`). It exists only under
//! the `gcp-exec` cargo feature, which is **default OFF**; with the feature
//! off, exec frames are ordinary unknown `EXTENSION` frames and are rejected
//! before dispatch by [`crate::guest_control::adapter::classify_inbound`]
//! (`AdapterError::UnsupportedMessageType`) — the ratified registry is
//! untouched.
//!
//! What this module provides:
//!
//! - **Frame encoders** — [`encode_exec_command_frame`],
//!   [`encode_exec_result_frame`], [`encode_exec_output_frame`] serialize the
//!   `veridian_shared::gcp_exec` payload schemas into canonical `VGCP` frames
//!   in caller-provided storage (no allocation). All exec frames carry
//!   `Flags::EXTENSION`; responses add `RESPONSE|ACK`, output events add
//!   `EVENT`.
//! - **Extension classification** — [`classify_exec`] maps a decoded
//!   [`Frame`] to [`ExecInbound`], applying the per-kind flag rules that
//!   `wire::validate_message_flags` cannot express for extension kinds. It
//!   returns `Ok(None)` for non-exec frames so a dispatch loop can try the
//!   extension surface first and fall through to `classify_inbound`.
//!   Admission is gated: exec kinds classify only while the session
//!   [`Negotiation`](crate::guest_control::state::Negotiation) is `Ready`
//!   with the negotiated [`FEATURE_GUEST_EXEC`] bit — the only key that
//!   unlocks the surface.
//! - **Stub dispatch** — [`dispatch_exec_command`] accepts a well-formed
//!   `EXEC_COMMAND` request and deterministically produces
//!   [`ExecResultPayload::not_implemented`] (`term_reason = NotImplemented`,
//!   `errno = ENOSYS`). **No execution path exists** — process launch,
//!   namespacing, and capability scoping are open security questions that
//!   need architect sign-off before any real dispatch lands.
//!
//! Payload schemas live in `veridian_shared::gcp_exec` (the protocol types
//! shared with a future userland bridge or guest agent); this module owns
//! only frame-level glue and dispatch.

use crate::guest_control::state::Negotiation;
use crate::guest_control::wire::{
    encode_frame, DecodeError, Flags, Frame, Header, StatusCode, Version, BASE_HEADER_LEN,
<<<<<<< HEAD
    FEATURE_GUEST_EXEC, FEATURE_GUEST_FILE_PULL, FEATURE_GUEST_FILE_PUSH,
};
use veridian_shared::gcp_exec::{
    ExecCommand, ExecCommandSpec, ExecError, ExecOutput, ExecOutputSpec, ExecResultPayload,
    FilePullReq, FilePullReqSpec, FilePullResp, FilePullRespSpec, FilePushChunk,
    FilePushChunkSpec, FilePushResult, EXEC_COMMAND_TYPE, EXEC_OUTPUT_TYPE, FILE_PULL_NAME_MAX,
    FILE_PULL_TYPE, FILE_PUSH_CHUNK_MAX, FILE_PUSH_NAME_MAX, FILE_PUSH_TYPE,
};

/// Tests whether a raw header message type belongs to the exec extension
/// family (`EXEC_COMMAND`/`EXEC_OUTPUT`/`FILE_PUSH`/`FILE_PULL`).
pub const fn is_exec_message_type(raw: u16) -> bool {
    raw == EXEC_COMMAND_TYPE
        || raw == EXEC_OUTPUT_TYPE
        || raw == FILE_PUSH_TYPE
        || raw == FILE_PULL_TYPE
=======
    FEATURE_GUEST_EXEC, FEATURE_GUEST_FILE_PUSH,
};
use veridian_shared::gcp_exec::{
    ExecCommand, ExecCommandSpec, ExecError, ExecOutput, ExecOutputSpec, ExecResultPayload,
    FilePushChunk, FilePushChunkSpec, FilePushResult, EXEC_COMMAND_TYPE, EXEC_OUTPUT_TYPE,
    FILE_PUSH_CHUNK_MAX, FILE_PUSH_NAME_MAX, FILE_PUSH_TYPE,
};

/// Tests whether a raw header message type belongs to the exec extension
/// family (`EXEC_COMMAND`/`EXEC_OUTPUT`/`FILE_PUSH`).
pub const fn is_exec_message_type(raw: u16) -> bool {
    raw == EXEC_COMMAND_TYPE || raw == EXEC_OUTPUT_TYPE || raw == FILE_PUSH_TYPE
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
}

/// The negotiated feature bit a raw extension kind requires — the only
/// key that opens its classification path.
pub const fn required_feature_for(raw: u16) -> u64 {
    match raw {
        FILE_PUSH_TYPE => FEATURE_GUEST_FILE_PUSH,
<<<<<<< HEAD
        FILE_PULL_TYPE => FEATURE_GUEST_FILE_PULL,
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
        _ => FEATURE_GUEST_EXEC,
    }
}

/// Validates flags that are intrinsic to an exec extension kind — the
/// extension analogue of `wire::validate_message_flags`.
///
/// `EXTENSION` is mandatory on every exec frame (these kinds live outside
/// the ratified registry). `EXEC_COMMAND` admits the request shape
/// (`EXTENSION` only) and the response shape (`EXTENSION|RESPONSE|ACK`);
/// `EXEC_OUTPUT` admits only the event shape (`EXTENSION|EVENT`).
/// `FILE_PUSH` (lane-05 round-4) is a chunked request/response kind —
/// every host→guest chunk is an `EXTENSION` request answered by one
<<<<<<< HEAD
/// `EXTENSION|RESPONSE|ACK` `FilePushResult`. `FILE_PULL` (lane-05
/// round-5) shares the same request/response shape with the bytes
/// flowing guest→host inside the responses. Any other combination —
=======
/// `EXTENSION|RESPONSE|ACK` `FilePushResult`. Any other combination —
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
/// including `CANCEL`, bare `RESPONSE`, or `EVENT` on a
/// request/response kind — is rejected.
pub const fn validate_exec_flags(raw: u16, flags: Flags) -> Result<(), DecodeError> {
    if !flags.contains(Flags::EXTENSION) {
        return Err(DecodeError::InvalidMessageFlags);
    }
    let base = flags.bits() & !Flags::EXTENSION;
    let valid = match raw {
<<<<<<< HEAD
        EXEC_COMMAND_TYPE | FILE_PUSH_TYPE | FILE_PULL_TYPE => {
=======
        EXEC_COMMAND_TYPE | FILE_PUSH_TYPE => {
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
            base == 0 || base == (Flags::RESPONSE | Flags::ACK)
        }
        EXEC_OUTPUT_TYPE => base == Flags::EVENT,
        _ => return Err(DecodeError::UnknownMessageType),
    };
    if !valid {
        return Err(DecodeError::InvalidMessageFlags);
    }
    Ok(())
}

// ─── Error type ─────────────────────────────────────────────────────────

/// Errors on the exec encode/classify/dispatch surface.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExecAdapterError {
    /// Header message type is outside the exec extension space; the caller
    /// should fall back to `classify_inbound`.
    NotExecFrame(u16),
    /// The frame violates the per-kind flag rules of [`validate_exec_flags`].
    Flags(DecodeError),
    /// The exec payload failed schema validation or schema encoding.
    Payload(ExecError),
    /// A non-empty payload accompanied a non-`OK` response status (the draft
    /// reserves status refusals to carry no result body).
    UnexpectedPayload,
    /// The frame is an exec kind other than an `EXEC_COMMAND` request.
    WrongShape,
    /// Header construction or frame encoding was rejected.
    Encode(DecodeError),
    /// The exec kind reached classification without `FEATURE_GUEST_EXEC`
    /// negotiated on the session — the frame fails closed before any
    /// payload is inspected, no matter how well-formed.
    FeatureNotNegotiated,
}

// ─── Send path ──────────────────────────────────────────────────────────

/// Writes a validated base header for an extension frame into `out[..64]`
/// after its payload was encoded in place at `out[64..]`. Returns the total
/// frame length (`64 + payload_len`).
fn seal_extension_frame(
    raw_type: u16,
    flag_bits: u16,
    request_id: u64,
    epoch: u64,
    status: StatusCode,
    payload_len: usize,
    version: Version,
    out: &mut [u8],
) -> Result<usize, ExecAdapterError> {
    let flags = Flags::from_bits(flag_bits).map_err(ExecAdapterError::Encode)?;
    let payload_len_u32 = u32::try_from(payload_len)
        .map_err(|_| ExecAdapterError::Encode(DecodeError::MessageTooLarge))?;
    let header = Header::new_with_extension_for_version(
        version,
        raw_type,
        flags,
        request_id,
        epoch,
        0,
        status,
        0,
        payload_len_u32,
    )
    .map_err(ExecAdapterError::Encode)?;
    let encoded = header.encode().map_err(ExecAdapterError::Encode)?;
    out[..BASE_HEADER_LEN as usize].copy_from_slice(&encoded);
    Ok(BASE_HEADER_LEN as usize + payload_len)
}

/// Serializes an `EXEC_COMMAND` request into `out`.
///
/// The argv payload is encoded in place at the payload offset, then the
/// `EXTENSION` header is sealed over it — no scratch buffer and no
/// allocation. `request_id` must be non-zero (header rules reject zero for
/// non-event frames); `epoch` is the session epoch.
pub fn encode_exec_command_frame(
    spec: &ExecCommandSpec<'_>,
    request_id: u64,
    epoch: u64,
    version: Version,
    out: &mut [u8],
) -> Result<usize, ExecAdapterError> {
    if out.len() < BASE_HEADER_LEN as usize {
        return Err(ExecAdapterError::Encode(DecodeError::OutputTooSmall));
    }
    let payload_len = spec
        .encode(&mut out[BASE_HEADER_LEN as usize..])
        .map_err(ExecAdapterError::Payload)?;
    seal_extension_frame(
        EXEC_COMMAND_TYPE,
        Flags::EXTENSION,
        request_id,
        epoch,
        StatusCode::OK,
        payload_len,
        version,
        out,
    )
}

/// Serializes an `EXEC_COMMAND` terminal response (`EXTENSION|RESPONSE|ACK`)
/// into `out`. `request_id` echoes the command's correlation ID; the header
/// status is `OK` — a result payload is attached, so the outcome is carried
/// by the payload's `term_reason`/`errno`, not the transport status.
pub fn encode_exec_result_frame(
    result: &ExecResultPayload,
    request_id: u64,
    epoch: u64,
    version: Version,
    out: &mut [u8],
) -> Result<usize, ExecAdapterError> {
    let payload = result.encode().map_err(ExecAdapterError::Payload)?;
    let flags = Flags::from_bits(Flags::EXTENSION | Flags::RESPONSE | Flags::ACK)
        .map_err(ExecAdapterError::Encode)?;
    let header = Header::new_with_extension_for_version(
        version,
        EXEC_COMMAND_TYPE,
        flags,
        request_id,
        epoch,
        0,
        StatusCode::OK,
        0,
        payload.len() as u32,
    )
    .map_err(ExecAdapterError::Encode)?;
    encode_frame(header, &[], &payload, out).map_err(ExecAdapterError::Encode)
}

/// Serializes a transport-level refusal for an extension request:
/// `EXTENSION|RESPONSE|ACK` on `raw_type`, echoed `request_id`, non-`OK`
/// `status`, and an **empty** payload — per the draft contract a
/// transport refusal carries no result body, so nothing about the exec
/// surface (not even the not-implemented stub) is disclosed to a peer
/// that has not negotiated the feature.
///
/// This is the on-wire shape the channel binding emits when an
/// extension request arrives before its feature bit is committed — see
/// `channel.rs` and `docs/phase-11_5-gcp-exec-proposal.md` §Negotiation.
/// `StatusCode::INVALID_STATE` is the refusal the binding uses.
fn encode_ext_refusal_frame(
    raw_type: u16,
    request_id: u64,
    epoch: u64,
    status: StatusCode,
    version: Version,
    out: &mut [u8],
) -> Result<usize, ExecAdapterError> {
    // A refusal frame must not claim `OK`: under the draft contract an
    // `OK` response carries a terminal result payload, which a refusal
    // deliberately does not have. (Closest-fitting error variant; the
    // only caller passes `INVALID_STATE`.)
    if status == StatusCode::OK {
        return Err(ExecAdapterError::Encode(DecodeError::InvalidMessageFlags));
    }
    let flags = Flags::from_bits(Flags::EXTENSION | Flags::RESPONSE | Flags::ACK)
        .map_err(ExecAdapterError::Encode)?;
    let header = Header::new_with_extension_for_version(
        version,
        raw_type,
        flags,
        request_id,
        epoch,
        0,
        status,
        0,
        0,
    )
    .map_err(ExecAdapterError::Encode)?;
    encode_frame(header, &[], &[], out).map_err(ExecAdapterError::Encode)
}

/// `EXEC_COMMAND`-typed variant of [`encode_ext_refusal_frame`].
pub fn encode_exec_refusal_frame(
    request_id: u64,
    epoch: u64,
    status: StatusCode,
    version: Version,
    out: &mut [u8],
) -> Result<usize, ExecAdapterError> {
    encode_ext_refusal_frame(EXEC_COMMAND_TYPE, request_id, epoch, status, version, out)
}

/// Serializes a `FILE_PUSH` chunk request (`EXTENSION` only) into
/// `out` — the peer-side counterpart of [`encode_file_push_result_frame`].
/// The 64-byte chunk prefix + blob is encoded in place at the payload
/// offset; `request_id` must be non-zero. Hosts use this to drive the
/// stop-and-wait stream: one chunk per request, one `FilePushResult`
/// per chunk.
pub fn encode_file_push_chunk_frame(
    spec: &FilePushChunkSpec<'_>,
    request_id: u64,
    epoch: u64,
    version: Version,
    out: &mut [u8],
) -> Result<usize, ExecAdapterError> {
    if out.len() < BASE_HEADER_LEN as usize {
        return Err(ExecAdapterError::Encode(DecodeError::OutputTooSmall));
    }
    let payload_len = spec
        .encode(&mut out[BASE_HEADER_LEN as usize..])
        .map_err(ExecAdapterError::Payload)?;
    seal_extension_frame(
        FILE_PUSH_TYPE,
        Flags::EXTENSION,
        request_id,
        epoch,
        StatusCode::OK,
        payload_len,
        version,
        out,
    )
}

/// `FILE_PUSH`-typed variant of [`encode_ext_refusal_frame`] — the
/// refusal a push chunk earns when `guest_file_push` was not negotiated.
pub fn encode_push_refusal_frame(
    request_id: u64,
    epoch: u64,
    status: StatusCode,
    version: Version,
    out: &mut [u8],
) -> Result<usize, ExecAdapterError> {
    encode_ext_refusal_frame(FILE_PUSH_TYPE, request_id, epoch, status, version, out)
}

/// Serializes a `FILE_PUSH` chunk response (`EXTENSION|RESPONSE|ACK`)
/// into `out`. `request_id` echoes the chunk's correlation ID; the
/// header status is `OK` — the outcome is carried by the 24-byte
/// `FilePushResult` (`status`/`errno`), not the transport status.
/// `Ok`/`Err` are the wire-emit results for the binding's
/// `respond_push_result`.
pub fn encode_file_push_result_frame(
    result: &FilePushResult,
    request_id: u64,
    epoch: u64,
    version: Version,
    out: &mut [u8],
) -> Result<usize, ExecAdapterError> {
    let payload = result.encode().map_err(ExecAdapterError::Payload)?;
    let flags = Flags::from_bits(Flags::EXTENSION | Flags::RESPONSE | Flags::ACK)
        .map_err(ExecAdapterError::Encode)?;
    let header = Header::new_with_extension_for_version(
        version,
        FILE_PUSH_TYPE,
        flags,
        request_id,
        epoch,
        0,
        StatusCode::OK,
        0,
        payload.len() as u32,
    )
    .map_err(ExecAdapterError::Encode)?;
    encode_frame(header, &[], &payload, out).map_err(ExecAdapterError::Encode)
}

<<<<<<< HEAD
/// Serializes a `FILE_PULL` request (`EXTENSION` only) into `out` —
/// the peer-side counterpart of [`encode_file_pull_response_frame`].
/// The fixed 64-byte request payload is encoded in place at the payload
/// offset; `request_id` must be non-zero. Hosts use this to drive the
/// stop-and-wait stream: one window request per response, `BEGIN` opens
/// the file and later requests advance `seq`/`file_off`.
pub fn encode_file_pull_request_frame(
    spec: &FilePullReqSpec<'_>,
    request_id: u64,
    epoch: u64,
    version: Version,
    out: &mut [u8],
) -> Result<usize, ExecAdapterError> {
    if out.len() < BASE_HEADER_LEN as usize {
        return Err(ExecAdapterError::Encode(DecodeError::OutputTooSmall));
    }
    let payload_len = spec
        .encode(&mut out[BASE_HEADER_LEN as usize..])
        .map_err(ExecAdapterError::Payload)?;
    seal_extension_frame(
        FILE_PULL_TYPE,
        Flags::EXTENSION,
        request_id,
        epoch,
        StatusCode::OK,
        payload_len,
        version,
        out,
    )
}

/// `FILE_PULL`-typed variant of [`encode_ext_refusal_frame`] — the
/// refusal a pull request earns when `guest_file_pull` was not
/// negotiated.
pub fn encode_pull_refusal_frame(
    request_id: u64,
    epoch: u64,
    status: StatusCode,
    version: Version,
    out: &mut [u8],
) -> Result<usize, ExecAdapterError> {
    encode_ext_refusal_frame(FILE_PULL_TYPE, request_id, epoch, status, version, out)
}

/// Serializes a `FILE_PULL` response (`EXTENSION|RESPONSE|ACK`) into
/// `out` — the chunk-bearing direction. `request_id` echoes the
/// request's correlation ID; the header status is `OK` — the outcome is
/// carried by the response prefix's `status`/`errno`, not the transport
/// status (a `DENIED` file pull is still an `OK` transport frame, the
/// same asymmetry `FilePushResult` uses).
pub fn encode_file_pull_response_frame(
    spec: &FilePullRespSpec<'_>,
    request_id: u64,
    epoch: u64,
    version: Version,
    out: &mut [u8],
) -> Result<usize, ExecAdapterError> {
    if out.len() < BASE_HEADER_LEN as usize {
        return Err(ExecAdapterError::Encode(DecodeError::OutputTooSmall));
    }
    let payload_len = spec
        .encode(&mut out[BASE_HEADER_LEN as usize..])
        .map_err(ExecAdapterError::Payload)?;
    seal_extension_frame(
        FILE_PULL_TYPE,
        Flags::EXTENSION | Flags::RESPONSE | Flags::ACK,
        request_id,
        epoch,
        StatusCode::OK,
        payload_len,
        version,
        out,
    )
}

=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
/// Serializes an `EXEC_OUTPUT` capture event (`EXTENSION|EVENT`,
/// `request_id = 0`) into `out`, encoding the chunk payload in place.
pub fn encode_exec_output_frame(
    spec: &ExecOutputSpec<'_>,
    epoch: u64,
    version: Version,
    out: &mut [u8],
) -> Result<usize, ExecAdapterError> {
    if out.len() < BASE_HEADER_LEN as usize {
        return Err(ExecAdapterError::Encode(DecodeError::OutputTooSmall));
    }
    let payload_len = spec
        .encode(&mut out[BASE_HEADER_LEN as usize..])
        .map_err(ExecAdapterError::Payload)?;
    seal_extension_frame(
        EXEC_OUTPUT_TYPE,
        Flags::EXTENSION | Flags::EVENT,
        0,
        epoch,
        StatusCode::OK,
        payload_len,
        version,
        out,
    )
}

// ─── Inbound classification and stub dispatch ───────────────────────────

/// Maximum argv[0] bytes a deferred command carries — the whitelist
/// names initramfs members only, so a longer program token can never
/// resolve; it is refused `EACCES` by the transport binding.
pub const DEFERRED_ARGV0_MAX: usize = 64;

/// An admitted `EXEC_COMMAND` parked for the transport binding to
/// fulfill asynchronously (lane-05 round-2: the COM2 bridge forwards
/// these to the init-side agent over the exec mailbox page).
///
/// The channel records the command instead of answering the stub when
/// `GuestChannel::set_exec_deferred` is on — the binding then either
/// pushes it to the mailbox (whitelisted argv0) or immediately answers
/// a typed refusal via [`GuestChannel::respond_exec_result`].
///
/// Lane-05 round-3: `args` carries the wire argv *tail* (argv[1..])
/// re-joined with single ASCII spaces — the exact opaque-tail shape
/// `run <name> <args...>` stages for `spawn-srv` and the loader hands
/// the child through its argv page. The child-side ABI specifies one
/// opaque string with whitespace tokenisation left to the child, so a
/// wire argument containing a literal space is indistinguishable from
/// two arguments — the same aliasing the shell's own `run` surface
/// already has. The join is bounded by
/// [`veridian_shared::gcp_exec::GCP_EXEC_ARGS_MAX`]: a tail that would
/// overflow is refused `E2BIG` at park time, never truncated.
#[derive(Clone, Copy, Debug)]
pub struct DeferredExec {
    /// Header correlation id the terminal response must echo.
    pub request_id: u64,
    /// `exec_token` the `ExecResultPayload` must echo.
    pub exec_token: u64,
    /// Caller-requested execution bound (`0` = executor default).
    pub timeout_ms: u32,
    /// Valid bytes in `argv0`.
    pub argv0_len: usize,
    /// argv[0] program token, bounded.
    pub argv0: [u8; DEFERRED_ARGV0_MAX],
    /// Valid bytes in `args` (`0` = no tail).
    pub args_len: usize,
    /// Re-joined argument tail (`argv[1..]`, space-separated).
    pub args: [u8; veridian_shared::gcp_exec::GCP_EXEC_ARGS_MAX],
}

/// An admitted `FILE_PUSH` chunk parked for the transport binding
/// (lane-05 round-4: the COM2 bridge forwards each chunk to the init
/// agent's push ring, which stages it and — on `COMMIT` — hands the
/// assembled file to the spawn-srv VFS write path).
///
/// Owning mirror of [`FilePushChunk`]: the mailbox slot cannot borrow,
/// so `name`/`chunk` are copied into fixed arrays bounded by the same
/// schema constants the decoder enforced.
#[derive(Clone, Copy, Debug)]
pub struct DeferredPush {
    /// Header correlation id the chunk response must echo.
    pub request_id: u64,
    /// `push_token` the `FilePushResult` must echo.
    pub push_token: u64,
    /// `FILE_PUSH_FLAG_*` bits.
    pub flags: u32,
    /// 0-based chunk index.
    pub seq: u32,
    /// Byte offset this chunk lands at.
    pub file_off: u32,
    /// Declared final byte count.
    pub total_len: u32,
    /// Valid bytes in `name`.
    pub name_len: usize,
    /// Destination name (present on `BEGIN`).
    pub name: [u8; FILE_PUSH_NAME_MAX],
    /// Valid bytes in `chunk`.
    pub chunk_len: usize,
    /// Chunk bytes.
    pub chunk: [u8; FILE_PUSH_CHUNK_MAX],
}

<<<<<<< HEAD
/// An admitted `FILE_PULL` request parked for the transport binding
/// (lane-05 round-5: the COM2 bridge either serves a window from the
/// shared pull-stage page itself or forwards a `BEGIN` to the init
/// agent's pull ring so the PULLFILE op stages the named file).
///
/// Owning mirror of [`FilePullReq`]: the mailbox slot cannot borrow,
/// so `name` is copied into a fixed array bounded by the same schema
/// constant the decoder enforced.
#[derive(Clone, Copy, Debug)]
pub struct DeferredPull {
    /// Header correlation id the response must echo.
    pub request_id: u64,
    /// `pull_token` the response must echo.
    pub pull_token: u64,
    /// `FILE_PULL_FLAG_*` bits (`BEGIN` on the open request).
    pub flags: u32,
    /// Window index the response must echo.
    pub seq: u32,
    /// Byte offset of the first wanted byte.
    pub file_off: u32,
    /// Requested window size (`1..=FILE_PULL_CHUNK_MAX`).
    pub want_len: u32,
    /// Valid bytes in `name` (`0` on non-`BEGIN` requests).
    pub name_len: usize,
    /// Source name (present on `BEGIN` only).
    pub name: [u8; FILE_PULL_NAME_MAX],
}

=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
/// One decoded exec-extension frame, payload-validated.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExecInbound<'a> {
    /// A well-formed `EXEC_COMMAND` request.
    Command {
        /// Header correlation ID (non-zero).
        request_id: u64,
        /// Header epoch.
        epoch: u64,
        /// Decoded bounded argv request.
        command: ExecCommand<'a>,
    },
    /// A terminal `EXEC_COMMAND` response. `result` is `Some` when the
    /// header status is `OK` (the payload carries the authoritative
    /// outcome); a non-`OK` status carries an empty payload and `None`.
    Result {
        /// Header correlation ID (non-zero).
        request_id: u64,
        /// Header epoch.
        epoch: u64,
        /// Header transport status.
        status: StatusCode,
        /// Decoded terminal result, present iff `status == OK`.
        result: Option<ExecResultPayload>,
    },
    /// An `EXEC_OUTPUT` capture event.
    Output {
        /// Header epoch.
        epoch: u64,
        /// Decoded bounded output chunk.
        output: ExecOutput<'a>,
    },
    /// A well-formed `FILE_PUSH` chunk request (lane-05 round-4).
    PushChunk {
        /// Header correlation ID (non-zero).
        request_id: u64,
        /// Header epoch.
        epoch: u64,
        /// Decoded bounded chunk.
        chunk: FilePushChunk<'a>,
    },
    /// A `FILE_PUSH` chunk response. `result` is `Some` when the header
    /// status is `OK`; a non-`OK` status carries an empty payload and
    /// `None` — the same refusal-shape split `Result` uses.
    PushResult {
        /// Header correlation ID (non-zero).
        request_id: u64,
        /// Header epoch.
        epoch: u64,
        /// Header transport status.
        status: StatusCode,
        /// Decoded chunk result, present iff `status == OK`.
        result: Option<FilePushResult>,
    },
<<<<<<< HEAD
    /// A well-formed `FILE_PULL` window request (lane-05 round-5).
    PullReq {
        /// Header correlation ID (non-zero).
        request_id: u64,
        /// Header epoch.
        epoch: u64,
        /// Decoded bounded window request.
        req: FilePullReq<'a>,
    },
    /// A `FILE_PULL` chunk-bearing response. `resp` is `Some` when the
    /// header status is `OK`; a non-`OK` status carries an empty payload
    /// and `None` — the same refusal-shape split `PushResult` uses.
    PullResp {
        /// Header correlation ID (non-zero).
        request_id: u64,
        /// Header epoch.
        epoch: u64,
        /// Header transport status.
        status: StatusCode,
        /// Decoded chunk response, present iff `status == OK`.
        resp: Option<FilePullResp<'a>>,
    },
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
}

/// Maps a decoded [`Frame`] to its exec-extension class — admission gated.
///
/// `Ok(None)` means the frame is not an exec kind — fall through to
/// `classify_inbound`. For an exec kind, admission requires its own
/// feature bit in the session's *committed* negotiated set
/// ([`FEATURE_GUEST_EXEC`] for `EXEC_COMMAND`/`EXEC_OUTPUT`,
<<<<<<< HEAD
/// [`FEATURE_GUEST_FILE_PUSH`] for `FILE_PUSH`,
/// [`FEATURE_GUEST_FILE_PULL`] for `FILE_PULL`) — i.e. the `Negotiation`
=======
/// [`FEATURE_GUEST_FILE_PUSH`] for `FILE_PUSH`) — i.e. the `Negotiation`
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
/// machine reached `Ready` and both HELLOs advertised the bit. Without
/// it the frame fails closed with [`ExecAdapterError::FeatureNotNegotiated`]
/// before flag or payload inspection; the negotiated bit is the only key
/// that opens this seam, and a build without `gcp-exec` can never set it.
/// `Err` means the frame claimed an exec message number but was
/// unadmitted, violated flag rules, or failed payload schema; such frames
/// must never reach a dispatcher. `Frame::decode` has already enforced
/// the header invariants (including the mandatory `EXTENSION` bit for
/// unknown kinds).
pub fn classify_exec<'a>(
    frame: &Frame<'a>,
    negotiation: &Negotiation,
) -> Result<Option<ExecInbound<'a>>, ExecAdapterError> {
    let raw = frame.header.message_type;
    if !is_exec_message_type(raw) {
        return Ok(None);
    }
    if !negotiation.feature_negotiated(required_feature_for(raw)) {
        return Err(ExecAdapterError::FeatureNotNegotiated);
    }
    validate_exec_flags(raw, frame.header.flags).map_err(ExecAdapterError::Flags)?;
    match raw {
        EXEC_COMMAND_TYPE => {
            if frame.header.flags.contains(Flags::RESPONSE) {
                if frame.header.status == StatusCode::OK {
                    let result = ExecResultPayload::decode(frame.payload)
                        .map_err(ExecAdapterError::Payload)?;
                    Ok(Some(ExecInbound::Result {
                        request_id: frame.header.request_id,
                        epoch: frame.header.epoch,
                        status: frame.header.status,
                        result: Some(result),
                    }))
                } else {
                    if !frame.payload.is_empty() {
                        return Err(ExecAdapterError::UnexpectedPayload);
                    }
                    Ok(Some(ExecInbound::Result {
                        request_id: frame.header.request_id,
                        epoch: frame.header.epoch,
                        status: frame.header.status,
                        result: None,
                    }))
                }
            } else {
                let command =
                    ExecCommand::decode(frame.payload).map_err(ExecAdapterError::Payload)?;
                Ok(Some(ExecInbound::Command {
                    request_id: frame.header.request_id,
                    epoch: frame.header.epoch,
                    command,
                }))
            }
        }
        EXEC_OUTPUT_TYPE => {
            let output = ExecOutput::decode(frame.payload).map_err(ExecAdapterError::Payload)?;
            Ok(Some(ExecInbound::Output {
                epoch: frame.header.epoch,
                output,
            }))
        }
        FILE_PUSH_TYPE => {
            if frame.header.flags.contains(Flags::RESPONSE) {
                if frame.header.status == StatusCode::OK {
                    let result = FilePushResult::decode(frame.payload)
                        .map_err(ExecAdapterError::Payload)?;
                    Ok(Some(ExecInbound::PushResult {
                        request_id: frame.header.request_id,
                        epoch: frame.header.epoch,
                        status: frame.header.status,
                        result: Some(result),
                    }))
                } else {
                    if !frame.payload.is_empty() {
                        return Err(ExecAdapterError::UnexpectedPayload);
                    }
                    Ok(Some(ExecInbound::PushResult {
                        request_id: frame.header.request_id,
                        epoch: frame.header.epoch,
                        status: frame.header.status,
                        result: None,
                    }))
                }
            } else {
                let chunk =
                    FilePushChunk::decode(frame.payload).map_err(ExecAdapterError::Payload)?;
                Ok(Some(ExecInbound::PushChunk {
                    request_id: frame.header.request_id,
                    epoch: frame.header.epoch,
                    chunk,
                }))
            }
        }
<<<<<<< HEAD
        FILE_PULL_TYPE => {
            if frame.header.flags.contains(Flags::RESPONSE) {
                if frame.header.status == StatusCode::OK {
                    let resp = FilePullResp::decode(frame.payload)
                        .map_err(ExecAdapterError::Payload)?;
                    Ok(Some(ExecInbound::PullResp {
                        request_id: frame.header.request_id,
                        epoch: frame.header.epoch,
                        status: frame.header.status,
                        resp: Some(resp),
                    }))
                } else {
                    if !frame.payload.is_empty() {
                        return Err(ExecAdapterError::UnexpectedPayload);
                    }
                    Ok(Some(ExecInbound::PullResp {
                        request_id: frame.header.request_id,
                        epoch: frame.header.epoch,
                        status: frame.header.status,
                        resp: None,
                    }))
                }
            } else {
                let req =
                    FilePullReq::decode(frame.payload).map_err(ExecAdapterError::Payload)?;
                Ok(Some(ExecInbound::PullReq {
                    request_id: frame.header.request_id,
                    epoch: frame.header.epoch,
                    req,
                }))
            }
        }
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
        _ => Err(ExecAdapterError::NotExecFrame(raw)),
    }
}

/// Stub dispatch for the draft extension: accepts a well-formed
/// `EXEC_COMMAND` request on a session that negotiated
/// [`FEATURE_GUEST_EXEC`] and deterministically answers
/// [`ExecResultPayload::not_implemented`] (`NotImplemented` / `ENOSYS`).
///
/// Admission flows through [`classify_exec`]: `negotiation` must be
/// `Ready` with the exec bit committed, or the frame fails closed with
/// `FeatureNotNegotiated` before the payload is inspected.
///
/// This is a protocol-shape placeholder, not an executor: the result is
/// identical for every command and depends only on the correlation token.
/// No process launch, namespace, or capability mediation exists behind
/// this surface — enabling real execution requires architect sign-off on
/// the open questions in `docs/phase-11_5-gcp-exec-proposal.md`.
pub fn dispatch_exec_command(
    frame: &Frame<'_>,
    negotiation: &Negotiation,
) -> Result<ExecResultPayload, ExecAdapterError> {
    match classify_exec(frame, negotiation)? {
        Some(ExecInbound::Command { command, .. }) => {
            Ok(ExecResultPayload::not_implemented(command.exec_token))
        }
        Some(_) => Err(ExecAdapterError::WrongShape),
        None => Err(ExecAdapterError::NotExecFrame(frame.header.message_type)),
    }
}

/// End-to-end stub: validates an inbound `EXEC_COMMAND` request frame on
/// an exec-negotiated session and writes the complete
/// `EXTENSION|RESPONSE|ACK` `ExecResult` wire frame (status `OK`, payload
/// = not-implemented result) into `out`. `epoch` is the responder's
/// session epoch.
pub fn exec_not_implemented_response(
    frame: &Frame<'_>,
    negotiation: &Negotiation,
    epoch: u64,
    version: Version,
    out: &mut [u8],
) -> Result<usize, ExecAdapterError> {
    let result = dispatch_exec_command(frame, negotiation)?;
    encode_exec_result_frame(&result, frame.header.request_id, epoch, version, out)
}
