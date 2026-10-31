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
//!   ratified kinds are classified and counted — ledger admission is the
//!   next seam above this one.
//! - **Outbound (host → guest)** — [`arm`](Self::arm) serializes the local
//!   HELLO into the TX queue (committing the peer deadline), and every
//!   emitted refusal/response lands in the same queue. The transport pops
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

use crate::guest_control::adapter::{
    classify_inbound, negotiation_receive_frame, negotiation_send_hello, AdapterError,
    InboundClass, StreamDecoder, StreamPoll, StreamStats,
};
use crate::guest_control::state::{Negotiation, NegotiationError, NegotiationState};
use crate::guest_control::wire::{Frame, HelloPayload};
#[cfg(feature = "gcp-exec")]
use crate::guest_control::wire::{Flags, StatusCode, Version, BASE_HEADER_LEN};
#[cfg(feature = "gcp-exec")]
use crate::guest_control::exec::{
    classify_exec, encode_exec_refusal_frame, exec_not_implemented_response, ExecAdapterError,
    ExecInbound,
};
#[cfg(feature = "gcp-exec")]
use veridian_shared::gcp_exec::EXEC_COMMAND_TYPE;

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
    /// Host → guest bytes queued for the transport.
    pub tx_queued: u64,
    /// Host → guest bytes popped by the transport.
    pub tx_popped: u64,
    /// Bytes dropped before delivery — TX queue overflow truncation or a
    /// transport FIFO reset ([`clear_tx`](GuestChannel::clear_tx)); a
    /// queued byte is never lost without count.
    pub tx_dropped: u64,
}

/// Errors on the channel's send/arm surface. Inbound bytes never error
/// the channel — every failure mode is counted in [`ChannelStats`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChannelError {
    /// The negotiation seam rejected the operation.
    Negotiation(NegotiationError),
    /// Frame construction or serialization failed.
    Adapter(AdapterError),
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

/// Transport-bound GCP session: one resyncing decoder, one negotiation
/// machine, one TX queue. This is the feed point a hypervisor exit
/// handler (or a userland bridge pump) calls; it owns no OS or device
/// types itself.
pub struct GuestChannel<const RX_CAP: usize = CHANNEL_RX_CAPACITY, const TX_CAP: usize = CHANNEL_TX_CAPACITY> {
    decoder: StreamDecoder<RX_CAP>,
    negotiation: Negotiation,
    tx: TxQueue<TX_CAP>,
    /// Session epoch sourced from the local HELLO; stamped on every
    /// outbound frame this channel emits.
    epoch: u64,
    stats: ChannelStats,
}

impl<const RX_CAP: usize, const TX_CAP: usize> core::fmt::Debug
    for GuestChannel<RX_CAP, TX_CAP>
{
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        // The decoder buffer is transport bytes, not state worth printing;
        // identity is the machine state plus counters.
        f.debug_struct("GuestChannel")
            .field("state", &self.negotiation.state())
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
            tx: TxQueue::new(),
            epoch: local.epoch,
            stats: ChannelStats::default(),
        })
    }

    /// The negotiation machine (read-only view for gating and logging).
    pub const fn negotiation(&self) -> &Negotiation {
        &self.negotiation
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
        let dropped = self.tx.enqueue(&out[..len]);
        self.stats.tx_queued += (len - dropped) as u64;
        self.stats.tx_dropped += dropped as u64;
        Ok(len)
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
                                if self.negotiation.state()
                                    == NegotiationState::CapsExchanged
                                {
                                    match self.negotiation.commit() {
                                        Ok(_) => self.stats.ready_commits += 1,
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
                                self.epoch,
                                &mut self.stats,
                                &frame,
                            ),
                            Err(error) => {
                                self.stats.negotiation_errors += 1;
                                self.stats.last_negotiation_error = Some(error);
                            }
                        }
                    }
                    self.decoder.consume();
                }
            }
        }
    }

    /// Pumps the negotiation deadline on the caller's logical clock.
    /// Terminal states ignore ticks; the error (timeout) is counted, not
    /// returned — a `Failed` machine is observable via
    /// [`negotiation`](Self::negotiation) and never admits again.
    pub fn tick(&mut self, now: u64) {
        if let Err(error) = self.negotiation.tick(now) {
            self.stats.negotiation_errors += 1;
            self.stats.last_negotiation_error = Some(AdapterError::Negotiation(error));
        }
    }

    /// Terminal veto — transport loss or teardown. The negotiated set
    /// does not outlive its transport; extension frames are refused from
    /// this point on.
    pub fn fail(&mut self) {
        self.negotiation.fail();
    }

    /// Drops every queued host → guest byte — the transport's FIFO-reset
    /// semantics (a 16550 `FCR` receiver-reset write discards RX data the
    /// guest never consumed). Discards are counted in `tx_dropped`.
    pub fn clear_tx(&mut self) {
        self.stats.tx_dropped += self.tx.len() as u64;
        self.tx.head = 0;
        self.tx.len = 0;
    }

    /// Routes one non-HELLO frame: extension dispatch under `gcp-exec`
    /// (gated on the committed negotiated bit, refusals per the documented
    /// policy), else ratified classification counted for the ledger seam
    /// that follows.
    fn route_frame(
        tx: &mut TxQueue<TX_CAP>,
        negotiation: &mut Negotiation,
        epoch: u64,
        stats: &mut ChannelStats,
        frame: &Frame<'_>,
    ) {
        #[cfg(not(feature = "gcp-exec"))]
        let _ = (tx, negotiation, epoch);
        #[cfg(feature = "gcp-exec")]
        {
            match classify_exec(frame, negotiation) {
                Ok(Some(ExecInbound::Command { .. })) => {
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
            Ok(InboundClass::Request(_)) => stats.registry_requests += 1,
            Ok(InboundClass::Response(_)) => stats.registry_responses += 1,
            Ok(InboundClass::Event(_)) => stats.registry_events += 1,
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
/// policy: a well-formed `EXEC_COMMAND` *request* gets a
/// `StatusCode::INVALID_STATE` response (`EXTENSION|RESPONSE|ACK`, echoed
/// `request_id`, empty payload, floor version — a refusal must be
/// parseable by a peer that has not agreed on a minor yet). Every other
/// unadmitted shape is refused silently: no response shape exists for
/// `EXEC_OUTPUT` events or result-shaped frames, and malformed flag
/// combinations may not even name a kind honestly.
#[cfg(feature = "gcp-exec")]
fn refuse_unnegotiated<const CAP: usize>(
    tx: &mut TxQueue<CAP>,
    epoch: u64,
    stats: &mut ChannelStats,
    frame: &Frame<'_>,
) {
    if frame.header.message_type == EXEC_COMMAND_TYPE
        && frame.header.flags.bits() == Flags::EXTENSION
        && frame.header.request_id != 0
    {
        let mut out = [0u8; BASE_HEADER_LEN as usize];
        match encode_exec_refusal_frame(
            frame.header.request_id,
            epoch,
            StatusCode::INVALID_STATE,
            Version {
                major: crate::guest_control::wire::SUPPORTED_MAJOR,
                minor: crate::guest_control::wire::MIN_SUPPORTED_MINOR,
            },
            &mut out,
        ) {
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
