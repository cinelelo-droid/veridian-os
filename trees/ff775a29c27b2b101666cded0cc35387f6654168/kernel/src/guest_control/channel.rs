#![allow(dead_code)]
#![forbid(unsafe_code)]
#![allow(clippy::missing_errors_doc)]
#![allow(clippy::must_use_candidate)]

//! # GCP guest channel binding (lane 05 — linux-bridge, round 3)
//!
//! `wire`, `state`, and `adapter` are transport-neutral: they encode
//! frames, reassemble byte streams, and run the [`Negotiation`] seam, but
//! nothing in them *moves* a byte. This module is the transport-bound
//! half: [`GuestChannel`] owns one [`StreamDecoder`] (guest → host), one
//! [`Negotiation`] machine, and one bounded TX queue (host → guest), and
//! turns them into the single feed point a transport owner drives:
//!
//! - **Inbound (guest → host)** — the transport calls
//!   [`feed_rx`](Self::feed_rx) with raw bytes. Each decoded frame first
//!   meets the negotiation seam: a `Hello` event drives the machine
//!   (`HelloSent` → `CapsExchanged`, committed to `Ready` here), and only
//!   frames the seam does not claim reach classification. Extension kinds
//!   (the `gcp-exec` draft) are gated on the *committed* negotiated bit;
//!   ratified kinds are classified, counted, and handed to the admission
//!   layer ([`Admission`]) — see below.
//! - **Outbound (host → guest)** — [`arm`](Self::arm) serializes the local
//!   HELLO into the TX queue (committing the peer deadline), every
//!   emitted refusal/response lands in the same queue, and
//!   [`send_request`](Self::send_request) emits supervisor-originated
//!   requests once the admission layer is bound. The transport pops
//!   one byte per guest read via [`pop_tx`](Self::pop_tx) — on the SVM
//!   COM1 model that is the `RBR` read, with `LSR.DR`/`IIR.RDAI` reflecting
//!   queue occupancy.
//! - **Deadline** — [`tick`](Self::tick) pumps the negotiation deadline on
//!   the caller's logical clock (the SVM exit handler passes the running
//!   exit count; a production binding passes a timer tick).
//!
//! The concrete instance today is the emulated 16550 in
//! `arch::x86_64::svm` (`hypervisor-linux-smoke` + `guest-control`): guest
//! THR writes are console text *and* protocol bytes interleaved on one
//! wire — [`StreamDecoder`] resynchronizes on `VGCP` magic exactly as
//! designed. A virtio-console queue or MMIO ring could feed the same API
//! unchanged.
//!
//! ## Refusal shape (decision — see `docs/phase-11_5-gcp-exec-proposal.md`)
//!
//! An `EXEC_COMMAND` *request* arriving while the session has not
//! committed `FEATURE_GUEST_EXEC` gets an **on-wire
//! `StatusCode::INVALID_STATE`** response (`EXTENSION|RESPONSE|ACK`,
//! echoed `request_id`, empty payload) rather than silence: the frame was
//! well-formed, a response shape exists for the kind, and a supervised
//! bring-up needs a deterministic refusal the peer can distinguish from
//! transport loss. Only header fields are consulted — the payload is
//! never decoded for an unadmitted kind. All other unadmitted shapes
//! (`EXEC_OUTPUT` events, malformed flags, unknown extension kinds) are
//! refused adapter-side and counted — no response shape exists for them.
//! With `gcp-exec` off the kinds are simply unknown and meet the shipped
//! `UnsupportedMessageType` refusal, also silent.
//!
//! ## Admission layer (lane 05 — bound seam)
//!
//! Once the negotiation seam commits `Ready`, ratified request/response/
//! event frames are routed through the real protocol machines — the
//! `InboundRequestLedger`, `OutboundRequestTracker`, and
//! `TelemetryMonitor` of `state` — driven against a GCP-2 [`Handshake`]
//! the channel carries to `Operational`. The HELLO exchange already puts
//! both version offers and both feature words on the wire, so for a
//! supervisor-local channel the selection is *derived*, not exchanged:
//! [`Handshake::begin_negotiation`] computes exactly `select_version`
//! over the two HELLOs and [`Handshake::confirm_negotiation`] commits it
//! — no `NEGOTIATE_VERSION` frame is emitted (the peer derives the same
//! selection from the same HELLOs; a peer that disagrees simply stamps
//! headers the machines refuse). A session that cannot produce a common
//! version — or a non-supervisor local role, whose binding needs the
//! inbound `NEGOTIATE_VERSION` path not wired here — never binds: every
//! classified frame is refused `Inactive`, fail-closed.
//!
//! What admission enforces now (all verdicts are the state machines' own;
//! the classify counters above stay as the audit trail underneath):
//!
//! - duplicate request ids — a byte-identical resend is the ledger's
//!   `DuplicateIdentical` (idempotent, retained response replayed when
//!   one exists), a same-id/different-body is `RequestConflict`;
//! - orphan responses — `apply_response` with no retained outbound
//!   record is `OrphanResponse` (every response whose id
//!   [`send_request`](GuestChannel::send_request) never allocated);
//! - negotiated-feature violations (`FeatureNotNegotiated`), wrong
//!   direction (`WrongDirection`), wrong/foreign epoch (`InvalidEpoch`,
//!   `StaleResponse`), header/version mismatches (`InvalidHeader`,
//!   `InvalidVersion`), and payload-schema failures (`InvalidPayload`)
//!   are all refused before any record is retained;
//! - telemetry sequencing — stale and conflicting heartbeat/health/
//!   crash sequences are the monitor's `Stale`/`ConflictingDuplicate`
//!   verdicts, never silently recounted;
//! - ledger-produced answers (e.g. a `CancelRequest` result, or a
//!   retained response replayed for a duplicate) are the only
//!   inbound-produced bytes on TX — admission refusals themselves are
//!   silent + retained in `last_admission_error`, matching the
//!   negotiation-seam discipline;
//! - the emit side, [`send_request`](GuestChannel::send_request),
//!   prepares retained records through the same outbound tracker the
//!   response path applies — a peer response carrying the allocated
//!   request id meets the tracker's real verdict (`Accepted`,
//!   `DuplicateIdentical`, `LateResponse`), not `OrphanResponse`.

use crate::guest_control::adapter::{
    classify_inbound, encode_request, encode_response_frame, negotiation_receive_frame,
    negotiation_send_hello, AdapterError, InboundClass, StreamDecoder, StreamPoll, StreamStats,
};
use crate::guest_control::state::{
    Handshake, HandshakeState, InboundRequestLedger, InboundResponse, Negotiation,
    NegotiationError, NegotiationState, OutboundRequestTracker, RequestDisposition, RequestError,
    RequestMeta, ResponseDisposition, TelemetryConfig, TelemetryDisposition, TelemetryError,
    TelemetryMeta, TelemetryMonitor,
};
use crate::guest_control::wire::{
    CrashReport, Frame, HealthPayload, HeartbeatPayload, HelloPayload, MessageType,
};
#[cfg(feature = "gcp-exec")]
use crate::guest_control::wire::{Flags, StatusCode, Version, BASE_HEADER_LEN};
#[cfg(feature = "gcp-exec")]
use crate::guest_control::exec::{
    classify_exec, encode_exec_refusal_frame, encode_exec_result_frame,
<<<<<<< HEAD
    encode_file_pull_response_frame, encode_file_push_result_frame, encode_pull_refusal_frame,
    encode_push_refusal_frame, exec_not_implemented_response, DeferredExec, DeferredPull,
    DeferredPush, ExecAdapterError, ExecInbound, DEFERRED_ARGV0_MAX,
};
#[cfg(feature = "gcp-exec")]
use veridian_shared::gcp_exec::{
    ExecResultPayload, FilePullRespSpec, FilePushResult, EXEC_COMMAND_TYPE, ERRNO_E2BIG,
    ERRNO_EAGAIN, ERRNO_ENOSYS, FILE_PULL_NAME_MAX, FILE_PULL_TYPE, FILE_PUSH_TYPE,
    GCP_EXEC_ARGS_MAX, GCP_PULL_ST_DENIED,
=======
    encode_file_push_result_frame, encode_push_refusal_frame, exec_not_implemented_response,
    DeferredExec, DeferredPush, ExecAdapterError, ExecInbound, DEFERRED_ARGV0_MAX,
};
#[cfg(feature = "gcp-exec")]
use veridian_shared::gcp_exec::{
    ExecResultPayload, FilePushResult, EXEC_COMMAND_TYPE, ERRNO_E2BIG, ERRNO_EAGAIN,
    ERRNO_ENOSYS, FILE_PUSH_TYPE, GCP_EXEC_ARGS_MAX,
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
};

