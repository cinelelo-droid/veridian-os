#![allow(dead_code)]
#![forbid(unsafe_code)]
#![allow(clippy::missing_errors_doc)]
#![allow(clippy::must_use_candidate)]

//! # GCP transport adapter (lane 05 — linux-bridge)
//!
//! `wire` defines the canonical frame format and `state` defines the
//! protocol state machines; both are transport-neutral. The state-machine
//! API assumes an external "adapter" (`mark_send_attempted` /
//! `mark_send_accepted` / `mark_pending` / `TransportLost`): a component
//! that owns byte serialization and delivery but never protocol semantics.
//!
//! This module supplies that adapter core, in four transport-neutral halves:
//!
//! - **Send serialization** — [`encode_request`], [`encode_request_frame`],
//!   [`encode_response_frame`], [`encode_event_frame`], [`encode_hello`]
//!   map retained ledger records and payloads to canonical wire frames,
//!   applying the per-kind flag rules from `wire-registry.toml`
//!   (`CANCEL` for `CancelRequest`, `RESPONSE|ACK` for responses,
//!   `EVENT` for `Hello`/telemetry, none otherwise).
//!
//! - **Receive reassembly** — [`StreamDecoder`] is a bounded, allocation-free
//!   incremental decoder for byte-stream transports (the emulated COM1 UART
//!   on the VMX Linux path is the concrete instance: it is shared with the
//!   guest's console output, so arbitrary text precedes and interleaves
//!   protocol bytes). It resynchronizes on the `VGCP` magic, retains a
//!   partial magic suffix across chunk boundaries, bounds every frame by
//!   the negotiated `MAX_MESSAGE_LEN`, and reports per-stream statistics.
//!
//! - **Inbound classification** — [`classify_inbound`] maps a decoded
//!   [`Frame`] to [`InboundClass`], the single structural routing decision
//!   the dispatch loop needs: `Request` → `admit_request` / handshake,
//!   `Response` → `apply_response` / handshake confirmation, `Event` →
//!   `receive_hello` / telemetry monitor.
//!
//! - **Negotiation seam** — [`negotiation_send_hello`] /
//!   [`negotiation_receive_frame`] drive the [`Negotiation`] machine
//!   (`state`): commit the local HELLO, accept the peer's capability
//!   HELLO, and commit the negotiated feature intersection that gates
//!   negotiated-feature dispatch (e.g. GCP-EXEC under `gcp-exec`).
//!
//! No OS or transport types appear here; a UART driver, MMIO ring, or
//! virtio-console queue feeds [`StreamDecoder::push`] and writes the encoded
//! output.

use crate::guest_control::state::{
    InboundResponse, Negotiation, NegotiationError, OutboundRequest, OutboundRequestState,
    RequestMeta,
};
use crate::guest_control::wire::{
    encode_frame, DecodeError, Flags, Frame, Header, HelloPayload, MessageType, PayloadError,
    StatusCode, Version, BASE_HEADER_LEN, MAGIC, MAX_MESSAGE_LEN, MIN_SUPPORTED_MINOR,
    SUPPORTED_MAJOR,
};

/// Default stream-decoder capacity: the largest legal GCP frame.
pub const STREAM_CAPACITY: usize = MAX_MESSAGE_LEN as usize;

/// Errors produced by the adapter's encode and classify paths.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdapterError {
    /// The retained record is in a state that must not be (re)serialized
    /// for send — terminal, never-sent, cancelled, or owned by an in-flight
    /// cancellation. Only live states (`Prepared`, `SendAttempted`,
    /// `SendAccepted`, `Pending`) may produce wire bytes.
    NotSendable,
    /// The message kind is not legal on this adapter path (e.g. an event
    /// kind passed to a request encoder).
    InvalidKind,
    /// Header construction or frame encoding was rejected.
    Encode(DecodeError),
    /// Payload encoding failed.
    Payload(PayloadError),
    /// The inbound frame carries a message kind unknown to GCP v1. Per
    /// `wire-registry.toml`, `EXTENSION` is rejected before dispatch, so an
    /// unknown kind can only reach classification through an extension flag
    /// that this registry does not admit.
    UnsupportedMessageType(u16),
    /// The [`Negotiation`] seam rejected the input — sequencing,
    /// contradictory peer HELLO, or deadline expiry.
    Negotiation(NegotiationError),
}

// ─── Send path ─────────────────────────────────────────────────────────