/// Default RX reassembly capacity for a channel bound to a stream
/// transport. Sized above the largest frame this seam can act on (a
/// maximal `EXEC_COMMAND`, 64-byte header + 24-byte prefix + 4096-byte
/// argv = 4184 B) with headroom — larger ratified frames (e.g. a 60 KiB
/// `ReportCrash`) are skipped as oversized and counted rather than
/// buffered, since no ratified dispatch is wired here yet.
pub const CHANNEL_RX_CAPACITY: usize = 8 * 1024;

/// Default TX queue capacity for host → guest bytes. A HELLO is 120 B,
/// an `INVALID_STATE` refusal is 64 B, and the ENOSYS exec result is
/// 96 B — 2 KiB absorbs a HELLO plus a refusal burst with headroom.
pub const CHANNEL_TX_CAPACITY: usize = 2 * 1024;

/// Cumulative accounting for a [`GuestChannel`]. Every inbound byte and
/// every routing decision lands here so a transport owner (or a serial
/// log) can audit what the wire did without holding the decoder open.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ChannelStats {
    /// Guest → host bytes pushed into the decoder.
    pub rx_bytes: u64,
    /// Complete frames decoded and classified.
    pub frames: u64,
    /// Peer HELLO events accepted by the negotiation seam.
    pub hello_accepted: u64,
    /// `CapsExchanged → Ready` commits performed by this channel.
    pub ready_commits: u64,
    /// HELLO/negotiation seam rejections (duplicates, contradictions,
    /// sequencing, deadline).
    pub negotiation_errors: u64,
    /// The most recent negotiation-seam rejection — the *reason* a
    /// session was refused (`InvalidHello`, `InvalidRole`, stale/future
    /// epoch, `ConflictingHello`, sequencing, `Timeout`, tick
    /// regression), retained so a transport owner or serial log can
    /// report why the seam refused, not only that it did. `None` until
    /// the first rejection; overwritten by each subsequent one.
    pub last_negotiation_error: Option<AdapterError>,
    /// Frames rejected by the stream layer (`poll` → `Rejected`).
    pub stream_rejected: u64,
    /// Ratified registry frames classified as requests.
    pub registry_requests: u64,
    /// Ratified registry frames classified as responses.
    pub registry_responses: u64,
    /// Ratified registry frames classified as events (non-HELLO).
    pub registry_events: u64,
    /// Frames whose message kind is unknown to this build (includes every
    /// extension kind when `gcp-exec` is off).
    pub unsupported_kinds: u64,
    /// Decoded frames rejected by classification for non-kind reasons
    /// (should be unreachable — `Frame::decode` has already enforced
    /// header invariants).
    pub classify_errors: u64,
    /// Request frames admitted by the inbound ledger — a retained record
    /// exists (`Accepted`, or `CancelledBeforeArrival` for a pre-cancel
    /// tombstone hit). Admission is not execution: the request parks in
    /// the ledger for an operation dispatcher this seam does not have.
    pub admitted_requests: u64,
    /// Byte-identical request retransmissions recognized by the ledger
    /// (`DuplicateIdentical` — never re-admitted; a retained response is
    /// replayed on TX when one exists).
    pub duplicate_requests: u64,
    /// Host → guest request frames emitted by
    /// [`send_request`](GuestChannel::send_request): a retained
    /// outbound record exists and its complete frame reached TX —
    /// the record is `Pending`, awaiting the peer's response.
    pub sent_requests: u64,
    /// `send_request` calls that queued no complete frame — refused
    /// `Inactive` before the binding exists or after teardown, refused
    /// by the outbound tracker's own verdicts (`WrongDirection`,
    /// `FeatureNotNegotiated`, `InvalidPayload`, `InvalidDeadline`,
    /// `ResourceExhausted`, …), or truncated by the TX queue and
    /// terminalized `NotSent`.
    pub send_refused: u64,
    /// Response frames accepted by the outbound tracker on a live
    /// record (`ResponseDisposition::Accepted` — first valid response,
    /// record completed). Records exist once
    /// [`send_request`](GuestChannel::send_request) emits; with no
    /// retained record a well-formed response is `OrphanResponse`.
    pub admitted_responses: u64,
    /// Byte-identical response replays for terminal outbound records —
    /// the tracker's `DuplicateIdentical` disposition (idempotent,
    /// never a re-completion).
    pub duplicate_responses: u64,
    /// First responses observed after a local terminal-unknown outcome
    /// (`OutcomeUnknown`, `TimedOutBeforeKnownDelivery`,
    /// `TransportLost`) — the tracker's `LateResponse`: recorded on
    /// the record, never reopening it.
    pub late_responses: u64,
    /// Telemetry events admitted by the monitor with new content.
    pub admitted_events: u64,
    /// Telemetry events older than the retained sequence floor — the
    /// monitor's `Stale` disposition.
    pub stale_events: u64,
    /// Byte-identical telemetry retransmissions — `DuplicateIdentical`.
    pub duplicate_events: u64,
    /// Inbound frames refused by the admission layer: every
    /// ledger/tracker/monitor verdict (`RequestConflict`,
    /// `OrphanResponse`, `FeatureNotNegotiated`, `WrongDirection`,
    /// `InvalidEpoch`, `InvalidHeader`, `InvalidPayload`, telemetry
    /// sequencing and header errors), plus every classified frame
    /// arriving while no operational binding exists (`Inactive`).
    pub admission_refused: u64,
    /// The most recent admission refusal — the *reason* a frame was not
    /// admitted or a `send_request` did not emit, retained the way
    /// `last_negotiation_error` retains seam rejections. `None` until
    /// the first refusal.
    pub last_admission_error: Option<AdmissionError>,
    /// Ledger-produced response frames queued on TX (cancel results and
    /// retained-response replays — the only registry answers this seam
    /// emits; refusals themselves stay silent).
    pub admission_responses_sent: u64,
    /// A channel-produced frame (ledger answer or `send_request`
    /// request) could not be serialized or had no selected version —
    /// unreachable for bounded kinds on a bound session; counted,
    /// never silently dropped.
    pub admission_emit_errors: u64,
    /// `EXEC_COMMAND` requests answered `INVALID_STATE` on the wire.
    pub refusal_frames_sent: u64,
    /// Unadmitted extension frames refused adapter-side (no response
    /// shape exists for them, or the refusal frame did not fit).
    pub refused_silent: u64,
    /// Extension frames admitted and stub-dispatched (`EXEC_COMMAND` →
    /// ENOSYS result queued on TX).
    pub exec_dispatched: u64,
    /// Admitted exec frames of non-command shape (`Result`/`Output`) —
    /// observed, not dispatched.
    pub exec_observed: u64,
    /// Malformed exec frames (flag/payload violations after admission).
    pub exec_errors: u64,
    /// `FILE_PUSH` chunk requests admitted for dispatch — parked for the
    /// deferred binding or answered by the ENOSYS stub.
    pub push_dispatched: u64,
    /// Malformed `FILE_PUSH` frames (flag/payload violations after
    /// admission).
    pub push_errors: u64,
<<<<<<< HEAD
    /// `FILE_PULL` window requests admitted for dispatch — parked for
    /// the deferred binding or answered by the ENOSYS stub (lane-05
    /// round-5).
    pub pull_dispatched: u64,
    /// Malformed `FILE_PULL` frames (flag/payload violations after
    /// admission).
    pub pull_errors: u64,
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
    /// Host → guest bytes queued for the transport.
    pub tx_queued: u64,
    /// Host → guest bytes popped by the transport.
    pub tx_popped: u64,
    /// Bytes dropped before delivery — TX queue overflow truncation or a
    /// transport FIFO reset ([`clear_tx`](GuestChannel::clear_tx)); a
    /// queued byte is never lost without count.
    pub tx_dropped: u64,
}

/// Why an inbound frame was refused by the admission layer — the
/// retained reason behind [`ChannelStats::admission_refused`]. Refusals
/// are silent on the wire; this is the audit record a transport owner or
/// serial log reports instead of a fabricated response.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdmissionError {
    /// No operational binding exists — pre-`Ready`, no common version
    /// across the HELLO offers, a non-supervisor local role (the
    /// guest-side `NEGOTIATE_VERSION` path is not wired at this seam),
    /// or after `fail()`. Fail-closed: nothing is admitted.
    Inactive,
    /// Request/response admission verdict from the request machines
    /// (`InboundRequestLedger` / `OutboundRequestTracker`).
    Request(RequestError),
    /// Event admission verdict from the telemetry monitor.
    Telemetry(TelemetryError),
}