/// Kinds that appear on the wire as requests (registry `wire_shape` is a
/// request shape or target-inherited). `Hello` and the telemetry events are
/// never requests; they take [`encode_event_frame`].
const fn is_request_kind(kind: MessageType) -> bool {
    matches!(
        kind,
        MessageType::NegotiateVersion
            | MessageType::RegisterService
            | MessageType::UnregisterService
            | MessageType::GrantResource
            | MessageType::RevokeResource
            | MessageType::StartComponent
            | MessageType::StopComponent
            | MessageType::CancelRequest
            | MessageType::ResetEpoch
            | MessageType::ShutdownGuest
    )
}

/// Kinds that appear on the wire as unilateral/bilateral events.
const fn is_event_kind(kind: MessageType) -> bool {
    matches!(
        kind,
        MessageType::Hello
            | MessageType::Heartbeat
            | MessageType::ReportHealth
            | MessageType::ReportCrash
    )
}

/// Serializes one request frame into `out`; returns the encoded length.
///
/// This is the raw request primitive — it carries no retained-record gate,
/// so handshake traffic (`NegotiateVersion`, `ResetEpoch`) that lives
/// outside the outbound tracker can use it too. `CancelRequest` is emitted
/// with the `CANCEL` flag; every other request kind carries no flags. The
/// `service_id` header field is always zero: the inbound ledger rejects
/// non-zero values on the GCP-1 surface.
pub fn encode_request_frame(
    kind: MessageType,
    request_id: u64,
    epoch: u64,
    payload: &[u8],
    version: Version,
    out: &mut [u8],
) -> Result<usize, AdapterError> {
    if !is_request_kind(kind) {
        return Err(AdapterError::InvalidKind);
    }
    let flags = if kind == MessageType::CancelRequest {
        Flags::from_bits(Flags::CANCEL).map_err(AdapterError::Encode)?
    } else {
        Flags::empty()
    };
    let payload_len =
        u32::try_from(payload.len()).map_err(|_| AdapterError::Encode(DecodeError::MessageTooLarge))?;
    let header = Header::new_for_version(
        version,
        kind,
        flags,
        request_id,
        epoch,
        0,
        StatusCode::OK,
        payload_len,
    )
    .map_err(AdapterError::Encode)?;
    encode_frame(header, &[], payload, out).map_err(AdapterError::Encode)
}

/// Serializes a retained outbound record into `out`.
///
/// The record must be live: `Prepared` (first send), or `SendAttempted` /
/// `SendAccepted` / `Pending` (byte-level retransmission of the identical
/// frame — the ledger's duplicate-admission rules make an identical resend
/// harmless). Terminal, `NotSent`, and cancel-owned states fail closed:
/// encoding them would put bytes on the wire for a request the protocol
/// no longer considers in flight.
pub fn encode_request(
    request: &OutboundRequest,
    version: Version,
    out: &mut [u8],
) -> Result<usize, AdapterError> {
    match request.state {
        OutboundRequestState::Prepared
        | OutboundRequestState::SendAttempted
        | OutboundRequestState::SendAccepted
        | OutboundRequestState::Pending => {}
        _ => return Err(AdapterError::NotSendable),
    }
    encode_request_frame(
        request.kind,
        request.id,
        request.epoch,
        request.request_payload_bytes(),
        version,
        out,
    )
}

/// Serializes a retained inbound-ledger response into `out`.
///
/// `epoch` is the session epoch — `InboundResponse` deliberately does not
/// retain it (the binding owns the epoch); the caller passes the session's
/// current epoch. Flags are `RESPONSE|ACK`, `service_id` is zero.
pub fn encode_response_frame(
    response: &InboundResponse,
    epoch: u64,
    version: Version,
    out: &mut [u8],
) -> Result<usize, AdapterError> {
    if !is_request_kind(response.message_type) {
        return Err(AdapterError::InvalidKind);
    }
    let payload = response.payload_bytes();
    let payload_len =
        u32::try_from(payload.len()).map_err(|_| AdapterError::Encode(DecodeError::MessageTooLarge))?;
    let flags = Flags::from_bits(Flags::RESPONSE | Flags::ACK).map_err(AdapterError::Encode)?;
    let header = Header::new_for_version(
        version,
        response.message_type,
        flags,
        response.request_id,
        epoch,
        0,
        response.status,
        payload_len,
    )
    .map_err(AdapterError::Encode)?;
    encode_frame(header, &[], payload, out).map_err(AdapterError::Encode)
}

/// Serializes an event frame (`Hello`, `Heartbeat`, `ReportHealth`,
/// `ReportCrash`) into `out`. Events carry `request_id = 0`; the `epoch`
/// parameter is the sender's current epoch (`hello.epoch` for HELLO).
pub fn encode_event_frame(
    kind: MessageType,
    epoch: u64,
    payload: &[u8],
    version: Version,
    out: &mut [u8],
) -> Result<usize, AdapterError> {
    if !is_event_kind(kind) {
        return Err(AdapterError::InvalidKind);
    }
    let payload_len =
        u32::try_from(payload.len()).map_err(|_| AdapterError::Encode(DecodeError::MessageTooLarge))?;
    let flags = Flags::from_bits(Flags::EVENT).map_err(AdapterError::Encode)?;
    let header = Header::new_for_version(
        version,
        kind,
        flags,
        0,
        epoch,
        0,
        StatusCode::OK,
        payload_len,
    )
    .map_err(AdapterError::Encode)?;
    encode_frame(header, &[], payload, out).map_err(AdapterError::Encode)
}

/// Serializes a HELLO event. HELLO precedes version negotiation, so the
/// header is emitted at the protocol floor (`1.0`) — the payload, not the
/// header, carries the offered version range.
pub fn encode_hello(hello: &HelloPayload, out: &mut [u8]) -> Result<usize, AdapterError> {
    let payload = hello.encode().map_err(AdapterError::Payload)?;
    let floor = Version {
        major: SUPPORTED_MAJOR,
        minor: MIN_SUPPORTED_MINOR,
    };
    encode_event_frame(MessageType::Hello, hello.epoch, &payload, floor, out)
}

// ─── Receive path ──────────────────────────────────────────────────────

/// Result of a [`StreamDecoder::poll`] scan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StreamPoll {
    /// A complete, fully validated frame occupies the head of the buffer;
    /// read it via [`StreamDecoder::frame`] and release it via
    /// [`StreamDecoder::consume`].
    Ready,
    /// No complete frame is buffered; feed more bytes.
    NeedMore,
    /// The bytes at the candidate `VGCP` marker formed a syntactically
    /// plausible length field but failed full frame validation. The marker
    /// was skipped (resync) and scanning resumes on the next `poll`.
    Rejected(DecodeError),
}

/// Cumulative byte-accounting for a [`StreamDecoder`]. `pushed` counts
/// every accepted byte; `dropped` counts every discarded byte (garbage,
/// resync skips, overflow); `resyncs` counts scan restarts after a bad
/// marker; `oversized` counts headers whose declared length can never fit
/// the buffer; `emitted` counts consumed frames.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct StreamStats {
    pub pushed: u64,
    pub dropped: u64,
    pub resyncs: u64,
    pub oversized: u64,
    pub emitted: u64,
}

/// Bounded incremental GCP frame reassembly for byte-stream transports.
///
/// The decoder owns a fixed `CAP`-byte buffer. `CAP` defaults to
/// [`STREAM_CAPACITY`] (one full `MAX_MESSAGE_LEN` frame); a smaller `CAP`
/// is legal — headers declaring a `total_len` above `CAP` are skipped and
/// counted as `oversized` rather than waited on forever.
///
/// Usage is three-phase: [`push`](Self::push) transport bytes,
/// [`poll`](Self::poll) until [`StreamPoll::Ready`], then
/// [`frame`](Self::frame) to inspect and [`consume`](Self::consume) to
/// release. A returned `Frame` borrows the decoder, so the borrow checker
/// enforces read-before-consume.
pub struct StreamDecoder<const CAP: usize = STREAM_CAPACITY> {
    buf: [u8; CAP],
    len: usize,
    ready: usize,
    stats: StreamStats,
}

impl<const CAP: usize> StreamDecoder<CAP> {
    /// Creates an empty decoder.
    pub const fn new() -> Self {
        Self {
            buf: [0; CAP],
            len: 0,
            ready: 0,
            stats: StreamStats {
                pushed: 0,
                dropped: 0,
                resyncs: 0,
                oversized: 0,
                emitted: 0,
            },
        }
    }

    /// Clears buffered bytes and counters — the reset bound for a fresh
    /// transport epoch (a stale half-frame must never leak across a
    /// session reset).
    pub fn reset(&mut self) {
        self.len = 0;
        self.ready = 0;
        self.stats = StreamStats::default();
    }

    /// Bytes currently held (partial frame plus any not-yet-scanned tail).
    pub const fn buffered(&self) -> usize {
        self.len
    }

    /// Cumulative stream statistics.
    pub const fn stats(&self) -> StreamStats {
        self.stats
    }