/// Errors on the channel's send/arm surface. Inbound bytes never error
/// the channel — every failure mode is counted in [`ChannelStats`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChannelError {
    /// The negotiation seam rejected the operation.
    Negotiation(NegotiationError),
    /// Frame construction or serialization failed.
    Adapter(AdapterError),
    /// The admission layer refused the emit — `Inactive` while no
    /// operational binding exists (pre-`Ready`, unbindable session,
    /// post-`fail()`), or `Request(..)` carrying the outbound
    /// tracker's own verdict. The same reason is retained in
    /// [`ChannelStats::last_admission_error`].
    Admission(AdmissionError),
}

/// Bounded FIFO of host → guest bytes awaiting transport delivery.
struct TxQueue<const CAP: usize> {
    buf: [u8; CAP],
    head: usize,
    len: usize,
}

impl<const CAP: usize> TxQueue<CAP> {
    const fn new() -> Self {
        Self {
            buf: [0; CAP],
            head: 0,
            len: 0,
        }
    }

    const fn len(&self) -> usize {
        self.len
    }

    fn push(&mut self, byte: u8) -> bool {
        if self.len == CAP {
            return false;
        }
        let tail = (self.head + self.len) % CAP;
        self.buf[tail] = byte;
        self.len += 1;
        true
    }

    fn pop(&mut self) -> Option<u8> {
        if self.len == 0 {
            return None;
        }
        let byte = self.buf[self.head];
        self.head = (self.head + 1) % CAP;
        self.len -= 1;
        Some(byte)
    }

    /// Queues `bytes` in order; returns how many tail bytes did not fit.
    /// A partial enqueue is deliberate: the FIFO stays consistent, the
    /// count records the truncation, and a full-queue refusal never
    /// corrupts already-queued bytes.
    fn enqueue(&mut self, bytes: &[u8]) -> usize {
        let mut dropped = 0;
        for &byte in bytes {
            if self.push(byte) {
                // counted by caller via tx_queued
            } else {
                dropped += 1;
            }
        }
        dropped
    }
}

/// Telemetry-monitor thresholds on the channel's caller clock.
///
/// `now` reaches the monitor through the last `tick`/`arm` value, so the
/// liveness thresholds are bring-up placeholders on the caller's tick
/// domain: they move `LivenessState` only, never admission. The verdicts
/// this binding exists for — sequence floors, content conflicts, crash
/// terminality — are threshold-independent. Values are scaled to the SVM
/// binding's exit-count clock (~60 k tick HELLO window); the event
/// budget matches the `max_pending_requests` the HELLOs advertise.
const CHANNEL_TELEMETRY_CONFIG: TelemetryConfig = TelemetryConfig {
    first_heartbeat_after: 30_000,
    degraded_after: 45_000,
    unresponsive_after: 60_000,
    max_events_per_tick: 16,
};

// Compile-time proof the constant config passes the monitor's own
// validation — `TelemetryMonitor::new` below cannot fail on it.
const _: () = assert!(CHANNEL_TELEMETRY_CONFIG.validate().is_ok());

/// Synthetic correlation id for the locally-derived version selection.
/// [`Handshake::begin_negotiation`] and [`Handshake::confirm_negotiation`]
/// pair on it; nothing is ever put on the wire.
const VERSION_SELECT_ID: u64 = 1;

/// The admission seam bound above `Ready`: the GCP-2 [`Handshake`]
/// carried to `Operational` from the same bilateral HELLOs the
/// capability seam consumed, plus the machines that own the real
/// admission verdicts — [`InboundRequestLedger`] (requests),
/// [`OutboundRequestTracker`] (responses), and [`TelemetryMonitor`]
/// (events).
///
/// Binding is derived, not exchanged: the wire negotiation at this seam
/// is HELLO-only, and both HELLOs already carry the version offers and
/// feature words `select_version` consumes. A supervisor-local channel
/// therefore runs `begin_negotiation` + `confirm_negotiation` locally at
/// `Ready` — the exact computation a real `NEGOTIATE_VERSION` exchange
/// would commit — and starts all three machines on the resulting
/// operational binding. Anything that cannot produce the selection
/// (non-supervisor local role, disjoint version offers) leaves `bound`
/// false: admission refuses `Inactive`, fail-closed.
struct Admission {
    handshake: Handshake,
    inbound: InboundRequestLedger,
    outbound: OutboundRequestTracker,
    telemetry: TelemetryMonitor,
    /// `true` once the handshake is `Operational` and every machine has
    /// started its initial epoch on the same binding.
    bound: bool,
    /// Latest accepted logical tick — the `now` supplied to telemetry
    /// admission and liveness deadlines.
    last_tick: u64,
}

impl Admission {
    /// Creates an inactive admission layer. The handshake fails only on
    /// HELLO validation, which `Negotiation::new` already ran on the
    /// same payload — unreachable in a deterministic machine.
    fn new(local: HelloPayload) -> Result<Self, NegotiationError> {
        let handshake = match Handshake::new(local) {
            Ok(handshake) => handshake,
            Err(_) => return Err(NegotiationError::InvalidTransition),
        };
        // CHANNEL_TELEMETRY_CONFIG is const-proven valid above.
        let telemetry = match TelemetryMonitor::new(CHANNEL_TELEMETRY_CONFIG) {
            Ok(monitor) => monitor,
            Err(_) => return Err(NegotiationError::InvalidDeadline),
        };
        Ok(Self {
            handshake,
            inbound: InboundRequestLedger::new(),
            outbound: OutboundRequestTracker::new(),
            telemetry,
            bound: false,
            last_tick: 0,
        })
    }

    /// Mirrors `arm`'s local-HELLO send commit into the session machine:
    /// `Disconnected → TransportReady → LocalHelloReady`. Re-arms are
    /// legal re-reads of the same committed HELLO, matching the
    /// capability seam's retransmit semantics.
    fn local_hello_sent(&mut self) {
        if self.handshake.state() == HandshakeState::Disconnected {
            let _ = self.handshake.transport_ready();
        }
        let _ = self.handshake.local_hello_to_send();
    }

    /// Mirrors a peer HELLO the negotiation seam accepted: both machines
    /// validate the same HELLO identically, so acceptance carries over.
    fn peer_hello(&mut self, hello: HelloPayload) {
        let _ = self.handshake.receive_hello(hello);
    }

    /// Attempts the operational binding after the capability seam
    /// committed `Ready`. Any gap in the derivation leaves `bound`
    /// false — fail-closed, nothing is admitted.
    fn bind(&mut self) {
        if self.bound || self.handshake.state() != HandshakeState::HelloExchanged {
            return;
        }
        // `begin_negotiation` also enforces the supervisor-local role —
        // a guest-side channel's selection must arrive on the wire
        // instead (inbound `NEGOTIATE_VERSION` — not wired here).
        let Ok(selection) = self.handshake.begin_negotiation(VERSION_SELECT_ID) else {
            return;
        };
        if self
            .handshake
            .confirm_negotiation(VERSION_SELECT_ID, selection)
            .is_err()
        {
            return;
        }
        // Every epoch start re-validates the same operational binding;
        // if any disagrees the layer stays inactive.
        self.bound = self.inbound.start_initial_epoch(&self.handshake).is_ok()
            && self.outbound.start_initial_epoch(&self.handshake).is_ok()
            && self
                .telemetry
                .start_initial_epoch(&self.handshake, self.last_tick)
                .is_ok();
    }

    /// Transport loss: the session drops to `Reconnecting` (peer and
    /// selection cleared) and the machines terminalize in-flight
    /// records. Errors are states a machine never reached — e.g.
    /// disconnect before `Operational` — so they are absorbed.
    fn disconnect(&mut self, epoch: u64) {
        let _ = self.handshake.disconnect();
        let _ = self.inbound.on_disconnect(epoch);
        let _ = self.outbound.on_disconnect(epoch);
        let _ = self.telemetry.on_disconnect(epoch);
        self.bound = false;
    }

    /// Advances the monitor's liveness deadlines and the outbound
    /// tracker's response deadlines on the caller's clock — `tick`
    /// past a sent request's deadline is what moves it to its terminal
    /// verdict (`OutcomeUnknown` &c). The only failure mode of either
    /// machine is a tick regression, which `tick` already refused
    /// before this runs.
    fn pump(&mut self, now: u64) {
        if self.bound {
            let _ = self.telemetry.advance(now);
            let _ = self.outbound.expire(now);
        }
    }

    /// Queues a ledger-produced response on TX (a cancel result or a
    /// retained-response replay for a duplicate). This is the only place
    /// the registry side fabricates *answer* bytes: refusals stay
    /// silent. (The emit side's request frames come from
    /// [`send_request`](Self::send_request), not the ledger.)
    fn emit_response<const CAP: usize>(
        &self,
        tx: &mut TxQueue<CAP>,
        epoch: u64,
        response: &InboundResponse,
        stats: &mut ChannelStats,
    ) {
        let Some(version) = self.handshake.selected_version() else {
            // `bound` implies `Operational`, which implies a selection —
            // unreachable; counted, never silently dropped.
            stats.admission_emit_errors += 1;
            return;
        };
        let mut out = [0u8; 256];
        match encode_response_frame(response, epoch, version, &mut out) {
            Ok(len) => {
                enqueue_tx(tx, &out[..len], stats);
                stats.admission_responses_sent += 1;
            }
            Err(_) => stats.admission_emit_errors += 1,
        }
    }

    /// Routes a ratified request frame through the inbound ledger.
    fn admit_request<const CAP: usize>(
        &mut self,
        tx: &mut TxQueue<CAP>,
        epoch: u64,
        meta: RequestMeta,
        payload: &[u8],
        stats: &mut ChannelStats,
    ) {
        if !self.bound {
            stats.admission_refused += 1;
            stats.last_admission_error = Some(AdmissionError::Inactive);
            return;
        }
        match self.inbound.admit_request(&self.handshake, meta, payload) {
            Ok((RequestDisposition::DuplicateIdentical, response)) => {
                stats.duplicate_requests += 1;
                if let Some(response) = response {
                    self.emit_response(tx, epoch, &response, stats);
                }
            }
            Ok((_, response)) => {
                stats.admitted_requests += 1;
                if let Some(response) = response {
                    self.emit_response(tx, epoch, &response, stats);
                }
            }
            Err(error) => {
                stats.admission_refused += 1;
                stats.last_admission_error = Some(AdmissionError::Request(error));
            }
        }
    }

    /// Routes a ratified response frame through the outbound tracker.
    fn apply_response(&mut self, meta: RequestMeta, payload: &[u8], stats: &mut ChannelStats) {
        if !self.bound {
            stats.admission_refused += 1;
            stats.last_admission_error = Some(AdmissionError::Inactive);
            return;
        }
        match self.outbound.apply_response(&self.handshake, meta, payload) {
            Ok(ResponseDisposition::Accepted) => stats.admitted_responses += 1,
            Ok(ResponseDisposition::DuplicateIdentical) => stats.duplicate_responses += 1,
            Ok(ResponseDisposition::LateResponse) => stats.late_responses += 1,
            Err(error) => {
                stats.admission_refused += 1;
                stats.last_admission_error = Some(AdmissionError::Request(error));
            }
        }
    }

    /// Emits a host → guest request: prepares the retained outbound
    /// record on the operational binding (the tracker's own direction/
    /// feature/kind/schema checks), serializes it with the production
    /// request encoder at the selected version, queues the frame on
    /// TX, and drives the record `Prepared → SendAttempted →
    /// SendAccepted → Pending` — the state a correlated response
    /// needs to admit. Returns the allocated request id. Fail-closed:
    /// `Inactive` while unbound, the tracker's own verdict otherwise.
    /// A send that cannot put a complete frame on TX terminalizes its
    /// record `NotSent` — a fragment on the wire must never leave a
    /// live record a response could correlate to.
    fn send_request<const CAP: usize>(
        &mut self,
        tx: &mut TxQueue<CAP>,
        kind: MessageType,
        payload: &[u8],
        deadline: u64,
        stats: &mut ChannelStats,
    ) -> Result<u64, AdmissionError> {
        if !self.bound {
            stats.send_refused += 1;
            stats.last_admission_error = Some(AdmissionError::Inactive);
            return Err(AdmissionError::Inactive);
        }
        // The tracker's deadline sanity compares against its own last
        // tick; `expire` is the machine's clock feed — sync it to the
        // latest accepted channel tick so a send with an elapsed
        // deadline is refused `InvalidDeadline` now rather than
        // expiring silently on the next pump.
        let _ = self.outbound.expire(self.last_tick);
        let record = match self
            .outbound
            .prepare_request(&self.handshake, kind, payload, deadline)
        {
            Ok(record) => record,
            Err(error) => {
                stats.send_refused += 1;
                stats.last_admission_error = Some(AdmissionError::Request(error));
                return Err(AdmissionError::Request(error));
            }
        };
        let Some(version) = self.handshake.selected_version() else {
            // `bound` implies `Operational`, which implies a selection —
            // unreachable; counted, never silently dropped.
            stats.admission_emit_errors += 1;
            stats.send_refused += 1;
            let _ = self.outbound.mark_not_sent(record.id);
            return Err(AdmissionError::Request(RequestError::InvalidState));
        };
        let mut out = [0u8; 256];
        let len = match encode_request(&record, version, &mut out) {
            Ok(len) => len,
            Err(_) => {
                stats.admission_emit_errors += 1;
                stats.send_refused += 1;
                let _ = self.outbound.mark_not_sent(record.id);
                return Err(AdmissionError::Request(RequestError::InvalidState));
            }
        };
        let dropped = tx.enqueue(&out[..len]);
        stats.tx_queued += (len - dropped) as u64;
        stats.tx_dropped += dropped as u64;
        if dropped != 0 {
            // A truncated frame is wire garbage the peer resyncs past:
            // the request can never be claimed sent. Terminalize
            // `NotSent` so no response correlates to a fragment, and
            // surface the transport failure as the send verdict.
            let _ = self.outbound.mark_not_sent(record.id);
            stats.send_refused += 1;
            stats.last_admission_error = Some(AdmissionError::Request(RequestError::TransportLost));
            return Err(AdmissionError::Request(RequestError::TransportLost));
        }
        // A complete enqueue is the adapter send contract at this
        // seam: attempted, accepted into the transport queue, now
        // awaiting the peer's response. These transitions cannot fail
        // for a record just prepared and driven in order.
        let _ = self.outbound.mark_send_attempted(record.id);
        let _ = self.outbound.mark_send_accepted(record.id);
        let _ = self.outbound.mark_pending(record.id);
        stats.sent_requests += 1;
        Ok(record.id)
    }

    /// Routes a ratified event frame through the telemetry monitor.
    /// `Hello` can never reach here — the negotiation seam claims it.
    fn admit_event(&mut self, meta: RequestMeta, payload: &[u8], stats: &mut ChannelStats) {
        if !self.bound {
            stats.admission_refused += 1;
            stats.last_admission_error = Some(AdmissionError::Inactive);
            return;
        }
        let telemetry_meta = TelemetryMeta {
            message_type: meta.message_type,
            flags: meta.flags,
            request_id: meta.request_id,
            epoch: meta.epoch,
            service_id: meta.service_id,
            status: meta.status,
            version: meta.version,
        };
        let now = self.last_tick;
        let result = match meta.message_type {
            MessageType::Heartbeat => HeartbeatPayload::decode(payload)
                .map_err(TelemetryError::InvalidPayload)
                .and_then(|report| {
                    self.telemetry
                        .accept_heartbeat(&self.handshake, telemetry_meta, report, now)
                }),
            MessageType::ReportHealth => HealthPayload::decode(payload)
                .map_err(TelemetryError::InvalidPayload)
                .and_then(|report| {
                    self.telemetry
                        .accept_health(&self.handshake, telemetry_meta, report, now)
                }),
            MessageType::ReportCrash => CrashReport::decode(payload)
                .map_err(TelemetryError::InvalidPayload)
                .and_then(|report| {
                    self.telemetry
                        .accept_crash(&self.handshake, telemetry_meta, report, now)
                }),
            _ => Err(TelemetryError::InvalidHeader),
        };
        match result {
            Ok(TelemetryDisposition::Accepted) => stats.admitted_events += 1,
            Ok(TelemetryDisposition::DuplicateIdentical) => stats.duplicate_events += 1,
            Ok(TelemetryDisposition::Stale) => stats.stale_events += 1,
            Err(error) => {
                stats.admission_refused += 1;
                stats.last_admission_error = Some(AdmissionError::Telemetry(error));
            }
        }
    }
}