    /// Appends transport bytes. On overflow the oldest buffered byte is
    /// discarded — unless a validated frame is pending consumption
    /// (`ready != 0`), in which case the incoming byte is discarded: a
    /// ready frame is never corrupted by a push. Discarded bytes are
    /// counted in `stats.dropped`.
    pub fn push(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            if self.len == CAP {
                if self.ready == 0 {
                    self.buf.copy_within(1..self.len, 0);
                    self.len -= 1;
                }
                self.stats.dropped += 1;
                if self.ready != 0 {
                    continue;
                }
            }
            self.buf[self.len] = byte;
            self.len += 1;
            self.stats.pushed += 1;
        }
    }

    /// Returns the validated pending frame, if [`poll`](Self::poll)
    /// reported [`StreamPoll::Ready`].
    pub fn frame(&self) -> Option<Frame<'_>> {
        if self.ready == 0 {
            return None;
        }
        // The ready region was validated by poll and is unchanged since;
        // re-decode is deterministic and can only succeed.
        Frame::decode(&self.buf[..self.ready]).ok()
    }

    /// Releases the pending frame, making its buffer space writable again.
    pub fn consume(&mut self) {
        if self.ready != 0 {
            self.drain(self.ready);
            self.ready = 0;
            self.stats.emitted += 1;
        }
    }

    /// Scans buffered bytes for the next complete frame.
    ///
    /// Resynchronization rule: non-`VGCP` bytes are dropped until the magic
    /// appears at offset 0 (a trailing partial magic is retained across
    /// chunk boundaries). With the magic at offset 0, header-length sanity
    /// is checked cheaply before waiting for `total_len` bytes; structurally
    /// impossible headers and `total_len > CAP` declarations skip the marker
    /// and keep scanning. A complete candidate is then fully validated by
    /// [`Frame::decode`]: success yields [`StreamPoll::Ready`], failure
    /// yields [`StreamPoll::Rejected`] and skips the marker.
    pub fn poll(&mut self) -> StreamPoll {
        loop {
            if self.ready != 0 {
                return StreamPoll::Ready;
            }
            match find_magic(&self.buf[..self.len]) {
                Some(0) => {}
                Some(at) => {
                    self.drain(at);
                    self.stats.dropped += at as u64;
                    self.stats.resyncs += 1;
                }
                None => {
                    let keep = trailing_magic_prefix(&self.buf[..self.len]);
                    let drop = self.len - keep;
                    if drop != 0 {
                        self.drain(drop);
                        self.stats.dropped += drop as u64;
                        self.stats.resyncs += 1;
                    }
                    return StreamPoll::NeedMore;
                }
            }
            // `MAGIC` is anchored at buf[0].
            if self.len < BASE_HEADER_LEN as usize {
                return StreamPoll::NeedMore;
            }
            let header_len = u16::from_le_bytes([self.buf[8], self.buf[9]]) as usize;
            let total_len =
                u32::from_le_bytes([self.buf[12], self.buf[13], self.buf[14], self.buf[15]])
                    as usize;
            let insane = header_len < BASE_HEADER_LEN as usize
                || !header_len.is_multiple_of(8)
                || total_len < header_len
                || total_len > MAX_MESSAGE_LEN as usize;
            if insane || total_len > CAP {
                self.stats.resyncs += 1;
                if !insane {
                    self.stats.oversized += 1;
                }
                self.drain(1);
                self.stats.dropped += 1;
                continue;
            }
            if self.len < total_len {
                return StreamPoll::NeedMore;
            }
            match Frame::decode(&self.buf[..total_len]) {
                Ok(_) => {
                    self.ready = total_len;
                    return StreamPoll::Ready;
                }
                Err(error) => {
                    self.drain(1);
                    self.stats.dropped += 1;
                    self.stats.resyncs += 1;
                    return StreamPoll::Rejected(error);
                }
            }
        }
    }

    /// Discards the first `n` buffered bytes. Callers only drain garbage
    /// while `ready == 0`, or drain exactly the pending frame region from
    /// [`consume`](Self::consume) — bytes inside an unconsumed ready frame
    /// are never partially removed.
    fn drain(&mut self, n: usize) {
        debug_assert!(self.ready == 0 || n <= self.ready);
        if n >= self.len {
            self.len = 0;
            return;
        }
        self.buf.copy_within(n..self.len, 0);
        self.len -= n;
    }
}

impl<const CAP: usize> Default for StreamDecoder<CAP> {
    fn default() -> Self {
        Self::new()
    }
}

/// Returns the offset of the first `VGCP` marker.
fn find_magic(buf: &[u8]) -> Option<usize> {
    buf.windows(MAGIC.len()).position(|w| w == MAGIC)
}