/// Transport-bound GCP session: one resyncing decoder, one negotiation
/// machine, one TX queue, and the admission layer the `Ready` commit
/// binds. This is the feed point a hypervisor exit handler (or a
/// userland bridge pump) calls; it owns no OS or device types itself.
pub struct GuestChannel<const RX_CAP: usize = CHANNEL_RX_CAPACITY, const TX_CAP: usize = CHANNEL_TX_CAPACITY> {
    decoder: StreamDecoder<RX_CAP>,
    negotiation: Negotiation,
    admission: Admission,
    tx: TxQueue<TX_CAP>,
    /// Session epoch sourced from the local HELLO; stamped on every
    /// outbound frame this channel emits.
    epoch: u64,
    stats: ChannelStats,
    /// Lane-05 round-2: when the transport binding opts in
    /// (`set_exec_deferred`), admitted `EXEC_COMMAND` requests are
    /// parked in `pending_exec` instead of answered by the ENOSYS
    /// stub — the binding fulfills them asynchronously through
    /// [`respond_exec_result`](Self::respond_exec_result).
    #[cfg(feature = "gcp-exec")]
    exec_deferred: bool,
    /// The one in-flight deferred command (single-slot concurrency
    /// bound — a second command while parked is refused `EAGAIN`).
    #[cfg(feature = "gcp-exec")]
    pending_exec: Option<DeferredExec>,
    /// Lane-05 round-4: same deferred-fulfillment switch for
    /// `FILE_PUSH` chunks. Off: an admitted chunk is answered by the
    /// `DENIED`/`ENOSYS` stub. On (`set_push_deferred`): chunks park in
    /// `pending_push` for the transport binding to forward to the
    /// agent's staging ring.
    #[cfg(feature = "gcp-exec")]
    push_deferred: bool,
    /// The one parked `FILE_PUSH` chunk awaiting binding fulfillment
    /// (single-slot bound — a second chunk while parked is refused
    /// `DENIED`/`EAGAIN`).
    #[cfg(feature = "gcp-exec")]
    pending_push: Option<DeferredPush>,
<<<<<<< HEAD
    /// Lane-05 round-5: same deferred-fulfillment switch for
    /// `FILE_PULL` window requests. Off: an admitted request is answered
    /// by the `DENIED`/`ENOSYS` stub. On (`set_pull_deferred`): requests
    /// park in `pending_pull` for the transport binding — a `BEGIN` goes
    /// to the agent's pull ring to stage the file; later windows are
    /// served straight from the shared pull-stage page.
    #[cfg(feature = "gcp-exec")]
    pull_deferred: bool,
    /// The one parked `FILE_PULL` request awaiting binding fulfillment
    /// (single-slot bound — a second request while parked is refused
    /// `DENIED`/`EAGAIN`).
    #[cfg(feature = "gcp-exec")]
    pending_pull: Option<DeferredPull>,
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
}

impl<const RX_CAP: usize, const TX_CAP: usize> core::fmt::Debug
    for GuestChannel<RX_CAP, TX_CAP>
{
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        // The decoder buffer is transport bytes, not state worth printing;
        // identity is the machine state plus counters.
        f.debug_struct("GuestChannel")
            .field("state", &self.negotiation.state())
            .field("handshake", &self.admission.handshake.state())
            .field("bound", &self.admission.bound)
            .field("negotiated", &self.negotiation.negotiated_features())
            .field("tx_pending", &self.tx.len())
            .field("stats", &self.stats)
            .finish()
    }
}

impl<const RX_CAP: usize, const TX_CAP: usize> GuestChannel<RX_CAP, TX_CAP> {
    /// Binds a channel to a local HELLO and its peer-response window.
    /// The local offer is masked to the negotiable table inside
    /// [`Negotiation::new`]; `timeout` bounds the wait for the peer HELLO
    /// in the caller's logical ticks.
    pub fn new(local: HelloPayload, timeout: u64) -> Result<Self, NegotiationError> {
        let negotiation = Negotiation::new(local, timeout)?;
        Ok(Self {
            decoder: StreamDecoder::new(),
            negotiation,
            admission: Admission::new(local)?,
            tx: TxQueue::new(),
            epoch: local.epoch,
            stats: ChannelStats::default(),
            #[cfg(feature = "gcp-exec")]
            exec_deferred: false,
            #[cfg(feature = "gcp-exec")]
            pending_exec: None,
            #[cfg(feature = "gcp-exec")]
            push_deferred: false,
            #[cfg(feature = "gcp-exec")]
            pending_push: None,
<<<<<<< HEAD
            #[cfg(feature = "gcp-exec")]
            pull_deferred: false,
            #[cfg(feature = "gcp-exec")]
            pending_pull: None,
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
        })
    }

    /// The negotiation machine (read-only view for gating and logging).
    pub const fn negotiation(&self) -> &Negotiation {
        &self.negotiation
    }

    /// Whether the admission layer is bound: the session is `Ready` and
    /// the carried GCP-2 handshake reached `Operational` with all three
    /// machines started. When `false`, every classified frame is refused
    /// `Inactive` — fail-closed, the classify counters still audit it.
    pub const fn admission_bound(&self) -> bool {
        self.admission.bound
    }

    /// The GCP-2 session machine the admission layer is keyed on
    /// (read-only audit view).
    pub const fn handshake(&self) -> &Handshake {
        &self.admission.handshake
    }

    /// The inbound request ledger (read-only audit view).
    pub const fn inbound(&self) -> &InboundRequestLedger {
        &self.admission.inbound
    }

    /// The outbound request tracker (read-only audit view).
    pub const fn outbound(&self) -> &OutboundRequestTracker {
        &self.admission.outbound
    }

    /// The telemetry monitor (read-only audit view).
    pub const fn telemetry(&self) -> &TelemetryMonitor {
        &self.admission.telemetry
    }

    /// Cumulative channel accounting.
    pub const fn stats(&self) -> ChannelStats {
        self.stats
    }

    /// Cumulative stream-decoder accounting (resyncs, drops, oversized).
    pub const fn stream_stats(&self) -> StreamStats {
        self.decoder.stats()
    }

    /// Host → guest bytes still waiting for the transport to pop.
    pub const fn tx_pending(&self) -> usize {
        self.tx.len()
    }

    /// Pops the next host → guest byte for the transport — the UART `RBR`
    /// read or a virtio-console TX-queue pull. Returns `None` when the
    /// queue is empty (the transport then reports its no-data state:
    /// `LSR.DR` clear for the 16550 model).
    pub fn pop_tx(&mut self) -> Option<u8> {
        let byte = self.tx.pop();
        if byte.is_some() {
            self.stats.tx_popped += 1;
        }
        byte
    }

    /// Commits the local HELLO and queues its wire frame — `Init` →
    /// `HelloSent`, the peer deadline fixed at `now + timeout`. The
    /// transport drains the queued frame whenever the guest next reads.
    /// Calling again while `HelloSent` re-queues the identical frame —
    /// legal retransmission, deadline unmoved. Returns the frame length
    /// queued. Past `HelloSent` (or on `Failed`) this is an error: the
    /// seam is driven by inbound bytes from then on.
    pub fn arm(&mut self, now: u64) -> Result<usize, ChannelError> {
        let mut out = [0u8; 256];
        let len = negotiation_send_hello(&mut self.negotiation, now, &mut out)
            .map_err(ChannelError::Adapter)?;
        // The GCP-2 machine sees the same send commit — its
        // `LocalHelloReady` is what lets a later peer HELLO reach
        // `HelloExchanged`, the state `bind` requires.
        self.admission.local_hello_sent();
        self.admission.last_tick = now;
        let dropped = self.tx.enqueue(&out[..len]);
        self.stats.tx_queued += (len - dropped) as u64;
        self.stats.tx_dropped += dropped as u64;
        Ok(len)
    }

    /// Queues a host → guest request frame on TX and registers its
    /// outbound record — the emit half the admission seam was missing.
    ///
    /// `kind` must be a request kind the local role may originate (for
    /// a supervisor-local channel: `ShutdownGuest`, `StartComponent`,
    /// `StopComponent`, `GrantResource`, `RevokeResource`,
    /// `CancelRequest`; the registry pair is guest-originated and is
    /// refused `WrongDirection` here); `payload` is the kind's
    /// schema-encoded body, decoded and validated by the tracker before
    /// a record is retained; `deadline` bounds the response window on
    /// the same logical clock `tick` consumes — `tick` at or past it
    /// expires the record to its terminal verdict.
    ///
    /// On success the returned request id is what a peer response must
    /// carry to admit: the record is `Pending`, a first valid response
    /// is `Accepted` (`admitted_responses`), a byte-identical replay
    /// `DuplicateIdentical`, and a post-deadline answer `LateResponse`;
    /// any id this channel never sent stays `OrphanResponse`. The
    /// queued frame is emitted by the production request encoder at
    /// the session's selected version.
    ///
    /// Fail-closed: refused `ChannelError::Admission(Inactive)` before
    /// the admission layer binds (pre-`Ready`, an unbindable session,
    /// post-`fail()`) — nothing is queued or retained. A send the TX
    /// queue cannot hold completely is truncated, terminalized
    /// `NotSent`, and refused `TransportLost`.
    pub fn send_request(
        &mut self,
        kind: MessageType,
        payload: &[u8],
        deadline: u64,
    ) -> Result<u64, ChannelError> {
        self.admission
            .send_request(&mut self.tx, kind, payload, deadline, &mut self.stats)
            .map_err(ChannelError::Admission)
    }

    /// Feeds guest → host transport bytes: decode, negotiate, classify,
    /// dispatch-or-refuse. Console text and protocol bytes may interleave;
    /// the decoder resynchronizes and counts the noise. Never fails —
    /// every outcome is visible in [`stats`](Self::stats) and
    /// [`stream_stats`](Self::stream_stats).
    pub fn feed_rx(&mut self, bytes: &[u8]) {
        self.decoder.push(bytes);
        self.stats.rx_bytes += bytes.len() as u64;
        loop {
            match self.decoder.poll() {
                StreamPoll::NeedMore => break,
                StreamPoll::Rejected(_) => {
                    self.stats.stream_rejected += 1;
                }
                StreamPoll::Ready => {
                    {
                        // `frame` borrows only `self.decoder`; every
                        // consumer below touches disjoint fields.
                        let frame = match self.decoder.frame() {
                            Some(frame) => frame,
                            None => break,
                        };
                        self.stats.frames += 1;
                        match negotiation_receive_frame(&mut self.negotiation, &frame) {
                            Ok(true) => {
                                self.stats.hello_accepted += 1;
                                // The accepted peer HELLO drives the
                                // carried GCP-2 machine too — identical
                                // validation, so acceptance is guaranteed.
                                if let Ok(hello) = HelloPayload::decode(frame.payload) {
                                    self.admission.peer_hello(hello);
                                }
                                if self.negotiation.state()
                                    == NegotiationState::CapsExchanged
                                {
                                    match self.negotiation.commit() {
                                        Ok(_) => {
                                            self.stats.ready_commits += 1;
                                            // `Ready` commits the
                                            // capability bits; `bind`
                                            // derives the operational
                                            // session the admission
                                            // layer keys on.
                                            self.admission.bind();
                                        }
                                        Err(error) => {
                                            self.stats.negotiation_errors += 1;
                                            self.stats.last_negotiation_error =
                                                Some(AdapterError::Negotiation(error));
                                        }
                                    }
                                }
                            }
                            Ok(false) => Self::route_frame(
                                &mut self.tx,
                                &mut self.negotiation,
                                &mut self.admission,
                                self.epoch,
                                &mut self.stats,
                                #[cfg(feature = "gcp-exec")]
                                self.exec_deferred,
                                #[cfg(feature = "gcp-exec")]
                                &mut self.pending_exec,
                                #[cfg(feature = "gcp-exec")]
                                self.push_deferred,
                                #[cfg(feature = "gcp-exec")]
                                &mut self.pending_push,
<<<<<<< HEAD
                                #[cfg(feature = "gcp-exec")]
                                self.pull_deferred,
                                #[cfg(feature = "gcp-exec")]
                                &mut self.pending_pull,
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
                                &frame,
                            ),
                            Err(error) => {
                                self.stats.negotiation_errors += 1;
                                self.stats.last_negotiation_error = Some(error);
                            }
                        }
                        // A negotiation that failed on semantics —
                        // conflicting HELLO, stale/future epoch, a bad
                        // commit — must tear the binding down exactly
                        // like `fail()` does: otherwise `bound` would
                        // keep admitting frames on a dead session.
                        self.drop_admission_if_failed();
                    }
                    self.decoder.consume();
                }
            }
        }
    }

    /// Pumps the negotiation deadline on the caller's logical clock.
    /// Terminal states ignore ticks; the error (timeout) is counted, not
    /// returned — a `Failed` machine is observable via
    /// [`negotiation`](Self::negotiation) and never admits again. An
    /// accepted tick also feeds the telemetry monitor's liveness
    /// deadlines and becomes the `now` seen by event admission.
    pub fn tick(&mut self, now: u64) {
        match self.negotiation.tick(now) {
            Ok(()) => {
                self.admission.last_tick = now;
                self.admission.pump(now);
            }
            Err(error) => {
                self.stats.negotiation_errors += 1;
                self.stats.last_negotiation_error = Some(AdapterError::Negotiation(error));
                // Deadline timeout (or any other terminal transition)
                // drops the admission binding too — same teardown as
                // `fail()`.
                self.drop_admission_if_failed();
            }
        }
    }

    /// Mirrors a terminal `Failed` negotiation into the admission
    /// layer: the session drops to `Reconnecting` and in-flight
    /// records terminalize exactly as [`fail`](Self::fail) does — a
    /// channel that died on negotiation semantics (conflicting HELLO,
    /// epoch contradiction, timeout) must not keep admitting frames.
    /// No-op unless a binding was ever established.
    fn drop_admission_if_failed(&mut self) {
        if self.negotiation.state() == NegotiationState::Failed && self.admission.bound {
            self.admission.disconnect(self.epoch);
        }
    }

    /// Terminal veto — transport loss or teardown. The negotiated set
    /// does not outlive its transport; extension frames are refused from
    /// this point on, and the admission layer disconnects: the session
    /// drops to `Reconnecting`, in-flight records terminalize, and every
    /// later frame is refused `Inactive`.
    pub fn fail(&mut self) {
        self.negotiation.fail();
        self.admission.disconnect(self.epoch);
    }

    /// Drops every queued host → guest byte — the transport's FIFO-reset
    /// semantics (a 16550 `FCR` receiver-reset write discards RX data the
    /// guest never consumed). Discards are counted in `tx_dropped`.
    pub fn clear_tx(&mut self) {
        self.stats.tx_dropped += self.tx.len() as u64;
        self.tx.head = 0;
        self.tx.len = 0;
    }

    /// Lane-05 round-2: switches `EXEC_COMMAND` dispatch from the
    /// synchronous ENOSYS stub to deferred fulfillment. With deferral
    /// on, every admitted command is parked in [`pending_exec`] for the
    /// transport binding to consume via [`take_pending_exec`] and answer
    /// later via [`respond_exec_result`]. Sessions that never enable it
    /// keep the stub bit-for-bit — default off.
    ///
    /// [`pending_exec`]: Self::take_pending_exec
    #[cfg(feature = "gcp-exec")]
    pub fn set_exec_deferred(&mut self, on: bool) {
        self.exec_deferred = on;
        if !on {
            self.pending_exec = None;
        }
    }

    /// Whether an exec fulfillment is still outstanding — the binding
    /// uses this to bound its agent-side wait.
    #[cfg(feature = "gcp-exec")]
    pub fn exec_pending(&self) -> bool {
        self.pending_exec.is_some()
    }

    /// Takes the parked `EXEC_COMMAND` for asynchronous fulfillment.
    /// The channel stays response-quiet until the binding answers the
    /// returned `request_id` with [`respond_exec_result`].
    #[cfg(feature = "gcp-exec")]
    pub fn take_pending_exec(&mut self) -> Option<DeferredExec> {
        self.pending_exec.take()
    }

    /// Writes the terminal `ExecResult` frame for a parked command:
    /// `EXTENSION|RESPONSE|ACK`, echoed `request_id`, `OK` status with
    /// the 32-byte result payload — same on-wire shape the stub emitted,
    /// but the fields are the agent's real outcome. `Err` means the
    /// result failed schema validation or the frame would not encode —
    /// the caller counts it as a dispatch error.
    #[cfg(feature = "gcp-exec")]
    pub fn respond_exec_result(
        &mut self,
        request_id: u64,
        result: &ExecResultPayload,
    ) -> Result<usize, ExecAdapterError> {
        let mut out = [0u8; 256];
        let len = encode_exec_result_frame(
            result,
            request_id,
            self.epoch,
            Version::CURRENT,
            &mut out,
        )?;
        enqueue_tx(&mut self.tx, &out[..len], &mut self.stats);
        Ok(len)
    }

    /// Lane-05 round-4: switches `FILE_PUSH` dispatch from the
    /// synchronous `DENIED`/`ENOSYS` stub to deferred fulfillment. With
    /// deferral on, every admitted chunk is parked in `pending_push`
    /// for the transport binding to consume via [`take_pending_push`]
    /// and answer later via [`respond_push_result`]. Default off —
    /// sessions that never enable it keep the stub bit-for-bit.
    ///
    /// [`pending_push`]: Self::take_pending_push
    #[cfg(feature = "gcp-exec")]
    pub fn set_push_deferred(&mut self, on: bool) {
        self.push_deferred = on;
        if !on {
            self.pending_push = None;
        }
    }

    /// Whether a push fulfillment is still outstanding — the binding
    /// uses this to bound its agent-side wait.
    #[cfg(feature = "gcp-exec")]
    pub fn push_pending(&self) -> bool {
        self.pending_push.is_some()
    }

    /// Takes the parked `FILE_PUSH` chunk for asynchronous fulfillment.
    /// The channel stays response-quiet until the binding answers the
    /// returned `request_id` with [`respond_push_result`].
    #[cfg(feature = "gcp-exec")]
    pub fn take_pending_push(&mut self) -> Option<DeferredPush> {
        self.pending_push.take()
    }