/// Length of the longest buffer suffix that is a strict prefix of `VGCP`
/// (0..=3) — the resync state retained when a marker straddles chunks.
fn trailing_magic_prefix(buf: &[u8]) -> usize {
    let max = MAGIC.len() - 1;
    let mut keep = usize::min(max, buf.len());
    while keep > 0 {
        if buf[buf.len() - keep..] == MAGIC[..keep] {
            return keep;
        }
        keep -= 1;
    }
    0
}

// ─── Inbound classification ────────────────────────────────────────────

/// Structural routing decision for one decoded inbound frame.
///
/// The variant carries the [`RequestMeta`] view the state machines consume:
/// `Request` feeds `InboundRequestLedger`/`admit_request` (or the handshake
/// for `NegotiateVersion`/`ResetEpoch`), `Response` feeds
/// `OutboundRequestTracker::apply_response` (or the handshake confirmation),
/// `Event` feeds `receive_hello` or the telemetry monitor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InboundClass {
    /// A request frame awaiting admission (`flags` none or `CANCEL`).
    Request(RequestMeta),
    /// A response frame correlated to an outbound request (`RESPONSE|ACK`).
    Response(RequestMeta),
    /// An unsolicited event frame (`EVENT`): `Hello` or telemetry kinds.
    Event(RequestMeta),
}

/// Maps a decoded [`Frame`] to its dispatch class.
///
/// This is deliberately structural: `Frame::decode` has already enforced
/// the registry's flag rules per known message kind, so a `RESPONSE`-flagged
/// `Hello` or a `CANCEL`-flagged `ShutdownGuest` can never reach here. The
/// only residual failure is an unknown message kind — reachable only under
/// `EXTENSION`, which `wire-registry.toml` policy rejects before dispatch.
/// Semantic checks (direction, epoch, role, version binding) stay in the
/// state machines this feeds.
pub fn classify_inbound(frame: &Frame<'_>) -> Result<InboundClass, AdapterError> {
    let header = &frame.header;
    let message_type = MessageType::from_raw(header.message_type)
        .ok_or(AdapterError::UnsupportedMessageType(header.message_type))?;
    let meta = RequestMeta {
        message_type,
        flags: header.flags,
        request_id: header.request_id,
        epoch: header.epoch,
        service_id: header.service_id,
        status: header.status,
        version: Version {
            major: header.major,
            minor: header.minor,
        },
    };
    if header.flags.contains(Flags::RESPONSE) {
        Ok(InboundClass::Response(meta))
    } else if header.flags.contains(Flags::EVENT) {
        Ok(InboundClass::Event(meta))
    } else {
        Ok(InboundClass::Request(meta))
    }
}

// ─── Negotiation seam ──────────────────────────────────────────────────

/// Serializes the local HELLO from `negotiation` and commits the peer
/// deadline — the send half of the capability-negotiation seam
/// (`Init` → `HelloSent`, identical re-emits for retransmission).
///
/// `now` is the caller's logical tick; it bounds the peer's HELLO window
/// (see [`Negotiation::tick`]). The frame is emitted at the protocol floor
/// by [`encode_hello`]; everything the wire needs is in the payload.
pub fn negotiation_send_hello(
    negotiation: &mut Negotiation,
    now: u64,
    out: &mut [u8],
) -> Result<usize, AdapterError> {
    let hello = negotiation
        .local_hello_to_send(now)
        .map_err(AdapterError::Negotiation)?;
    encode_hello(&hello, out)
}

/// Feeds one decoded inbound frame through the negotiation seam.
///
/// `Ok(true)`: the frame was the peer `Hello` event; its payload decoded
/// and `negotiation.receive_hello` accepted it (state now
/// `CapsExchanged`/`Failed` per machine rules). `Ok(false)`: the frame is
/// not a `Hello` event — the normal dispatch path owns it. Decode and
/// machine rejections surface as `AdapterError::Payload` /
/// `AdapterError::Negotiation`.
pub fn negotiation_receive_frame(
    negotiation: &mut Negotiation,
    frame: &Frame<'_>,
) -> Result<bool, AdapterError> {
    let header = &frame.header;
    if MessageType::from_raw(header.message_type) != Some(MessageType::Hello)
        || !header.flags.contains(Flags::EVENT)
    {
        return Ok(false);
    }
    let hello = HelloPayload::decode(frame.payload).map_err(AdapterError::Payload)?;
    negotiation
        .receive_hello(hello)
        .map_err(AdapterError::Negotiation)?;
    Ok(true)
}