    /// Writes the `FilePushResult` frame for a parked chunk:
    /// `EXTENSION|RESPONSE|ACK`, echoed `request_id`, `OK` status with
    /// the 24-byte result payload — same on-wire shape the stub emits,
    /// but the fields are the agent's real outcome (staged count, commit
    /// verdict, typed errno). `Err` means the result failed schema
    /// validation or the frame would not encode.
    #[cfg(feature = "gcp-exec")]
    pub fn respond_push_result(
        &mut self,
        request_id: u64,
        result: &FilePushResult,
    ) -> Result<usize, ExecAdapterError> {
        let mut out = [0u8; 256];
        let len = encode_file_push_result_frame(
            result,
            request_id,
            self.epoch,
            Version::CURRENT,
            &mut out,
        )?;
        enqueue_tx(&mut self.tx, &out[..len], &mut self.stats);
        Ok(len)
    }

<<<<<<< HEAD
    /// Lane-05 round-5: switches `FILE_PULL` dispatch from the
    /// synchronous `DENIED`/`ENOSYS` stub to deferred fulfillment. With
    /// deferral on, every admitted window request is parked in
    /// [`pending_pull`](Self::take_pending_pull) for the transport
    /// binding to consume via [`take_pending_pull`] and answer later via
    /// [`respond_pull_result`]. Default off — sessions that never enable
    /// it keep the stub bit-for-bit.
    #[cfg(feature = "gcp-exec")]
    pub fn set_pull_deferred(&mut self, on: bool) {
        self.pull_deferred = on;
        if !on {
            self.pending_pull = None;
        }
    }

    /// Whether a pull fulfillment is still outstanding — the binding
    /// uses this to bound its agent-side wait.
    #[cfg(feature = "gcp-exec")]
    pub fn pull_pending(&self) -> bool {
        self.pending_pull.is_some()
    }

    /// Takes the parked `FILE_PULL` request for asynchronous
    /// fulfillment. The channel stays response-quiet until the binding
    /// answers the returned `request_id` with [`respond_pull_result`].
    #[cfg(feature = "gcp-exec")]
    pub fn take_pending_pull(&mut self) -> Option<DeferredPull> {
        self.pending_pull.take()
    }

    /// Writes the `FilePullResp` frame for a parked request:
    /// `EXTENSION|RESPONSE|ACK`, echoed `request_id`, `OK` header status
    /// with the 40-byte prefix + chunk payload — the chunk-bearing
    /// direction of the pull stream. `Err` means the spec failed schema
    /// validation (status/errno/offset interlocks, checksum field
    /// coherence) or the frame would not encode.
    #[cfg(feature = "gcp-exec")]
    pub fn respond_pull_result(
        &mut self,
        request_id: u64,
        spec: &FilePullRespSpec<'_>,
    ) -> Result<usize, ExecAdapterError> {
        let mut out = [0u8; 2048];
        let len = encode_file_pull_response_frame(
            spec,
            request_id,
            self.epoch,
            Version::CURRENT,
            &mut out,
        )?;
        enqueue_tx(&mut self.tx, &out[..len], &mut self.stats);
        Ok(len)
    }

=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
    /// Routes one non-HELLO frame: extension dispatch under `gcp-exec`
    /// (gated on the committed negotiated bit, refusals per the documented
    /// policy), else ratified classification — counted for audit, then
    /// routed through the admission layer (`Admission`) which owns every
    /// admit/refuse verdict.
    fn route_frame(
        tx: &mut TxQueue<TX_CAP>,
        negotiation: &mut Negotiation,
        admission: &mut Admission,
        epoch: u64,
        stats: &mut ChannelStats,
        #[cfg(feature = "gcp-exec")] exec_deferred: bool,
        #[cfg(feature = "gcp-exec")] pending_exec: &mut Option<DeferredExec>,
        #[cfg(feature = "gcp-exec")] push_deferred: bool,
        #[cfg(feature = "gcp-exec")] pending_push: &mut Option<DeferredPush>,
<<<<<<< HEAD
        #[cfg(feature = "gcp-exec")] pull_deferred: bool,
        #[cfg(feature = "gcp-exec")] pending_pull: &mut Option<DeferredPull>,
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
        frame: &Frame<'_>,
    ) {
        #[cfg(not(feature = "gcp-exec"))]
        let _ = negotiation;
        #[cfg(feature = "gcp-exec")]
        {
            match classify_exec(frame, negotiation) {
                Ok(Some(ExecInbound::Command {
                    request_id,
                    command,
                    ..
                })) => {
                    if exec_deferred {
                        // Lane-05 round-2 real exec path: park the
                        // command for the transport binding instead of
                        // answering the ENOSYS stub. One outstanding
                        // exec per session — a second while parked is
                        // refused EAGAIN, honest and bounded.
                        if pending_exec.is_some() {
                            let result = ExecResultPayload::launch_denied(
                                command.exec_token,
                                ERRNO_EAGAIN,
                            );
                            let mut out = [0u8; 256];
                            match encode_exec_result_frame(
                                &result,
                                request_id,
                                epoch,
                                Version::CURRENT,
                                &mut out,
                            ) {
                                Ok(len) => {
                                    enqueue_tx(tx, &out[..len], stats);
                                    stats.exec_dispatched += 1;
                                }
                                Err(_) => stats.exec_errors += 1,
                            }
                            return;
                        }
                        let mut argv0 = [0u8; DEFERRED_ARGV0_MAX];
                        let mut argv0_len = 0usize;
                        let mut args = [0u8; GCP_EXEC_ARGS_MAX];
                        let mut args_len = 0usize;
                        let mut argv = command.args();
                        if let Some(arg0) = argv.next() {
                            argv0_len = arg0.len().min(DEFERRED_ARGV0_MAX);
                            argv0[..argv0_len].copy_from_slice(&arg0[..argv0_len]);
                        }
                        // Lane-05 round-3: re-join argv[1..] with single
                        // spaces into the opaque run-tail the child
                        // receives through the loader's argv page. The
                        // bound is fail-closed — a tail that cannot fit
                        // the mailbox staging span is refused
                        // LaunchDenied/E2BIG, never silently truncated.
                        let mut args_oversize = false;
                        for arg in argv {
                            let sep = usize::from(args_len > 0);
                            if args_len + sep + arg.len() > GCP_EXEC_ARGS_MAX {
                                args_oversize = true;
                                break;
                            }
                            if sep == 1 {
                                args[args_len] = b' ';
                                args_len += 1;
                            }
                            args[args_len..args_len + arg.len()].copy_from_slice(arg);
                            args_len += arg.len();
                        }
                        if args_oversize {
                            let result = ExecResultPayload::launch_denied(
                                command.exec_token,
                                ERRNO_E2BIG,
                            );
                            let mut out = [0u8; 256];
                            match encode_exec_result_frame(
                                &result,
                                request_id,
                                epoch,
                                Version::CURRENT,
                                &mut out,
                            ) {
                                Ok(len) => {
                                    enqueue_tx(tx, &out[..len], stats);
                                    stats.exec_dispatched += 1;
                                }
                                Err(_) => stats.exec_errors += 1,
                            }
                            return;
                        }
                        *pending_exec = Some(DeferredExec {
                            request_id,
                            exec_token: command.exec_token,
                            timeout_ms: command.timeout_ms,
                            argv0_len,
                            argv0,
                            args_len,
                            args,
                        });
                        stats.exec_dispatched += 1;
                        return;
                    }
                    let mut out = [0u8; 256];
                    match exec_not_implemented_response(
                        frame,
                        negotiation,
                        epoch,
                        Version::CURRENT,
                        &mut out,
                    ) {
                        Ok(len) => {
                            enqueue_tx(tx, &out[..len], stats);
                            stats.exec_dispatched += 1;
                        }
                        Err(_) => stats.exec_errors += 1,
                    }
                    return;
                }
                Ok(Some(ExecInbound::PushChunk {
                    request_id, chunk, ..
                })) => {
                    if push_deferred {
                        // Lane-05 round-4: park the chunk for the
                        // transport binding's agent ring — same
                        // single-slot bound as exec: a second chunk
                        // while parked is refused DENIED/EAGAIN.
                        if pending_push.is_some() {
                            let result =
                                FilePushResult::denied(chunk.push_token, ERRNO_EAGAIN);
                            let mut out = [0u8; 256];
                            match encode_file_push_result_frame(
                                &result,
                                request_id,
                                epoch,
                                Version::CURRENT,
                                &mut out,
                            ) {
                                Ok(len) => {
                                    enqueue_tx(tx, &out[..len], stats);
                                    stats.push_dispatched += 1;
                                }
                                Err(_) => stats.push_errors += 1,
                            }
                            return;
                        }
                        let mut name = [0u8; veridian_shared::gcp_exec::FILE_PUSH_NAME_MAX];
                        name[..chunk.name.len()].copy_from_slice(chunk.name);
                        let mut data = [0u8; veridian_shared::gcp_exec::FILE_PUSH_CHUNK_MAX];
                        data[..chunk.chunk.len()].copy_from_slice(chunk.chunk);
                        *pending_push = Some(DeferredPush {
                            request_id,
                            push_token: chunk.push_token,
                            flags: chunk.flags,
                            seq: chunk.seq,
                            file_off: chunk.file_off,
                            total_len: chunk.total_len,
                            name_len: chunk.name.len(),
                            name,
                            chunk_len: chunk.chunk.len(),
                            chunk: data,
                        });
                        stats.push_dispatched += 1;
                        return;
                    }
                    // Stub: no executor is bound — the honest
                    // DENIED/ENOSYS answer (same shape the agent's
                    // typed refusals use).
                    let result = FilePushResult::denied(chunk.push_token, ERRNO_ENOSYS);
                    let mut out = [0u8; 256];
                    match encode_file_push_result_frame(
                        &result,
                        request_id,
                        epoch,
                        Version::CURRENT,
                        &mut out,
                    ) {
                        Ok(len) => {
                            enqueue_tx(tx, &out[..len], stats);
                            stats.push_dispatched += 1;
                        }
                        Err(_) => stats.push_errors += 1,
                    }
                    return;
                }
<<<<<<< HEAD
                Ok(Some(ExecInbound::PullReq {
                    request_id, req, ..
                })) => {
                    if pull_deferred {
                        // Lane-05 round-5: park the window request for
                        // the transport binding — a BEGIN is forwarded
                        // to the agent's pull ring (stage the named
                        // file), a data request is answered from the
                        // shared pull-stage page. Same single-slot
                        // bound as push: a second request while parked
                        // is refused DENIED/EAGAIN.
                        if pending_pull.is_some() {
                            let spec = FilePullRespSpec {
                                pull_token: req.pull_token,
                                flags: 0,
                                seq: req.seq,
                                file_off: req.file_off,
                                total_len: 0,
                                status: GCP_PULL_ST_DENIED,
                                errno: ERRNO_EAGAIN,
                                chunk: &[],
                            };
                            let mut out = [0u8; 256];
                            match encode_file_pull_response_frame(
                                &spec,
                                request_id,
                                epoch,
                                Version::CURRENT,
                                &mut out,
                            ) {
                                Ok(len) => {
                                    enqueue_tx(tx, &out[..len], stats);
                                    stats.pull_dispatched += 1;
                                }
                                Err(_) => stats.pull_errors += 1,
                            }
                            return;
                        }
                        let mut name = [0u8; FILE_PULL_NAME_MAX];
                        name[..req.name.len()].copy_from_slice(req.name);
                        *pending_pull = Some(DeferredPull {
                            request_id,
                            pull_token: req.pull_token,
                            flags: req.flags,
                            seq: req.seq,
                            file_off: req.file_off,
                            want_len: req.want_len,
                            name_len: req.name.len(),
                            name,
                        });
                        stats.pull_dispatched += 1;
                        return;
                    }
                    // Stub: no pull agent is bound — DENIED/ENOSYS.
                    let spec = FilePullRespSpec {
                        pull_token: req.pull_token,
                        flags: 0,
                        seq: req.seq,
                        file_off: req.file_off,
                        total_len: 0,
                        status: GCP_PULL_ST_DENIED,
                        errno: ERRNO_ENOSYS,
                        chunk: &[],
                    };
                    let mut out = [0u8; 256];
                    match encode_file_pull_response_frame(
                        &spec,
                        request_id,
                        epoch,
                        Version::CURRENT,
                        &mut out,
                    ) {
                        Ok(len) => {
                            enqueue_tx(tx, &out[..len], stats);
                            stats.pull_dispatched += 1;
                        }
                        Err(_) => stats.pull_errors += 1,
                    }
                    return;
                }
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
                Ok(Some(_)) => {
                    stats.exec_observed += 1;
                    return;
                }
                Ok(None) => {}
                Err(ExecAdapterError::FeatureNotNegotiated) => {
                    refuse_unnegotiated(tx, epoch, stats, frame);
                    return;
                }
                Err(_) => {
                    stats.exec_errors += 1;
                    return;
                }
            }
        }
        match classify_inbound(frame) {
            Ok(InboundClass::Request(meta)) => {
                stats.registry_requests += 1;
                admission.admit_request(tx, epoch, meta, frame.payload, stats);
            }
            Ok(InboundClass::Response(meta)) => {
                stats.registry_responses += 1;
                admission.apply_response(meta, frame.payload, stats);
            }
            Ok(InboundClass::Event(meta)) => {
                stats.registry_events += 1;
                admission.admit_event(meta, frame.payload, stats);
            }
            Err(AdapterError::UnsupportedMessageType(_)) => stats.unsupported_kinds += 1,
            Err(_) => stats.classify_errors += 1,
        }
    }
}

/// Queues response bytes, accounting truncation.
fn enqueue_tx<const CAP: usize>(tx: &mut TxQueue<CAP>, bytes: &[u8], stats: &mut ChannelStats) {
    let dropped = tx.enqueue(bytes);
    stats.tx_queued += (bytes.len() - dropped) as u64;
    stats.tx_dropped += dropped as u64;
}

/// On-wire refusal for an unadmitted extension frame — the documented
<<<<<<< HEAD
/// policy: a well-formed request-shaped frame (`EXEC_COMMAND`,
/// `FILE_PUSH`, or `FILE_PULL`, `EXTENSION` only, nonzero `request_id`)
/// gets a `StatusCode::INVALID_STATE` response
/// (`EXTENSION|RESPONSE|ACK`, echoed `request_id`, empty payload, floor
/// version — a refusal must be parseable by a peer that has not agreed
/// on a minor yet). Every other unadmitted shape is refused silently: no
/// response shape exists for `EXEC_OUTPUT` events or result-shaped
/// frames, and malformed flag combinations may not even name a kind
/// honestly.
=======
/// policy: a well-formed request-shaped frame (`EXEC_COMMAND` or
/// `FILE_PUSH`, `EXTENSION` only, nonzero `request_id`) gets a
/// `StatusCode::INVALID_STATE` response (`EXTENSION|RESPONSE|ACK`, echoed
/// `request_id`, empty payload, floor version — a refusal must be
/// parseable by a peer that has not agreed on a minor yet). Every other
/// unadmitted shape is refused silently: no response shape exists for
/// `EXEC_OUTPUT` events or result-shaped frames, and malformed flag
/// combinations may not even name a kind honestly.
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
#[cfg(feature = "gcp-exec")]
fn refuse_unnegotiated<const CAP: usize>(
    tx: &mut TxQueue<CAP>,
    epoch: u64,
    stats: &mut ChannelStats,
    frame: &Frame<'_>,
) {
    let request_shaped = frame.header.flags.bits() == Flags::EXTENSION
        && frame.header.request_id != 0;
    let exec_req = request_shaped && frame.header.message_type == EXEC_COMMAND_TYPE;
    let push_req = request_shaped && frame.header.message_type == FILE_PUSH_TYPE;
<<<<<<< HEAD
    let pull_req = request_shaped && frame.header.message_type == FILE_PULL_TYPE;
    if exec_req || push_req || pull_req {
=======
    if exec_req || push_req {
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
        let mut out = [0u8; BASE_HEADER_LEN as usize];
        let floor = Version {
            major: crate::guest_control::wire::SUPPORTED_MAJOR,
            minor: crate::guest_control::wire::MIN_SUPPORTED_MINOR,
        };
        let encoded = if exec_req {
            encode_exec_refusal_frame(
                frame.header.request_id,
                epoch,
                StatusCode::INVALID_STATE,
                floor,
                &mut out,
            )
<<<<<<< HEAD
        } else if push_req {
            encode_push_refusal_frame(
                frame.header.request_id,
                epoch,
                StatusCode::INVALID_STATE,
                floor,
                &mut out,
            )
        } else {
            encode_pull_refusal_frame(
=======
        } else {
            encode_push_refusal_frame(
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
                frame.header.request_id,
                epoch,
                StatusCode::INVALID_STATE,
                floor,
                &mut out,
            )
        };
        match encoded {
            Ok(len) => {
                enqueue_tx(tx, &out[..len], stats);
                stats.refusal_frames_sent += 1;
            }
            Err(_) => stats.refused_silent += 1,
        }
    } else {
        stats.refused_silent += 1;
    }
}
