//! LANE-05 (linux-bridge) r3 — guest-channel host tests.
//!
//! Exercises `kernel/src/guest_control/channel.rs` — the transport-bound
//! feed point that binds `StreamDecoder` + `Negotiation` + a TX queue for
//! a hypervisor exit handler (the SVM COM1 UART). The channel is fed
//! *scripted byte streams* here exactly as the UART's THR-write path
//! produces them: console text interleaved with `VGCP` frames.
//!
//! Covered, in both `gcp-exec` feature states where applicable:
//!
//! - scripted HELLO exchange driving `Init → HelloSent → CapsExchanged →
//!   Ready` purely from transport bytes (send side queued on TX, receive
//!   side from `feed_rx`);
//! - the on-wire refusal shape for unadmitted `EXEC_COMMAND` requests —
//!   `StatusCode::INVALID_STATE` `EXTENSION|RESPONSE|ACK` frame, echoing
//!   the request id, empty payload (decision recorded in
//!   `docs/phase-11_5-gcp-exec-proposal.md`);
//! - post-`Ready` admission: negotiated `guest_exec` admits
//!   `EXEC_COMMAND` and queues the ENOSYS stub result;
//! - honest degradation without `gcp-exec`: the same frame is an unknown
//!   kind, refused silently (`unsupported_kinds`), no bytes fabricated;
//! - noise resync, duplicate/early HELLO handling, deadline timeout,
//!   `fail()` retroactive closure, TX pop ordering, and TX overflow/
//!   FIFO-reset accounting;
//! - negotiation edges a live agent cannot produce on demand: HELLO
//!   retransmission (retry), peer identity/epoch contradictions that fail
//!   closed on the wire, logical-clock regression, a malformed-flag HELLO
//!   rejected by the stream layer, and the layering boundary that leaves
//!   version selection to the GCP-2 `Handshake`/`select_version` seam;
//! - the post-`Ready` **admission seam**: ratified request/response/
//!   event frames driven through `feed_rx` are decoded, classified,
//!   counted (the audit trail), and then *admitted or refused* by the
//!   bound `InboundRequestLedger`/`OutboundRequestTracker`/
//!   telemetry-monitor machines riding a GCP-2 `Handshake` the channel
//!   derives to `Operational` from the same two HELLOs. Duplicate ids,
//!   orphan responses, unnegotiated features, wrong direction, wrong
//!   epoch, and telemetry sequence violations are refused with the state
//!   machines' own verdicts retained in `last_admission_error`;
//!   ledger-produced answers (cancel results, retained-response replays)
//!   and `send_request`'s emitted request frames are the only new bytes
//!   on TX. Stream-level fail-closed on corrupted
//!   or oversized declared lengths, `fail()`/`tick`/wire-kind teardown
//!   semantics, and pre-`Ready`/unbound-session refusals are pinned the
//!   same way;
//! - **wire-fault injection between the peers** — the transport byte
//!   pipe itself (virtqueue/serial/DMA) is faulted mid-session:
//!   mid-frame truncation in the header and the payload (held, never
//!   half-emitted; an unrepaired partial absorbs the next frame's head
//!   into exactly one bounded franken emission — a tail-resume repairs
//!   where a whole-frame retransmission instead produces a *validating*
//!   franken), single-bit corruption in checked fields (bounded typed
//!   refusals) and in *unchecked* fields (`request_id`, echoed payload
//!   ids, telemetry sequence/tick — accepted as indistinguishable
//!   input; the acceptance surface of a frame format with no CRC is
//!   pinned honestly), single-byte drops and duplications mid-stream,
//!   whole-frame duplication and reordering at the transport boundary
//!   (dedup/idempotency and correlation-keyed routing — only telemetry
//!   carries wire-order semantics), garbage and fake-magic injection
//!   between frames, a single feed larger than the RX buffer, and
//!   frames split across the teardown + re-handshake boundary (stale
//!   partials held in a surviving decoder meet the new session's bytes
//!   as bounded typed refusals; the resumed session re-HELLOs clean).
//!   Every case asserts ledger/tracker state is byte-identical to a
//!   clean run or fails with a bounded typed error — never a wedged
//!   half-record.

#[cfg(test)]
mod tests {
    use crate::guest_control::adapter::{
        classify_inbound, encode_event_frame, encode_hello, encode_request_frame,
        encode_response_frame, AdapterError, InboundClass, StreamDecoder, StreamPoll,
    };
    use crate::guest_control::channel::{
        AdmissionError, ChannelError, GuestChannel, CHANNEL_RX_CAPACITY, CHANNEL_TX_CAPACITY,
    };
    use crate::guest_control::state::{
        select_version, AdmittedRequestToken, ComponentRegistryState, GuestControlPlane,
        Handshake, HandshakeState, HelloDisposition, InboundRequestState, InboundResponse,
        NegotiationError, NegotiationState, OutboundRequestState, RequestDisposition,
        RequestError, TelemetryError, VersionSelectionError, MAX_INBOUND_RECORDS,
        MAX_OUTBOUND_RECORDS,
    };
    use crate::guest_control::wire::{
        diagnostic_digest, request_fingerprint, CancelRequestPayload, CancelResponsePayload, CancelResult,
        ComponentInstanceId, ComponentState, ComponentTypeId, CrashKind,
        CrashReport, CrashScope, Flags, Frame, HeartbeatPayload,
        HelloPayload, LaunchProfileId, MessageType, PayloadError, ResetEpochPayload, Role,
        ServiceId, ServiceRegistrationKey, ShutdownGuestPayload, ShutdownGuestResponsePayload,
        ShutdownMode, StartComponentPayload, StartComponentResponsePayload, StatusCode,
        StopComponentPayload, StopComponentResponsePayload, UnregisterServicePayload, Version,
        VersionRange, VersionSelectionPayload, FEATURE_BIDIRECTIONAL_REQUESTS,
<<<<<<< HEAD
        FEATURE_GUEST_EXEC, FEATURE_GUEST_FILE_PULL, FEATURE_GUEST_FILE_PUSH, FEATURE_SERVICE_REGISTRY, MAX_GCP_PAYLOAD_LEN, MAX_MESSAGE_LEN,
=======
        FEATURE_GUEST_EXEC, FEATURE_GUEST_FILE_PUSH, FEATURE_SERVICE_REGISTRY, MAX_GCP_PAYLOAD_LEN, MAX_MESSAGE_LEN,
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
        MAX_TELEMETRY_SEQUENCE, SUPPORTED_FEATURES,
    };
    #[cfg(feature = "gcp-exec")]
    use crate::guest_control::wire::{encode_frame, Header};

    const EPOCH: u64 = 7;
    const TIMEOUT: u64 = 100;
    const V10: Version = Version { major: 1, minor: 0 };

    /// Local supervisor HELLO at an explicit session epoch — a new
    /// session is a new epoch; the supervisor keeps one instance
    /// identity across guest restarts (the SVM binding owns it).
    fn local_hello_at(features: u64, epoch: u64) -> HelloPayload {
        HelloPayload {
            role: Role::Supervisor,
            versions: VersionRange::new(V10, Version { major: 1, minor: 1 }),
            minimum_acceptable: V10,
            epoch,
            instance_id: 0xAA,
            features,
            max_message_len: MAX_MESSAGE_LEN,
            max_pending_requests: 16,
            session_nonce: 0xAAAA_0001,
        }
    }

    /// Local supervisor HELLO for channel tests — advertises
    /// `bidirectional_requests` plus the caller's exec-bit choice.
    fn local_hello(features: u64) -> HelloPayload {
        local_hello_at(features, EPOCH)
    }

    /// Scripted peer (guest-agent) HELLO at an explicit session epoch.
    fn peer_hello_at(features: u64, epoch: u64) -> HelloPayload {
        HelloPayload {
            role: Role::GuestAgent,
            versions: VersionRange::new(V10, Version { major: 1, minor: 1 }),
            minimum_acceptable: V10,
            epoch,
            instance_id: 0xBB,
            features,
            max_message_len: MAX_MESSAGE_LEN,
            max_pending_requests: 16,
            session_nonce: 0xBBBB_0002,
        }
    }

    /// Scripted peer (guest-agent) HELLO.
    fn peer_hello(features: u64) -> HelloPayload {
        peer_hello_at(features, EPOCH)
    }

    /// Wire bytes of a peer HELLO event frame — what a guest agent would
    /// put on the wire.
    fn peer_hello_bytes(features: u64) -> ([u8; 256], usize) {
        let mut out = [0u8; 256];
        let n = encode_hello(&peer_hello(features), &mut out).unwrap();
        (out, n)
    }

    /// Wire bytes of a peer HELLO whose feature word was *patched after
    /// encoding* — the encoder validates features, so advertising an
    /// unnegotiable bit is exactly what a malformed or hostile peer
    /// emits on the wire (base header 64 B, `features` at payload+32).
    fn tampered_feature_hello_bytes(features: u64) -> ([u8; 256], usize) {
        let (mut out, n) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        out[96..104].copy_from_slice(&features.to_le_bytes());
        (out, n)
    }

    /// Drains the channel TX queue into `buf`; returns the drained length.
    fn drain_tx(channel: &mut GuestChannel, buf: &mut [u8]) -> usize {
        let mut len = 0;
        while let Some(b) = channel.pop_tx() {
            buf[len] = b;
            len += 1;
        }
        len
    }

    // ─── Negotiation driven by real transport bytes ────────────────────

    #[test]
    fn channel_hello_exchange_over_byte_stream() {
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        assert_eq!(channel.negotiation().state(), NegotiationState::Init);
        assert_eq!(channel.tx_pending(), 0);

        // Arm: local HELLO is serialized into TX and the deadline commits.
        let framed = channel.arm(10).unwrap();
        assert_eq!(channel.negotiation().state(), NegotiationState::HelloSent);
        assert_eq!(channel.negotiation().deadline(), 10 + TIMEOUT);
        assert_eq!(channel.tx_pending(), framed);

        // The queued bytes are exactly one Hello event frame.
        let mut tx = [0u8; 256];
        let n = drain_tx(&mut channel, &mut tx);
        assert_eq!(n, framed);
        let hello_frame = Frame::decode(&tx[..n]).unwrap();
        assert_eq!(
            crate::guest_control::wire::MessageType::from_raw(hello_frame.header.message_type),
            Some(crate::guest_control::wire::MessageType::Hello)
        );
        assert!(hello_frame.header.flags.contains(Flags::EVENT));
        let sent = HelloPayload::decode(hello_frame.payload).unwrap();
        assert_eq!(sent.role, Role::Supervisor);
        assert_eq!(sent.epoch, EPOCH);

        // Feed the peer HELLO as transport bytes — console noise first,
        // like printk text sharing the wire.
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(b"[    0.1234] guest boot noise\r\n");
        channel.feed_rx(&hello[..hn]);
        // The seam committed Ready inside feed_rx — no second caller step.
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(
            channel.negotiation().negotiated_features(),
            FEATURE_BIDIRECTIONAL_REQUESTS
        );
        let stats = channel.stats();
        assert_eq!(stats.hello_accepted, 1);
        assert_eq!(stats.ready_commits, 1);
        assert_eq!(stats.frames, 1);
        assert!(channel.stream_stats().dropped > 0); // console text dropped

        // The same commit bound the admission layer: the carried GCP-2
        // handshake selected 1.1 (the common version of the two HELLOs)
        // and reached `Operational`; all three machines started.
        assert!(channel.admission_bound());
        assert_eq!(channel.handshake().state(), HandshakeState::Operational);
        assert_eq!(channel.handshake().selected_version(), Some(V11));
    }

    #[test]
    fn channel_peer_hello_before_arm_is_sequencing_error() {
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Init);
        assert_eq!(channel.stats().negotiation_errors, 1);
        assert_eq!(channel.stats().hello_accepted, 0);
    }

    #[test]
    fn channel_deadline_timeout_fails_closed() {
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(10).unwrap();
        channel.tick(10 + TIMEOUT - 1);
        assert_eq!(channel.negotiation().state(), NegotiationState::HelloSent);
        channel.tick(10 + TIMEOUT);
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        assert_eq!(channel.stats().negotiation_errors, 1);
        // The refusal reason is retained for the transport log.
        assert_eq!(
            channel.stats().last_negotiation_error,
            Some(crate::guest_control::adapter::AdapterError::Negotiation(
                NegotiationError::Timeout
            ))
        );
        // A late peer HELLO cannot resurrect the session.
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        assert_eq!(channel.stats().hello_accepted, 0);
    }

    #[test]
    fn channel_duplicate_peer_hello_is_harmless() {
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        channel.feed_rx(&hello[..hn]); // byte-identical repeat
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(channel.stats().negotiation_errors, 1); // DuplicateHello counted
        assert_eq!(channel.stats().hello_accepted, 1);
    }

    #[test]
    fn channel_conflicting_second_hello_fails_closed() {
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        let mut out = [0u8; 256];
        let mut other = peer_hello(FEATURE_BIDIRECTIONAL_REQUESTS);
        other.instance_id = 0xCC;
        let n = encode_hello(&other, &mut out).unwrap();
        channel.feed_rx(&out[..n]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        assert_eq!(
            channel.stats().last_negotiation_error,
            Some(crate::guest_control::adapter::AdapterError::Negotiation(
                NegotiationError::ConflictingHello
            ))
        );
        // The semantic failure tears the admission binding down exactly
        // like `fail()` — a channel that died mid-semantics cannot keep
        // admitting frames on the retained `Operational` state.
        assert!(!channel.admission_bound());
        assert_eq!(channel.handshake().state(), HandshakeState::Reconnecting);
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0xE1, EPOCH, &mut req);
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().registry_requests, 1);
        assert_eq!(channel.stats().admitted_requests, 0);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Inactive)
        );
    }

    #[test]
    fn channel_hello_with_unknown_feature_bit_is_rejected() {
        // Feature-bit tampering on the wire: patch an unnegotiable bit
        // (1<<40 — inside the extension space but unassigned in every
        // build) into a peer HELLO. The bit fails bounded payload
        // validation, so the frame is a malformed-wire rejection: the
        // session is NOT failed by garbage (a noise byte must not be
        // able to kill a negotiation — the deadline still bounds it),
        // but it cannot advance either, and the reason is retained.
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let (tampered, tn) =
            tampered_feature_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS | (1 << 40));
        channel.feed_rx(&tampered[..tn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::HelloSent);
        assert_eq!(channel.stats().negotiation_errors, 1);
        assert_eq!(channel.stats().hello_accepted, 0);
        assert_eq!(
            channel.stats().last_negotiation_error,
            Some(crate::guest_control::adapter::AdapterError::Payload(
                crate::guest_control::wire::PayloadError::UnsupportedFeatures
            ))
        );
        // The session is still bounded and honest: a subsequent *valid*
        // peer HELLO negotiates normally — the rejected frame neither
        // advanced nor killed the exchange.
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(
            channel.negotiation().negotiated_features(),
            FEATURE_BIDIRECTIONAL_REQUESTS
        );
    }

    #[test]
    fn channel_fail_closes_ready_session_retroactively() {
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        channel.fail(); // transport loss
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        assert_eq!(channel.negotiation().negotiated_features(), 0);
        // The admission binding drops with it: the handshake is
        // `Reconnecting` and nothing is admitted again.
        assert!(!channel.admission_bound());
        assert_eq!(channel.handshake().state(), HandshakeState::Reconnecting);
    }

    #[test]
    fn channel_tx_overflow_truncates_and_counts() {
        // A HELLO frame is 120 B — a 64 B TX queue can only hold part of it.
        let mut channel =
            GuestChannel::<256, 64>::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT)
                .unwrap();
        channel.arm(0).unwrap();
        assert_eq!(channel.tx_pending(), 64);
        assert_eq!(channel.stats().tx_queued, 64);
        assert_eq!(channel.stats().tx_dropped, 56);
    }

    #[test]
    fn channel_clear_tx_models_fifo_reset() {
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        let len = channel.arm(0).unwrap();
        assert_eq!(channel.tx_pending(), len);
        channel.clear_tx();
        assert_eq!(channel.tx_pending(), 0);
        assert_eq!(channel.stats().tx_dropped, len as u64);
        assert_eq!(channel.pop_tx(), None);
    }

    #[test]
    fn channel_arm_after_ready_is_invalid_transition() {
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(
            channel.arm(1),
            Err(ChannelError::Adapter(
                crate::guest_control::adapter::AdapterError::Negotiation(
                    NegotiationError::InvalidTransition
                )
            ))
        );
    }

    #[test]
    fn channel_heartbeat_is_admitted_by_the_monitor() {
        // A ratified event that is not HELLO flows past the negotiation
        // seam (it is not claimed) into event admission — the telemetry
        // monitor now owns the verdict. A heartbeat stamped at the
        // wrong protocol version is refused `InvalidVersion`; the same
        // shape stamped at the selected version is admitted.
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);

        let payload = HeartbeatPayload {
            sequence: 1,
            guest_logical_tick: 1001,
            last_health_sequence: 0,
        }
        .encode()
        .unwrap();
        let mut buf = [0u8; 128];
        let vn = encode_event_frame(MessageType::Heartbeat, EPOCH, &payload, V10, &mut buf).unwrap();
        channel.feed_rx(&buf[..vn]);
        assert_eq!(channel.stats().registry_events, 1);
        assert_eq!(channel.stats().admitted_events, 0);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Telemetry(TelemetryError::InvalidVersion))
        );

        let n = guest_heartbeat_bytes(1, &mut buf);
        channel.feed_rx(&buf[..n]);
        assert_eq!(channel.stats().registry_events, 2);
        assert_eq!(channel.stats().admitted_events, 1);
        assert_eq!(channel.stats().hello_accepted, 1);
    }

    // ─── Negotiation edges over transport bytes ──────────────────────
    //
    // The checked-in agent fixture speaks exactly one correct HELLO;
    // these are the edges a hostile, buggy, or merely late peer can put
    // on the same wire — driven through `feed_rx`/`tick`/`arm` exactly
    // as the SVM COM1 binding calls them. Where a machine-level twin
    // exists in gcp_exec_tests, these pin that the transport-bound feed
    // point delivers the same verdicts *and* retains the reason for the
    // `[SVM][GCP] channel:` marker line (`last_negotiation_error`).

    #[test]
    fn channel_rearm_requeues_identical_hello_for_retry() {
        // Retry semantics: the transport may re-arm while `HelloSent`
        // (e.g. the guest missed the first emit — the 16550 only makes
        // queued bytes visible on the next RBR read). The channel must
        // re-queue a byte-identical frame and must NOT move the peer
        // deadline — it bounds the negotiation window, not one emit.
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        let framed = channel.arm(10).unwrap();
        let mut first = [0u8; 256];
        let first_len = drain_tx(&mut channel, &mut first);
        assert_eq!(first_len, framed);
        assert_eq!(channel.tx_pending(), 0);

        let reframed = channel.arm(20).unwrap();
        assert_eq!(reframed, framed);
        assert_eq!(channel.negotiation().state(), NegotiationState::HelloSent);
        assert_eq!(channel.negotiation().deadline(), 10 + TIMEOUT);
        let mut second = [0u8; 256];
        let second_len = drain_tx(&mut channel, &mut second);
        assert_eq!(second[..second_len], first[..first_len]);
        assert_eq!(channel.stats().tx_queued, (first_len + second_len) as u64);
        assert_eq!(channel.stats().tx_popped, (first_len + second_len) as u64);
        assert_eq!(channel.stats().tx_dropped, 0);

        // The retransmitted emit changed nothing about the exchange:
        // the peer HELLO still commits Ready on the original deadline.
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(channel.stats().ready_commits, 1);
        assert_eq!(channel.stats().negotiation_errors, 0);
    }

    #[test]
    fn channel_peer_claiming_supervisor_role_fails_closed() {
        // A peer HELLO claiming our own role is contradictory: the seam
        // fails closed on the wire and retains InvalidRole as the reason.
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let mut usurper = peer_hello(FEATURE_BIDIRECTIONAL_REQUESTS);
        usurper.role = Role::Supervisor;
        let mut out = [0u8; 256];
        let n = encode_hello(&usurper, &mut out).unwrap();
        channel.feed_rx(&out[..n]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        assert_eq!(channel.stats().hello_accepted, 0);
        assert_eq!(channel.stats().ready_commits, 0);
        assert_eq!(
            channel.stats().last_negotiation_error,
            Some(AdapterError::Negotiation(NegotiationError::InvalidRole))
        );
        // Terminal: a well-formed peer HELLO cannot resurrect the session.
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        assert_eq!(channel.stats().hello_accepted, 0);
        assert_eq!(channel.stats().negotiation_errors, 2);
        // The usurper HELLO never reached the admission layer either —
        // the handshake still sits at `LocalHelloReady`, unbound.
        assert!(!channel.admission_bound());
    }

    #[test]
    fn channel_stale_epoch_peer_hello_fails_closed() {
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let mut stale = peer_hello(FEATURE_BIDIRECTIONAL_REQUESTS);
        stale.epoch = EPOCH - 1;
        let mut out = [0u8; 256];
        let n = encode_hello(&stale, &mut out).unwrap();
        channel.feed_rx(&out[..n]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        assert_eq!(
            channel.stats().last_negotiation_error,
            Some(AdapterError::Negotiation(NegotiationError::StaleEpoch))
        );
    }

    #[test]
    fn channel_future_epoch_peer_hello_fails_closed() {
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let mut future = peer_hello(FEATURE_BIDIRECTIONAL_REQUESTS);
        future.epoch = EPOCH + 1;
        let mut out = [0u8; 256];
        let n = encode_hello(&future, &mut out).unwrap();
        channel.feed_rx(&out[..n]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        assert_eq!(
            channel.stats().last_negotiation_error,
            Some(AdapterError::Negotiation(NegotiationError::FutureEpoch))
        );
    }

    #[test]
    fn channel_tick_regression_is_counted_and_survivable() {
        // The SVM binding feeds exit counts as logical ticks; a counter
        // glitch must be visible (counted, reason retained) without
        // killing or perturbing the session — the committed deadline
        // still bounds the exchange from the arm tick.
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(10).unwrap();
        channel.tick(9); // logical clock moved backwards
        assert_eq!(channel.negotiation().state(), NegotiationState::HelloSent);
        assert_eq!(channel.stats().negotiation_errors, 1);
        assert_eq!(
            channel.stats().last_negotiation_error,
            Some(AdapterError::Negotiation(
                NegotiationError::TickWentBackwards
            ))
        );
        // In-window ticks still behave; the session completes normally.
        channel.tick(10 + TIMEOUT - 1);
        assert_eq!(channel.negotiation().state(), NegotiationState::HelloSent);
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(channel.stats().ready_commits, 1);
    }

    #[test]
    fn channel_disjoint_version_offers_still_commit_features() {
        // Layering boundary: this seam negotiates *capability bits*, not
        // versions — HELLOs only advertise ranges. A peer whose range
        // cannot produce a common version still reaches Ready here; the
        // GCP-2 `Handshake::begin_negotiation` rejects the pairing via
        // `select_version` (state.rs), so no operational session can ever
        // bind to a negotiated set the two sides cannot speak. These
        // assertions pin that split so a future change cannot silently
        // move version binding into the capability seam (or vice versa).

        // Same major, disjoint minor ranges: commits the shared feature,
        // yet `select_version` finds no common version.
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let mut peer = peer_hello(FEATURE_BIDIRECTIONAL_REQUESTS);
        peer.versions = VersionRange::new(Version { major: 1, minor: 5 }, Version {
            major: 1,
            minor: 9,
        });
        peer.minimum_acceptable = Version { major: 1, minor: 5 };
        let mut out = [0u8; 256];
        let n = encode_hello(&peer, &mut out).unwrap();
        channel.feed_rx(&out[..n]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(
            channel.negotiation().negotiated_features(),
            FEATURE_BIDIRECTIONAL_REQUESTS
        );
        assert_eq!(channel.stats().negotiation_errors, 0);
        let local = channel.negotiation().local_hello();
        let accepted = channel.negotiation().peer_hello().unwrap();
        assert_eq!(
            select_version(
                local.versions,
                local.minimum_acceptable,
                accepted.versions,
                accepted.minimum_acceptable,
            ),
            Err(VersionSelectionError::NoCommonVersion)
        );
        // And because no version can be selected, the admission layer
        // stays unbound — the handshake never left `HelloExchanged` —
        // so every later frame is refused `Inactive` even though the
        // capability seam committed `Ready`. Fail-closed.
        assert!(!channel.admission_bound());
        assert_eq!(channel.handshake().state(), HandshakeState::HelloExchanged);
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0x6001, EPOCH, &mut req);
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().registry_requests, 1);
        assert_eq!(channel.stats().admitted_requests, 0);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Inactive)
        );

        // Overlapping range but peer floor above our ceiling: features
        // still commit; the handshake refuses with MinimumNotMet.
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let mut peer = peer_hello(FEATURE_BIDIRECTIONAL_REQUESTS);
        peer.versions = VersionRange::new(Version { major: 1, minor: 0 }, Version {
            major: 1,
            minor: 9,
        });
        peer.minimum_acceptable = Version { major: 1, minor: 7 };
        let n = encode_hello(&peer, &mut out).unwrap();
        channel.feed_rx(&out[..n]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        let local = channel.negotiation().local_hello();
        let accepted = channel.negotiation().peer_hello().unwrap();
        assert_eq!(
            select_version(
                local.versions,
                local.minimum_acceptable,
                accepted.versions,
                accepted.minimum_acceptable,
            ),
            Err(VersionSelectionError::MinimumNotMet)
        );
        assert!(!channel.admission_bound());
        assert_eq!(channel.handshake().state(), HandshakeState::HelloExchanged);

        // Disjoint major: a 2.0-only peer must advertise zero features
        // (max.minor == 0 forbids a feature word), so nothing commits —
        // and again `select_version` is where the pairing dies.
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let mut peer = peer_hello(0);
        peer.versions = VersionRange::new(Version { major: 2, minor: 0 }, Version {
            major: 2,
            minor: 0,
        });
        peer.minimum_acceptable = Version { major: 2, minor: 0 };
        let n = encode_hello(&peer, &mut out).unwrap();
        channel.feed_rx(&out[..n]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(channel.negotiation().negotiated_features(), 0);
        let local = channel.negotiation().local_hello();
        let accepted = channel.negotiation().peer_hello().unwrap();
        assert_eq!(
            select_version(
                local.versions,
                local.minimum_acceptable,
                accepted.versions,
                accepted.minimum_acceptable,
            ),
            Err(VersionSelectionError::NoCommonVersion)
        );
        assert!(!channel.admission_bound());
    }

    #[test]
    fn channel_hello_with_wrong_flags_is_stream_noise() {
        // A HELLO carrying any flag combination but exactly EVENT fails
        // the kind's flag rule at `Frame::decode` — it never reaches the
        // negotiation seam (no frame counted, no negotiation error) and
        // cannot poison the exchange: a clean HELLO still negotiates.
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let (mut malformed, mn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        malformed[10] = 0; // flags u16 LE at wire offset 10 — strip EVENT
        malformed[11] = 0;
        channel.feed_rx(&malformed[..mn]);
        assert_eq!(channel.stats().stream_rejected, 1);
        assert_eq!(channel.stats().frames, 0);
        assert_eq!(channel.stats().negotiation_errors, 0);
        assert_eq!(channel.negotiation().state(), NegotiationState::HelloSent);
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(channel.stats().hello_accepted, 1);
    }

    #[test]
    fn channel_two_frames_in_one_feed_are_both_consumed() {
        // The feed loop must drain every complete frame per call: HELLO
        // followed immediately by a ratified event in the same transport
        // burst — exactly what a guest flushing its THR back-to-back
        // produces.
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        let mut buf = [0u8; 128];
        let hb = guest_heartbeat_bytes(1, &mut buf);
        let mut burst = [0u8; 512];
        burst[..hn].copy_from_slice(&hello[..hn]);
        burst[hn..hn + hb].copy_from_slice(&buf[..hb]);
        channel.feed_rx(&burst[..hn + hb]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(channel.stats().frames, 2);
        assert_eq!(channel.stats().hello_accepted, 1);
        assert_eq!(channel.stats().registry_events, 1);
        // The Ready commit bound admission mid-burst, so the heartbeat
        // that shared the feed was admitted by the monitor, not merely
        // counted.
        assert_eq!(channel.stats().admitted_events, 1);
        assert_eq!(channel.stats().admission_refused, 0);
    }

    // ─── Admission seam post-Ready ────────────────────────────────────
    //
    // `route_frame` still classifies every non-HELLO ratified frame into
    // the Request/Response/Event audit counters — that is the audit
    // trail — but the classified frame then meets the bound admission
    // layer: `InboundRequestLedger` for requests,
    // `OutboundRequestTracker` for responses, `TelemetryMonitor` for
    // events, all keyed on a GCP-2 `Handshake` the channel derives to
    // `Operational` (`begin_negotiation` + `confirm_negotiation` over
    // the two HELLOs — the selection is computable without a wire
    // `NEGOTIATE_VERSION` round trip). What that buys post-`Ready`:
    //
    // - every verdict the state machines own is real here:
    //   `DuplicateIdentical`/`RequestConflict`, `OrphanResponse`,
    //   `FeatureNotNegotiated`, `WrongDirection`, `InvalidEpoch`,
    //   `InvalidHeader`/`InvalidVersion`, `InvalidPayload`, and the
    //   monitor's `Stale`/`ConflictingDuplicate`;
    // - sessions that cannot produce a common version (or a
    //   guest-local role) never bind — every frame is refused
    //   `Inactive`, fail-closed;
    // - ledger-produced responses (cancel results, retained replays)
    //   are emitted on TX — the first registry request→response round
    //   trip on this seam;
    // - `send_request` is the host→guest emit half: it prepares a
    //   retained outbound record through the tracker, serializes it
    //   with the production encoder at the selected version, and
    //   queues the frame on TX — a peer response carrying the
    //   allocated request id is `Accepted`/`DuplicateIdentical`/
    //   `LateResponse`, never `OrphanResponse`;
    // - still absent: the operation dispatcher that would complete
    //   admitted requests — admission is not execution.
    //
    // Frames that intend to *pass* admission are encoded at the selected
    // version the machines require (1.1 for these HELLOs) — `meta.
    // version != selected` is itself a refusal verdict.

    const V11: Version = Version { major: 1, minor: 1 };

    /// Arms and completes negotiation, returning the channel in `Ready`
    /// with the local HELLO still queued on TX. The supervisor-local
    /// HELLO pair always yields a common version, so `Ready` here means
    /// the admission layer is bound too — asserted once, centrally.
    fn ready_channel(features: u64) -> GuestChannel {
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(features), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let (hello, hn) = peer_hello_bytes(features);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(channel.handshake().state(), HandshakeState::Operational);
        assert!(channel.admission_bound());
        channel
    }

    /// Wire bytes of a guest-originated `UNREGISTER_SERVICE` request —
    /// a direction-correct (guest → supervisor) request kind carrying a
    /// real schema-encoded payload at protocol 1.1 (its minimum_minor).
    fn guest_request_bytes(request_id: u64, epoch: u64, out: &mut [u8]) -> usize {
        let payload = UnregisterServicePayload {
            service_id: ServiceId::new(0x515).unwrap(),
            registration_key: ServiceRegistrationKey::new(0xCAFE_0001).unwrap(),
            reason_code: 7,
        }
        .encode()
        .unwrap();
        encode_request_frame(
            MessageType::UnregisterService,
            request_id,
            epoch,
            &payload,
            V11,
            out,
        )
        .unwrap()
    }

    /// Wire bytes of a `SHUTDOWN_GUEST` response — the direction-correct
    /// (guest → supervisor) answer shape to a supervisor-originated
    /// request kind, stamped at the session's selected version (1.1) so
    /// admission verdicts reach the correlation layer rather than
    /// stopping at `InvalidHeader` on version.
    fn guest_response_bytes(request_id: u64, out: &mut [u8]) -> usize {
        let payload = ShutdownGuestResponsePayload {
            mode: ShutdownMode::Graceful,
            reason_code: 0xD0,
        }
        .encode()
        .unwrap();
        let mut stored = [0u8; MAX_GCP_PAYLOAD_LEN];
        stored[..payload.len()].copy_from_slice(&payload);
        let response = InboundResponse {
            request_id,
            message_type: MessageType::ShutdownGuest,
            status: crate::guest_control::wire::StatusCode::OK,
            payload_len: payload.len() as u8,
            payload: stored,
        };
        encode_response_frame(&response, EPOCH, V11, out).unwrap()
    }

    /// Wire bytes of a guest `HEARTBEAT` telemetry event at the
    /// session's selected version.
    fn guest_heartbeat_bytes(sequence: u64, out: &mut [u8]) -> usize {
        let payload = HeartbeatPayload {
            sequence,
            guest_logical_tick: 1000 + sequence,
            last_health_sequence: 0,
        }
        .encode()
        .unwrap();
        encode_event_frame(MessageType::Heartbeat, EPOCH, &payload, V11, out).unwrap()
    }

    #[test]
    fn channel_post_ready_frames_are_classified_and_accounted() {
        // The post-Ready data surface at this seam: every ratified frame
        // is decoded, classified, counted — and now admitted or refused
        // by the bound ledger/tracker/monitor underneath the counters.
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_SERVICE_REGISTRY);
        let hello_len = channel.tx_pending();
        assert_eq!(channel.stats().frames, 1);

        // Direction-correct, feature-negotiated, correctly-stamped
        // request: classified, then *admitted* — the ledger retains a
        // record for it.
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0x1001, EPOCH, &mut req);
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().registry_requests, 1);
        assert_eq!(channel.stats().admitted_requests, 1);
        assert!(channel.inbound().get(0x1001).is_some());

        // Direction-correct, correctly-stamped response: classified,
        // then refused `OrphanResponse` — no outbound record exists for
        // the id (`send_request` never ran in this test).
        let mut resp = [0u8; 256];
        let pn = guest_response_bytes(0x1001, &mut resp);
        channel.feed_rx(&resp[..pn]);
        assert_eq!(channel.stats().registry_responses, 1);
        assert_eq!(channel.stats().admitted_responses, 0);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::OrphanResponse))
        );

        // A telemetry event: classified, then admitted by the monitor.
        let mut hb = [0u8; 256];
        let en = guest_heartbeat_bytes(1, &mut hb);
        channel.feed_rx(&hb[..en]);
        assert_eq!(channel.stats().registry_events, 1);
        assert_eq!(channel.stats().admitted_events, 1);

        // The classification verdict is structural — cross-checked
        // against `classify_inbound` on the same wire bytes.
        let decoded = Frame::decode(&req[..rn]).unwrap();
        assert!(matches!(
            crate::guest_control::adapter::classify_inbound(&decoded),
            Ok(crate::guest_control::adapter::InboundClass::Request(_))
        ));

        // Nothing dispatched: admission is not execution, and the
        // admitted request produced no ledger response — TX still holds
        // only the HELLO and the session stays Ready.
        let stats = channel.stats();
        assert_eq!(stats.frames, 4);
        assert_eq!(stats.negotiation_errors, 0);
        assert_eq!(stats.exec_dispatched, 0);
        assert_eq!(stats.admission_responses_sent, 0);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(channel.tx_pending(), hello_len);
    }

    #[test]
    fn channel_classification_is_structural_but_admission_is_semantic() {
        // The classify counter still records every structurally-valid
        // request — audit — while the bound ledger now owns the
        // semantic verdicts the registry rows declare:
        // `feature_dependencies` gating (`RequestError::
        // FeatureNotNegotiated`) and session-epoch binding
        // (`InvalidEpoch`). A `UNREGISTER_SERVICE` request, whose
        // registry row declares a `service_registry` dependency, is
        // refused on a session that never negotiated it; a frame
        // stamped on a foreign epoch is refused. Same shapes, same
        // classify count — the verdict changed owners.
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS);
        assert!(!channel
            .negotiation()
            .feature_negotiated(FEATURE_SERVICE_REGISTRY));
        let hello_len = channel.tx_pending();

        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0x2001, EPOCH, &mut req);
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().registry_requests, 1);
        assert_eq!(channel.stats().admitted_requests, 0);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::FeatureNotNegotiated))
        );

        // Same kind, stamped on a different epoch (guest claims epoch 9
        // against session epoch 7): the meta-epoch check precedes the
        // direction/feature checks — refused `InvalidEpoch`.
        let rn2 = guest_request_bytes(0x2002, EPOCH + 2, &mut req);
        channel.feed_rx(&req[..rn2]);
        assert_eq!(channel.stats().registry_requests, 2);
        assert_eq!(channel.stats().admission_refused, 2);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::InvalidEpoch))
        );

        // Same kind admitted where the feature IS negotiated — the
        // verdict rides the committed intersection, not the kind.
        let mut registered =
            ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_SERVICE_REGISTRY);
        let mut req2 = [0u8; 256];
        let rn3 = guest_request_bytes(0x2001, EPOCH, &mut req2);
        registered.feed_rx(&req2[..rn3]);
        assert_eq!(registered.stats().admitted_requests, 1);
        assert!(registered.inbound().get(0x2001).is_some());

        // Wrong direction: SHUTDOWN_GUEST is supervisor → guest only; a
        // guest-originated request of that kind is refused even with
        // BIDIRECTIONAL_REQUESTS committed (direction precedes the
        // feature check, which the kind would fail anyway).
        let payload = ShutdownGuestPayload {
            mode: ShutdownMode::Graceful,
            reason_code: 0xEE,
        }
        .encode()
        .unwrap();
        let mut dir = [0u8; 256];
        let dn = encode_request_frame(
            MessageType::ShutdownGuest,
            0x2002,
            EPOCH,
            &payload,
            V11,
            &mut dir,
        )
        .unwrap();
        channel.feed_rx(&dir[..dn]);
        assert_eq!(channel.stats().registry_requests, 3);
        assert_eq!(channel.stats().admission_refused, 3);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::WrongDirection))
        );

        assert_eq!(channel.stats().negotiation_errors, 0);
        // Refusals are silent on the wire: the verdict lives in
        // `last_admission_error`, not in fabricated TX bytes.
        assert_eq!(channel.tx_pending(), hello_len);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
    }

    #[test]
    fn channel_corrupt_frame_is_stream_rejected_and_session_survives() {
        // Header-field tampering fails `Frame::decode` inside the stream
        // poll — `Rejected` is counted, the marker skipped, and the
        // channel keeps its session.
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS);
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0x3001, EPOCH, &mut req);

        // Reserved header field (wire offset 18) flipped nonzero.
        let mut bad = req;
        bad[18] = 0x01;
        channel.feed_rx(&bad[..rn]);
        assert_eq!(channel.stats().stream_rejected, 1);
        assert_eq!(channel.stats().frames, 1); // the HELLO only
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);

        // Declared total_len shrunk by one byte: the header/payload
        // length agreement fails inside `Frame::decode` (a *grown*
        // declaration only makes the decoder wait for bytes that never
        // come — length-prefixed streams cannot call that corrupt).
        let mut bad2 = req;
        let total = u32::from_le_bytes(bad2[12..16].try_into().unwrap()) - 1;
        bad2[12..16].copy_from_slice(&total.to_le_bytes());
        channel.feed_rx(&bad2[..rn]);
        assert_eq!(channel.stats().stream_rejected, 2);
        assert_eq!(channel.stats().frames, 1);

        // The stream resynced past both corruptions: a clean frame
        // still classifies (and is refused for the unnegotiated
        // registry feature — the audit counter is the point here).
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().registry_requests, 1);
        assert_eq!(channel.stats().frames, 2);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::FeatureNotNegotiated))
        );
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
    }

    #[test]
    fn channel_oversized_and_giant_declared_lengths_are_skipped() {
        // Declared lengths above the channel buffer are skipped as
        // `oversized`; declarations above `MAX_MESSAGE_LEN` are insane
        // and resync past the marker — neither reaches `Frame::decode`.
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS);
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0x4001, EPOCH, &mut req);
        let resyncs_before = channel.stream_stats().resyncs;

        // total_len = 9000: legal per registry (< MAX_MESSAGE_LEN) but
        // above CHANNEL_RX_CAPACITY — skipped, counted oversized.
        let mut big = req;
        big[12..16].copy_from_slice(&9000u32.to_le_bytes());
        channel.feed_rx(&big[..rn]);
        assert_eq!(channel.stream_stats().oversized, 1);
        assert_eq!(channel.stats().stream_rejected, 0);
        // +2: the marker skip counts one resync, and dropping the
        // leftover garbage bytes counts another.
        assert_eq!(channel.stream_stats().resyncs, resyncs_before + 2);

        // total_len = 200_000 > MAX_MESSAGE_LEN: insane — resync only,
        // not an oversized count.
        let mut giant = req;
        giant[12..16].copy_from_slice(&200_000u32.to_le_bytes());
        channel.feed_rx(&giant[..rn]);
        assert_eq!(channel.stream_stats().oversized, 1);
        assert_eq!(channel.stream_stats().resyncs, resyncs_before + 4);
        assert_eq!(channel.stats().stream_rejected, 0);

        // The channel survived; a clean frame still classifies.
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().registry_requests, 1);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
    }

    #[test]
    fn channel_duplicate_orphan_and_stale_frames_meet_their_verdicts() {
        // The classify counters still audit every frame the wire
        // carried — but dedup, orphan-correlation, and sequence
        // ordering are now real verdicts: the ledger recognizes the
        // byte-identical retransmission, the tracker refuses the
        // uncorrelated response, the monitor floors the reordered
        // heartbeat.
        let mut channel = ready_channel(
            FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_SERVICE_REGISTRY,
        );
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0x5001, EPOCH, &mut req);
        channel.feed_rx(&req[..rn]);
        channel.feed_rx(&req[..rn]); // byte-identical retransmission
        assert_eq!(channel.stats().registry_requests, 2);
        assert_eq!(channel.stats().admitted_requests, 1);
        assert_eq!(channel.stats().duplicate_requests, 1);
        // The duplicate replayed nothing: the parked request has no
        // retained response yet.
        assert_eq!(channel.stats().admission_responses_sent, 0);
        // Still one ledger record — the retransmission was recognized,
        // not recounted.
        assert!(channel.inbound().get(0x5001).is_some());

        // Same id, different payload → `RequestConflict`, refused.
        let mut conflict = [0u8; 256];
        let cn = {
            let payload = UnregisterServicePayload {
                service_id: ServiceId::new(0x515).unwrap(),
                registration_key: ServiceRegistrationKey::new(0xCAFE_0002).unwrap(),
                reason_code: 8,
            }
            .encode()
            .unwrap();
            encode_request_frame(
                MessageType::UnregisterService,
                0x5001,
                EPOCH,
                &payload,
                V11,
                &mut conflict,
            )
            .unwrap()
        };
        channel.feed_rx(&conflict[..cn]);
        assert_eq!(channel.stats().registry_requests, 3);
        assert_eq!(channel.stats().admitted_requests, 1);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::RequestConflict))
        );

        // A response correlated to a request this channel never sent —
        // the outbound tracker is bound now, and there is no record:
        // `OrphanResponse`, refused, counted.
        let mut resp = [0u8; 256];
        let pn = guest_response_bytes(0xBEEF, &mut resp);
        channel.feed_rx(&resp[..pn]);
        assert_eq!(channel.stats().registry_responses, 1);
        assert_eq!(channel.stats().admitted_responses, 0);
        assert_eq!(channel.stats().admission_refused, 2);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::OrphanResponse))
        );
        assert!(channel.outbound().get(0xBEEF).is_none());

        // Heartbeat sequence 9 then 4 — the monitor keeps the floor:
        // 9 is admitted with new content, 4 is `Stale` (safely ignored,
        // not a refusal, not a recount).
        let mut hb = [0u8; 256];
        let h9 = guest_heartbeat_bytes(9, &mut hb);
        channel.feed_rx(&hb[..h9]);
        let h4 = guest_heartbeat_bytes(4, &mut hb);
        channel.feed_rx(&hb[..h4]);
        assert_eq!(channel.stats().registry_events, 2);
        assert_eq!(channel.stats().admitted_events, 1);
        assert_eq!(channel.stats().stale_events, 1);
        assert_eq!(channel.stats().admission_refused, 2);

        // Byte-identical heartbeat retransmission → `DuplicateIdentical`.
        let h9b = guest_heartbeat_bytes(9, &mut hb);
        channel.feed_rx(&hb[..h9b]);
        assert_eq!(channel.stats().registry_events, 3);
        assert_eq!(channel.stats().duplicate_events, 1);
        assert_eq!(channel.stats().admitted_events, 1);

        assert_eq!(channel.stats().negotiation_errors, 0);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
    }

    #[test]
    fn channel_registry_payload_schema_is_an_admission_verdict() {
        // VGCP v1 frames carry no CRC: `Frame::decode` stays structural
        // — header lengths, flags, reserved-zero fields — but the
        // *payload* now meets a consumer: `admit_request` runs the
        // kind's schema decoder and a corruption is the ledger's
        // `InvalidPayload` verdict, refused with the reason retained.
        // The frame is still counted at classify — audit — the verdict
        // is new. (Extension classification under `gcp-exec` decodes
        // payloads at its own seam — see
        // `channel_exec_payload_corruption_is_an_exec_error`.)
        let mut channel = ready_channel(
            FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_SERVICE_REGISTRY,
        );
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0xA001, EPOCH, &mut req);

        // Corrupt inside the payload (base header is 64 B): zeroing the
        // registration key makes the payload schema-invalid — the frame
        // itself stays structurally valid.
        req[64 + 8..64 + 16].copy_from_slice(&[0u8; 8]);
        assert!(Frame::decode(&req[..rn]).is_ok());
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().registry_requests, 1);
        assert_eq!(channel.stats().admitted_requests, 0);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(channel.stats().stream_rejected, 0);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::InvalidPayload(
                crate::guest_control::wire::PayloadError::InvalidRegistrationKey
            )))
        );

        // Proof the corruption is real: the schema decoder rejects the
        // same bytes — the verdict the ledger now reports.
        assert_eq!(
            UnregisterServicePayload::decode(&req[64..rn]),
            Err(crate::guest_control::wire::PayloadError::InvalidRegistrationKey)
        );
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
    }

    #[test]
    fn channel_ready_session_ignores_negotiation_deadline() {
        // The armed deadline bounds the HELLO exchange only — a `Ready`
        // session's lifetime is the transport's, so ticks far past the
        // deadline are inert.
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.tick(TIMEOUT + 5000);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(channel.stats().negotiation_errors, 0);
        channel.tick(u64::MAX - 1);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(channel.stats().negotiation_errors, 0);
    }

    #[test]
    fn channel_shutdown_request_is_refused_and_never_closes_the_channel() {
        // A `SHUTDOWN_GUEST` *request* arriving guest→host is the wrong
        // direction for the kind (registry: supervisor→guest) — the
        // ledger now owns that `WrongDirection` refusal. And the point
        // is stronger than direction: no inbound wire kind can close
        // this channel — refusal is a verdict, not a teardown. Only
        // the transport owner's `fail()` ends the session.
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS);
        let tx_before = channel.tx_pending();
        let payload = ShutdownGuestPayload {
            mode: ShutdownMode::Graceful,
            reason_code: 0x5D01,
        }
        .encode()
        .unwrap();
        let mut out = [0u8; 256];
        let n = encode_request_frame(
            MessageType::ShutdownGuest,
            0x7001,
            EPOCH,
            &payload,
            V10,
            &mut out,
        )
        .unwrap();
        channel.feed_rx(&out[..n]);
        assert_eq!(channel.stats().registry_requests, 1);
        assert_eq!(channel.stats().admitted_requests, 0);
        assert_eq!(channel.stats().admission_refused, 1);
        // The direction check precedes the version check inside the
        // ledger — the V10 stamp never gets to matter.
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::WrongDirection))
        );
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel
            .negotiation()
            .feature_negotiated(FEATURE_BIDIRECTIONAL_REQUESTS));
        // Refusals fabricate no bytes: the verdict lives in
        // `last_admission_error`, TX is untouched.
        assert_eq!(channel.tx_pending(), tx_before);
    }

    #[test]
    fn channel_frames_after_fail_are_counted_and_refused_inactive() {
        // `fail()` closes the negotiation terminally AND drops the
        // admission binding — the handshake falls to `Reconnecting`,
        // in-flight records terminalize. Inbound ratified frames are
        // still decoded and counted (the audit trail records what the
        // wire did), but the admission layer refuses each one
        // `Inactive`: fail-closed, nothing reaches a dead machine.
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.fail();
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        assert_eq!(channel.negotiation().negotiated_features(), 0);
        assert!(!channel.admission_bound());
        assert_eq!(channel.handshake().state(), HandshakeState::Reconnecting);

        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0x8001, EPOCH, &mut req);
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().registry_requests, 1);
        assert_eq!(channel.stats().admitted_requests, 0);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Inactive)
        );

        // A HELLO to the dead machine is a negotiation error, not a
        // resurrection (hello_accepted stays at the setup HELLO's one);
        // `arm` refuses outright.
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.stats().negotiation_errors, 1);
        assert_eq!(channel.stats().hello_accepted, 1);
        assert_eq!(
            channel.arm(0),
            Err(ChannelError::Adapter(AdapterError::Negotiation(
                NegotiationError::InvalidTransition
            )))
        );
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
    }

    #[test]
    fn channel_pre_ready_request_is_classified_and_refused_inactive() {
        // A data frame before `Ready` is decoded and counted like any
        // other structurally-valid frame — audit — then refused
        // `Inactive`: with no operational binding there is nothing to
        // admit it into. The refusal poisons nothing: the negotiation
        // commits normally when the peer HELLO finally arrives. For
        // extension kinds the pre-Ready verdict is louder — the
        // on-wire INVALID_STATE refusal covered below.
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        assert!(!channel.admission_bound());

        // Even in `Init` — before the local HELLO exists — the frame
        // is counted and refused; the negotiation is untouched.
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0x9001, EPOCH, &mut req);
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().registry_requests, 1);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Inactive)
        );
        assert_eq!(channel.negotiation().state(), NegotiationState::Init);
        assert_eq!(channel.stats().negotiation_errors, 0);
        assert_eq!(channel.tx_pending(), 0);

        // During `HelloSent` the same holds; the exchange then commits
        // normally — the early bytes neither helped nor hurt it — and
        // the `Ready` commit binds admission.
        channel.arm(0).unwrap();
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().registry_requests, 2);
        assert_eq!(channel.stats().admission_refused, 2);
        assert_eq!(channel.negotiation().state(), NegotiationState::HelloSent);
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(channel.stats().ready_commits, 1);
        assert_eq!(channel.stats().negotiation_errors, 0);
        assert!(channel.admission_bound());
    }

    #[test]
    fn channel_cancel_request_gets_a_ledger_response_on_the_wire() {
        // The first ratified request/response round trip on this seam:
        // a `CANCEL_REQUEST` against a parked ledger record produces a
        // real `CancelResponsePayload` — encoded by the ledger, queued
        // on TX at the session's selected version. Refusals stay
        // silent; ledger-produced answers are bytes.
        let mut channel =
            ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_SERVICE_REGISTRY);
        let hello_len = channel.tx_pending();

        // Park a request in the ledger.
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0xA1, EPOCH, &mut req);
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().admitted_requests, 1);
        assert_eq!(channel.tx_pending(), hello_len);

        // Cancel it — the payload pins the target's fingerprint, so the
        // ledger can prove the cancellation names the exact request.
        let target_payload = UnregisterServicePayload {
            service_id: ServiceId::new(0x515).unwrap(),
            registration_key: ServiceRegistrationKey::new(0xCAFE_0001).unwrap(),
            reason_code: 7,
        }
        .encode()
        .unwrap();
        let cancel = CancelRequestPayload {
            target_request_id: 0xA1,
            target_message_type: MessageType::UnregisterService,
            reason_code: 0xC1,
            target_fingerprint: request_fingerprint(
                MessageType::UnregisterService,
                &target_payload,
            ),
        }
        .encode()
        .unwrap();
        let mut cbuf = [0u8; 256];
        let cn = encode_request_frame(
            MessageType::CancelRequest,
            0xC1,
            EPOCH,
            &cancel,
            V11,
            &mut cbuf,
        )
        .unwrap();
        channel.feed_rx(&cbuf[..cn]);
        assert_eq!(channel.stats().admitted_requests, 2);
        assert_eq!(channel.stats().admission_refused, 0);
        assert_eq!(channel.stats().admission_responses_sent, 1);
        assert!(channel.tx_pending() > hello_len);

        // The queued frame is a RESPONSE-flagged CancelRequest answer
        // for correlation id 0xC1 reporting `Accepted` on target 0xA1 —
        // and it is stamped at the session's selected version.
        let mut tx = [0u8; 512];
        let tn = drain_tx(&mut channel, &mut tx);
        let response = Frame::decode(&tx[hello_len..tn]).unwrap();
        assert!(response.header.flags.contains(Flags::RESPONSE));
        assert_eq!(response.header.request_id, 0xC1);
        assert_eq!(
            response.header.message_type,
            MessageType::CancelRequest as u16
        );
        assert_eq!(
            response.header.status,
            crate::guest_control::wire::StatusCode::OK
        );
        let result = CancelResponsePayload::decode(response.payload).unwrap();
        assert_eq!(result.target_request_id, 0xA1);
        assert_eq!(result.result, CancelResult::Accepted);

        // Byte-identical retransmission of the cancel: the ledger
        // recognizes the duplicate and *replays* the retained response —
        // idempotent delivery, the counter stays at one record.
        channel.feed_rx(&cbuf[..cn]);
        assert_eq!(channel.stats().duplicate_requests, 1);
        assert_eq!(channel.stats().admitted_requests, 2);
        assert_eq!(channel.stats().admission_responses_sent, 2);
        let tn2 = drain_tx(&mut channel, &mut tx);
        assert_eq!(tn2, tn - hello_len);
        assert_eq!(
            Frame::decode(&tx[..tn2]).unwrap().header.request_id,
            0xC1
        );
    }

    // ─── Host → guest emit seam (send_request) ──────────────────────
    //
    // `send_request` is the emit half the admission seam lacked: the
    // channel prepares a retained `OutboundRequest` through the
    // tracker (its own direction/feature/kind/schema verdicts),
    // serializes it with `encode_request` at the selected version,
    // queues the frame on TX, and drives the record to `Pending`.
    // From there a peer response carrying the allocated request id is
    // the tracker's own verdict — `Accepted`, `DuplicateIdentical`,
    // `LateResponse` — while an id that was never sent stays
    // `OrphanResponse`. Sends are refused `Inactive` until the binding
    // exists and after it dies.

    /// Schema-encoded `SHUTDOWN_GUEST` body matching the response the
    /// `guest_response_bytes` helper fabricates (the response must
    /// echo the request's mode + reason_code to correlate).
    fn shutdown_request_payload() -> [u8; 16] {
        ShutdownGuestPayload {
            mode: ShutdownMode::Graceful,
            reason_code: 0xD0,
        }
        .encode()
        .unwrap()
    }

    #[test]
    fn channel_send_request_emits_wire_frame_and_response_admits() {
        // send → response round trip, host-originated for the first
        // time on this seam: the emitted bytes are a real request
        // frame on TX, the record is live, and the correlated guest
        // response ADMITS — `Accepted`, record completed.
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS);
        let hello_len = channel.tx_pending();

        let payload = shutdown_request_payload();
        let id = channel
            .send_request(MessageType::ShutdownGuest, &payload, 1_000)
            .unwrap();
        assert_eq!(channel.stats().sent_requests, 1);
        assert_eq!(channel.stats().send_refused, 0);

        // The queued bytes are exactly one request frame after the
        // HELLO: right kind, the allocated id, session epoch, no
        // flags, the selected version, byte-identical payload.
        let mut tx = [0u8; 512];
        let total = drain_tx(&mut channel, &mut tx);
        let frame = Frame::decode(&tx[hello_len..total]).unwrap();
        assert_eq!(frame.header.message_type, MessageType::ShutdownGuest as u16);
        assert_eq!(frame.header.request_id, id);
        assert_eq!(frame.header.epoch, EPOCH);
        assert_eq!(frame.header.flags, Flags::empty());
        assert_eq!((frame.header.major, frame.header.minor), (1, 1));
        assert_eq!(frame.payload, &payload[..]);

        // The retained record is live and awaiting the response.
        let record = channel.outbound().get(id).unwrap();
        assert_eq!(record.state, OutboundRequestState::Pending);
        assert_eq!(record.kind, MessageType::ShutdownGuest);
        assert_eq!(record.epoch, EPOCH);

        // The peer's response — echoing the request fields as the
        // shutdown schema requires — is admitted `Accepted`.
        let mut resp = [0u8; 256];
        let rn = guest_response_bytes(id, &mut resp);
        channel.feed_rx(&resp[..rn]);
        assert_eq!(channel.stats().registry_responses, 1);
        assert_eq!(channel.stats().admitted_responses, 1);
        assert_eq!(channel.stats().admission_refused, 0);
        let record = channel.outbound().get(id).unwrap();
        assert_eq!(
            record.state,
            OutboundRequestState::Completed(crate::guest_control::wire::StatusCode::OK)
        );
    }

    #[test]
    fn channel_response_for_never_sent_id_is_still_orphan() {
        // Registered outbound records do not weaken correlation: a
        // response naming an id that was never sent is `OrphanResponse`
        // even while a real record is outstanding.
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS);
        let id = channel
            .send_request(
                MessageType::ShutdownGuest,
                &shutdown_request_payload(),
                1_000,
            )
            .unwrap();

        // Adjacent to the allocated id but never emitted.
        let mut resp = [0u8; 256];
        let rn = guest_response_bytes(id + 1, &mut resp);
        channel.feed_rx(&resp[..rn]);
        assert_eq!(channel.stats().registry_responses, 1);
        assert_eq!(channel.stats().admitted_responses, 0);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::OrphanResponse))
        );
        // The sent record is untouched — still pending.
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::Pending
        );
    }

    #[test]
    fn channel_send_request_before_ready_is_refused_inactive() {
        // Send is fail-closed on the binding, not just on the machine
        // state: no record is allocated, no bytes are queued, and the
        // refusal is retained exactly like an inbound verdict.
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        let payload = shutdown_request_payload();
        assert_eq!(
            channel.send_request(MessageType::ShutdownGuest, &payload, 1_000),
            Err(ChannelError::Admission(AdmissionError::Inactive))
        );
        assert_eq!(channel.stats().send_refused, 1);
        assert_eq!(channel.stats().sent_requests, 0);
        assert_eq!(channel.tx_pending(), 0);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Inactive)
        );
        assert!(channel.outbound().get(1).is_none());

        // Still refused while the HELLO exchange is in flight.
        channel.arm(0).unwrap();
        let tx_len = channel.tx_pending();
        assert_eq!(
            channel.send_request(MessageType::ShutdownGuest, &payload, 1_000),
            Err(ChannelError::Admission(AdmissionError::Inactive))
        );
        assert_eq!(channel.stats().send_refused, 2);
        assert_eq!(channel.tx_pending(), tx_len); // nothing added

        // And refused again once the session dies post-Ready.
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        assert!(channel.admission_bound());
        channel.fail();
        assert_eq!(
            channel.send_request(MessageType::ShutdownGuest, &payload, 1_000),
            Err(ChannelError::Admission(AdmissionError::Inactive))
        );
        assert_eq!(channel.stats().send_refused, 3);
    }

    #[test]
    fn channel_send_request_passes_through_the_trackers_verdicts() {
        // No parallel admission logic on the emit side either: a kind
        // the supervisor may not originate is the tracker's
        // `WrongDirection` — refused before a record is allocated —
        // and a schema-invalid body for a sendable kind is its
        // `InvalidPayload`. Nothing reaches TX.
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_SERVICE_REGISTRY);
        let tx_len = channel.tx_pending();
        let payload = UnregisterServicePayload {
            service_id: ServiceId::new(0x515).unwrap(),
            registration_key: ServiceRegistrationKey::new(0xCAFE_0001).unwrap(),
            reason_code: 7,
        }
        .encode()
        .unwrap();
        assert_eq!(
            channel.send_request(MessageType::UnregisterService, &payload, 1_000),
            Err(ChannelError::Admission(AdmissionError::Request(
                RequestError::WrongDirection
            )))
        );
        assert_eq!(channel.stats().send_refused, 1);
        assert_eq!(channel.stats().sent_requests, 0);
        assert_eq!(channel.tx_pending(), tx_len);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::WrongDirection))
        );

        // Wrong byte count for the shutdown schema → InvalidPayload.
        assert!(matches!(
            channel.send_request(MessageType::ShutdownGuest, &[0xFF; 4], 1_000),
            Err(ChannelError::Admission(AdmissionError::Request(
                RequestError::InvalidPayload(_)
            )))
        ));
        assert_eq!(channel.stats().send_refused, 2);
        assert_eq!(channel.tx_pending(), tx_len);
    }

    #[test]
    fn channel_send_duplicate_payloads_allocate_distinct_outstanding() {
        // Duplicate outstanding: two sends carrying byte-identical
        // schema bytes allocate distinct live records — correlation is
        // by request id, never by content. Each response binds to its
        // own record, and replays meet the tracker's own verdicts.
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS);
        let payload = shutdown_request_payload();
        let a = channel
            .send_request(MessageType::ShutdownGuest, &payload, 1_000)
            .unwrap();
        let b = channel
            .send_request(MessageType::ShutdownGuest, &payload, 1_000)
            .unwrap();
        assert_ne!(a, b);
        assert_eq!(channel.stats().sent_requests, 2);
        assert_eq!(
            channel.outbound().get(a).unwrap().state,
            OutboundRequestState::Pending
        );
        assert_eq!(
            channel.outbound().get(b).unwrap().state,
            OutboundRequestState::Pending
        );

        // Responses may arrive out of order — each admits on its own id.
        let mut resp = [0u8; 256];
        let rb = guest_response_bytes(b, &mut resp);
        channel.feed_rx(&resp[..rb]);
        let ra = guest_response_bytes(a, &mut resp);
        channel.feed_rx(&resp[..ra]);
        assert_eq!(channel.stats().admitted_responses, 2);
        assert_eq!(channel.stats().admission_refused, 0);
        assert_eq!(
            channel.outbound().get(b).unwrap().state,
            OutboundRequestState::Completed(crate::guest_control::wire::StatusCode::OK)
        );

        // A byte-identical replay of A's response is the tracker's
        // `DuplicateIdentical` — idempotent, not a re-admission.
        channel.feed_rx(&resp[..ra]);
        assert_eq!(channel.stats().duplicate_responses, 1);
        assert_eq!(channel.stats().admitted_responses, 2);

        // A *conflicting* replay against completed B (same id and kind,
        // different status) is refused `ConflictingResponse`.
        let sp = ShutdownGuestResponsePayload {
            mode: ShutdownMode::Graceful,
            reason_code: 0xD0,
        }
        .encode()
        .unwrap();
        let mut stored = [0u8; MAX_GCP_PAYLOAD_LEN];
        stored[..sp.len()].copy_from_slice(&sp);
        let conflicting = InboundResponse {
            request_id: b,
            message_type: MessageType::ShutdownGuest,
            status: crate::guest_control::wire::StatusCode::CANCELLED,
            payload_len: sp.len() as u8,
            payload: stored,
        };
        let mut conf = [0u8; 256];
        let cn = encode_response_frame(&conflicting, EPOCH, V11, &mut conf).unwrap();
        channel.feed_rx(&conf[..cn]);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::ConflictingResponse))
        );
    }

    #[test]
    fn channel_send_request_deadline_expires_on_tick() {
        // The response deadline rides the same logical clock as the
        // negotiation deadline: `tick` at the boundary expires the
        // live record (`Pending → OutcomeUnknown`), and a response
        // arriving afterwards is the tracker's `LateResponse` —
        // recorded on the record, never re-admitted.
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS);
        let id = channel
            .send_request(MessageType::ShutdownGuest, &shutdown_request_payload(), 60)
            .unwrap();

        channel.tick(59);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::Pending
        );
        channel.tick(60);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::OutcomeUnknown
        );

        // The late response is recorded (status lands on the record)
        // but it is not a fresh completion.
        let mut resp = [0u8; 256];
        let rn = guest_response_bytes(id, &mut resp);
        channel.feed_rx(&resp[..rn]);
        assert_eq!(channel.stats().registry_responses, 1);
        assert_eq!(channel.stats().admitted_responses, 0);
        assert_eq!(channel.stats().late_responses, 1);
        assert_eq!(channel.stats().admission_refused, 0);
        let record = channel.outbound().get(id).unwrap();
        assert_eq!(record.state, OutboundRequestState::OutcomeUnknown);
        assert_eq!(
            record.response_status,
            Some(crate::guest_control::wire::StatusCode::OK)
        );

        // A send whose deadline already elapsed on the caller clock is
        // refused `InvalidDeadline` at send time — the tracker's own
        // verdict, fail-closed before a record is retained.
        assert_eq!(
            channel.send_request(MessageType::ShutdownGuest, &shutdown_request_payload(), 60),
            Err(ChannelError::Admission(AdmissionError::Request(
                RequestError::InvalidDeadline
            )))
        );
    }

    #[test]
    fn channel_send_request_truncated_by_tx_queue_is_not_sent() {
        // A send the TX queue cannot hold is a fragment on the wire —
        // never a valid frame to the peer. The channel terminalizes
        // the record `NotSent` and refuses `TransportLost`: no live
        // record may correlate a response to bytes never delivered.
        let mut channel =
            GuestChannel::<256, 100>::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT)
                .unwrap();
        channel.arm(0).unwrap(); // 120 B HELLO into a 100 B queue — full
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        assert!(channel.admission_bound());
        assert_eq!(channel.tx_pending(), 100);

        let send = channel.send_request(
            MessageType::ShutdownGuest,
            &shutdown_request_payload(),
            1_000,
        );
        assert_eq!(
            send,
            Err(ChannelError::Admission(AdmissionError::Request(
                RequestError::TransportLost
            )))
        );
        assert_eq!(channel.stats().sent_requests, 0);
        assert_eq!(channel.stats().send_refused, 1);
        // The whole frame dropped; the record exists but is terminal —
        // a response to it is refused `InvalidTransition`, not admitted.
        assert_eq!(channel.stats().tx_dropped, 20 + 80);
        assert_eq!(
            channel.outbound().get(1).unwrap().state,
            OutboundRequestState::NotSent
        );
        let mut resp = [0u8; 256];
        let rn = guest_response_bytes(1, &mut resp);
        channel.feed_rx(&resp[..rn]);
        assert_eq!(channel.stats().admitted_responses, 0);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::InvalidTransition))
        );
    }

    #[test]
    fn channel_telemetry_conflicting_duplicate_is_refused() {
        // The monitor owns sequence-integrity verdicts: the same
        // sequence number carrying different content is not a duplicate
        // and not progress — `ConflictingDuplicate`, refused.
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS);
        let mut hb = [0u8; 128];
        let h1 = guest_heartbeat_bytes(7, &mut hb);
        channel.feed_rx(&hb[..h1]);
        assert_eq!(channel.stats().admitted_events, 1);

        // Same sequence, different guest logical tick → conflict.
        let payload = HeartbeatPayload {
            sequence: 7,
            guest_logical_tick: 9999,
            last_health_sequence: 0,
        }
        .encode()
        .unwrap();
        let n = encode_event_frame(MessageType::Heartbeat, EPOCH, &payload, V11, &mut hb).unwrap();
        channel.feed_rx(&hb[..n]);
        assert_eq!(channel.stats().registry_events, 2);
        assert_eq!(channel.stats().admitted_events, 1);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Telemetry(
                TelemetryError::ConflictingDuplicate
            ))
        );
    }

    #[test]
    fn channel_guest_side_role_stays_unbound_and_refuses() {
        // A channel armed with a guest-local HELLO can still complete
        // the capability exchange (`Ready` commits shared bits), but
        // the admission layer cannot self-select a version — the
        // guest-side `NEGOTIATE_VERSION` receive path is not wired at
        // this seam — so `bind` fails closed and every ratified frame
        // is refused `Inactive`.
        let mut local = local_hello(FEATURE_BIDIRECTIONAL_REQUESTS);
        local.role = Role::GuestAgent;
        let mut peer = peer_hello(FEATURE_BIDIRECTIONAL_REQUESTS);
        peer.role = Role::Supervisor;
        let mut channel: GuestChannel = GuestChannel::new(local, TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let mut out = [0u8; 256];
        let n = encode_hello(&peer, &mut out).unwrap();
        channel.feed_rx(&out[..n]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(!channel.admission_bound());
        assert_eq!(channel.handshake().state(), HandshakeState::HelloExchanged);

        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0xB1, EPOCH, &mut req);
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().registry_requests, 1);
        assert_eq!(channel.stats().admitted_requests, 0);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Inactive)
        );
    }

    /// Under `gcp-exec` the exec seam performs the channel's only real
    /// request/response round trip: every admitted `EXEC_COMMAND` queues
    /// exactly one ENOSYS result on TX, in request order.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_exec_round_trips_answer_in_request_order() {
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC);
        let mut cmd = [0u8; 256];
        let a = exec_command_bytes(0xAA01, &mut cmd);
        channel.feed_rx(&cmd[..a]);
        let b = exec_command_bytes(0xBB02, &mut cmd);
        channel.feed_rx(&cmd[..b]);
        assert_eq!(channel.stats().exec_dispatched, 2);

        // TX = HELLO, then result 0xAA01, then result 0xBB02 — each
        // sliced by its own header total_len (LE at offset 12).
        let mut tx = [0u8; 1024];
        let total = drain_tx(&mut channel, &mut tx);
        let hello_len = u32::from_le_bytes(tx[12..16].try_into().unwrap()) as usize;
        let first_len =
            u32::from_le_bytes(tx[hello_len + 12..hello_len + 16].try_into().unwrap()) as usize;
        let first = Frame::decode(&tx[hello_len..hello_len + first_len]).unwrap();
        assert_eq!(first.header.request_id, 0xAA01);
        assert_eq!(first.header.status, StatusCode::OK);
        let second = Frame::decode(&tx[hello_len + first_len..total]).unwrap();
        assert_eq!(second.header.request_id, 0xBB02);
        assert_eq!(second.header.status, StatusCode::OK);
    }

    /// The stub answers every well-formed admitted command — request-id
    /// dedup is the ledger's `DuplicateRequest` verdict, unbound here.
    /// A byte-identical retransmission produces a second on-wire result.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_exec_duplicate_request_id_is_answered_again() {
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC);
        let mut cmd = [0u8; 256];
        let cn = exec_command_bytes(0xD00D, &mut cmd);
        channel.feed_rx(&cmd[..cn]);
        channel.feed_rx(&cmd[..cn]); // byte-identical retransmission
        assert_eq!(channel.stats().exec_dispatched, 2);

        let mut tx = [0u8; 1024];
        let total = drain_tx(&mut channel, &mut tx);
        let hello_len = u32::from_le_bytes(tx[12..16].try_into().unwrap()) as usize;
        let first_len =
            u32::from_le_bytes(tx[hello_len + 12..hello_len + 16].try_into().unwrap()) as usize;
        let first = Frame::decode(&tx[hello_len..hello_len + first_len]).unwrap();
        let second = Frame::decode(&tx[hello_len + first_len..total]).unwrap();
        assert_eq!(first.header.request_id, 0xD00D);
        assert_eq!(second.header.request_id, 0xD00D);
    }

    /// Contrast with ratified kinds: extension classification decodes
    /// the payload (`ExecCommand::decode`) at this seam — a corrupted
    /// command head is an exec error, not a counted admission.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_exec_payload_corruption_is_an_exec_error() {
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC);
        let mut cmd = [0u8; 256];
        let cn = exec_command_bytes(0xB001, &mut cmd);
        // Zero the exec_token (payload starts at offset 64): the
        // command-head validator refuses a zero token.
        cmd[64..72].copy_from_slice(&[0u8; 8]);
        channel.feed_rx(&cmd[..cn]);
        assert_eq!(channel.stats().exec_errors, 1);
        assert_eq!(channel.stats().exec_dispatched, 0);
        assert_eq!(channel.stats().registry_requests, 0);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
    }

    /// Negotiating `guest_exec` adds the extension surface; ratified
    /// kinds still classify through the registry counters — the two
    /// surfaces coexist on one wire.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_registry_frame_on_exec_session_still_classifies() {
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC);
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0xE001, EPOCH, &mut req);
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().registry_requests, 1);
        assert_eq!(channel.stats().exec_observed, 0);
        assert_eq!(channel.stats().exec_errors, 0);
        assert_eq!(channel.stats().exec_dispatched, 0);
    }

    // ─── Extension-frame refusal/admission on the wire ─────────────────

    /// Builds a raw `EXEC_COMMAND` request frame via the shipped header
    /// API (independent of `gcp-exec`: the kind is just a number here).
    #[cfg(feature = "gcp-exec")]
    fn exec_command_bytes(request_id: u64, out: &mut [u8]) -> usize {
        // Minimal well-formed argv payload: exec_token + flags + one arg.
        let args: [&[u8]; 1] = [b"/bin/true"];
        let spec = crate::gcp_exec::ExecCommandSpec {
            exec_token: 0xE0E0_0001,
            flags: crate::gcp_exec::EXEC_FLAG_STDOUT,
            timeout_ms: 1000,
            args: &args,
        };
        crate::guest_control::exec::encode_exec_command_frame(&spec, request_id, EPOCH, V10, out)
            .unwrap()
    }

    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_pre_ready_exec_request_gets_invalid_state_on_wire() {
        // Decision (proposal §6): a well-formed EXEC_COMMAND request
        // arriving before the feature is committed gets an on-wire
        // INVALID_STATE refusal, not silence.
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let mut cmd = [0u8; 256];
        let cn = exec_command_bytes(0x1234, &mut cmd);
        channel.feed_rx(&cmd[..cn]);
        // Refused: nothing dispatched, one INVALID_STATE queued.
        assert_eq!(channel.stats().exec_dispatched, 0);
        assert_eq!(channel.stats().refusal_frames_sent, 1);
        assert_eq!(channel.stats().refused_silent, 0);
        let mut tx = [0u8; 256];
        let total = drain_tx(&mut channel, &mut tx);
        // TX holds two frames back-to-back; the first frame's length is
        // the header's total_len field (LE at offset 12 — same wire
        // offset the StreamDecoder reads).
        let hello_len = u32::from_le_bytes(tx[12..16].try_into().unwrap()) as usize;
        let hello = Frame::decode(&tx[..hello_len]).unwrap();
        assert_eq!(hello.header.total_len as usize, hello_len);
        let refusal = Frame::decode(&tx[hello_len..total]).unwrap();
        assert_eq!(
            refusal.header.message_type,
            crate::gcp_exec::EXEC_COMMAND_TYPE
        );
        assert_eq!(
            refusal.header.flags.bits(),
            Flags::EXTENSION | Flags::RESPONSE | Flags::ACK
        );
        assert_eq!(refusal.header.request_id, 0x1234);
        assert_eq!(refusal.header.status, StatusCode::INVALID_STATE);
        assert!(refusal.payload.is_empty());
    }

    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_exec_output_pre_ready_is_silent_refusal() {
        // EXEC_OUTPUT is an event — no response shape exists to carry a
        // refusal, so it is refused adapter-side and counted.
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let mut out = [0u8; 256];
        let flags = Flags::from_bits(Flags::EXTENSION | Flags::EVENT).unwrap();
        let header = Header::new_with_extension_for_version(
            V10,
            crate::gcp_exec::EXEC_OUTPUT_TYPE,
            flags,
            0,
            EPOCH,
            0,
            StatusCode::OK,
            0,
            16,
        )
        .unwrap();
        let n = encode_frame(header, &[], &[0u8; 16], &mut out).unwrap();
        channel.feed_rx(&out[..n]);
        assert_eq!(channel.stats().refused_silent, 1);
        assert_eq!(channel.stats().refusal_frames_sent, 0);
        assert_eq!(channel.stats().frames, 1);
    }

    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_post_ready_exec_admitted_and_stub_answers() {
        // Both sides advertise guest_exec → committed → EXEC_COMMAND is
        // admitted and the ENOSYS stub result goes on the wire.
        let mut channel: GuestChannel = GuestChannel::new(
            local_hello(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC),
            TIMEOUT,
        )
        .unwrap();
        channel.arm(0).unwrap();
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.negotiation().feature_negotiated(FEATURE_GUEST_EXEC));

        let mut cmd = [0u8; 256];
        let cn = exec_command_bytes(0x7777, &mut cmd);
        channel.feed_rx(&cmd[..cn]);
        assert_eq!(channel.stats().exec_dispatched, 1);
        assert_eq!(channel.stats().refusal_frames_sent, 0);

        // TX = HELLO frame then EXEC_COMMAND result frame; slice the
        // HELLO by its header total_len (LE at offset 12 on the wire).
        let mut tx = [0u8; 512];
        let total = drain_tx(&mut channel, &mut tx);
        let consumed = u32::from_le_bytes(tx[12..16].try_into().unwrap()) as usize;
        let hello = Frame::decode(&tx[..consumed]).unwrap();
        assert_eq!(hello.header.total_len as usize, consumed);
        let result = Frame::decode(&tx[consumed..total]).unwrap();
        assert_eq!(
            result.header.message_type,
            crate::gcp_exec::EXEC_COMMAND_TYPE
        );
        assert_eq!(result.header.status, StatusCode::OK);
        assert_eq!(result.header.request_id, 0x7777);
        let payload = crate::gcp_exec::ExecResultPayload::decode(result.payload).unwrap();
        assert_eq!(
            payload.term_reason,
            crate::gcp_exec::ExecTermReason::NotImplemented
        );
        assert_eq!(payload.errno, crate::gcp_exec::ERRNO_ENOSYS);
        assert_eq!(payload.exec_token, 0xE0E0_0001);
    }

    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_exec_refused_when_peer_did_not_offer_bit() {
        // Session reaches Ready with only bidirectional_requests — the
        // exec bit was never committed, so a later EXEC_COMMAND still
        // gets INVALID_STATE.
        let mut channel: GuestChannel = GuestChannel::new(
            local_hello(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC),
            TIMEOUT,
        )
        .unwrap();
        channel.arm(0).unwrap();
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(!channel.negotiation().feature_negotiated(FEATURE_GUEST_EXEC));
        let mut cmd = [0u8; 256];
        let cn = exec_command_bytes(0x99, &mut cmd);
        channel.feed_rx(&cmd[..cn]);
        assert_eq!(channel.stats().refusal_frames_sent, 1);
        assert_eq!(channel.stats().exec_dispatched, 0);
    }

    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_exec_after_failed_session_is_refused() {
        // A contradictory HELLO fails the session; exec frames arriving
        // afterwards are refused (never admitted by a dead machine).
        let mut channel: GuestChannel = GuestChannel::new(
            local_hello(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC),
            TIMEOUT,
        )
        .unwrap();
        channel.arm(0).unwrap();
        channel.tick(0);
        // Peer HELLO with a stale epoch fails the machine closed.
        let mut bad_peer = peer_hello(FEATURE_GUEST_EXEC);
        bad_peer.epoch = EPOCH + 1; // future epoch → FutureEpoch, fail closed
        let mut buf = [0u8; 256];
        let n = encode_hello(&bad_peer, &mut buf).unwrap();
        channel.feed_rx(&buf[..n]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        let mut cmd = [0u8; 256];
        let cn = exec_command_bytes(0x42, &mut cmd);
        channel.feed_rx(&cmd[..cn]);
        assert_eq!(channel.stats().exec_dispatched, 0);
        assert_eq!(channel.stats().refusal_frames_sent, 1);
    }

    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_peer_cannot_force_unoffered_exec_bit() {
        // Feature-bit tampering at negotiation: the peer HELLO *does*
        // advertise guest_exec, but the local offer never included it —
        // the committed intersection must not contain the bit, and a
        // later EXEC_COMMAND still gets INVALID_STATE.
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let (hello, hn) =
            peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(
            channel.negotiation().negotiated_features(),
            FEATURE_BIDIRECTIONAL_REQUESTS
        );
        assert!(!channel
            .negotiation()
            .feature_negotiated(FEATURE_GUEST_EXEC));
        let mut cmd = [0u8; 256];
        let cn = exec_command_bytes(0x55, &mut cmd);
        channel.feed_rx(&cmd[..cn]);
        assert_eq!(channel.stats().refusal_frames_sent, 1);
        assert_eq!(channel.stats().exec_dispatched, 0);
    }

    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_exec_before_any_hello_is_refused() {
        // No half-open state: an EXEC_COMMAND arriving while the machine
        // is still `Init` (not even the local HELLO emitted) gets the
        // same deterministic INVALID_STATE refusal — nothing bypasses
        // the seam, and no HELLO is fabricated in response.
        let mut channel: GuestChannel = GuestChannel::new(
            local_hello(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC),
            TIMEOUT,
        )
        .unwrap();
        let mut cmd = [0u8; 256];
        let cn = exec_command_bytes(0x77, &mut cmd);
        channel.feed_rx(&cmd[..cn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Init);
        assert_eq!(channel.stats().exec_dispatched, 0);
        assert_eq!(channel.stats().refusal_frames_sent, 1);
        assert_eq!(channel.stats().ready_commits, 0);
        // And the refusal is a well-formed INVALID_STATE response.
        let mut tx = [0u8; 256];
        let total = drain_tx(&mut channel, &mut tx);
        let refusal = Frame::decode(&tx[..total]).unwrap();
        assert_eq!(refusal.header.status, StatusCode::INVALID_STATE);
        assert_eq!(refusal.header.request_id, 0x77);
        assert!(refusal.payload.is_empty());
    }

    // --- Lane-05 round-3: deferred exec carries the argv tail ---------

    /// Multi-arg variant of `exec_command_bytes`: `args[0]` is the
    /// program token, `args[1..]` the tail the deferred path re-joins
    /// with single spaces into `DeferredExec::args`.
    #[cfg(feature = "gcp-exec")]
    fn exec_command_bytes_with_args(
        request_id: u64,
        args: &[&[u8]],
        out: &mut [u8],
    ) -> usize {
        let spec = crate::gcp_exec::ExecCommandSpec {
            exec_token: 0xE0E0_0002,
            flags: crate::gcp_exec::EXEC_FLAG_STDOUT,
            timeout_ms: 1000,
            args,
        };
        crate::guest_control::exec::encode_exec_command_frame(
            &spec, request_id, EPOCH, V10, out,
        )
        .unwrap()
    }

    /// The parked command carries argv[0] plus the space-joined tail
    /// verbatim -- the shape the bridge copies into the exec mailbox
    /// and the agent stages for the child's argv page.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_deferred_exec_parks_joined_argv_tail() {
        let mut channel =
            ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC);
        channel.set_exec_deferred(true);
        let mut cmd = [0u8; 512];
        let args: [&[u8]; 3] = [b"/sbin/hello", b"foo", b"bar"];
        let cn = exec_command_bytes_with_args(0x5151, &args, &mut cmd);
        channel.feed_rx(&cmd[..cn]);
        assert_eq!(channel.stats().exec_dispatched, 1);

        let pending = channel.take_pending_exec().expect("command must be parked");
        assert_eq!(pending.request_id, 0x5151);
        assert_eq!(pending.exec_token, 0xE0E0_0002);
        assert_eq!(pending.timeout_ms, 1000);
        assert_eq!(&pending.argv0[..pending.argv0_len], b"/sbin/hello");
        assert_eq!(&pending.args[..pending.args_len], b"foo bar");
        // The park consumes the slot exactly once.
        assert!(channel.take_pending_exec().is_none());
    }

    /// A lone argv[0] parks an empty tail -- same shape a legacy
    /// no-args `run` produces (the child sees argv_len = 0).
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_deferred_exec_no_tail_parks_empty_args() {
        let mut channel =
            ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC);
        channel.set_exec_deferred(true);
        let mut cmd = [0u8; 512];
        let args: [&[u8]; 1] = [b"/sbin/spawn_exit"];
        let cn = exec_command_bytes_with_args(0x5152, &args, &mut cmd);
        channel.feed_rx(&cmd[..cn]);
        let pending = channel.take_pending_exec().expect("command must be parked");
        assert_eq!(pending.args_len, 0);
        assert_eq!(&pending.argv0[..pending.argv0_len], b"/sbin/spawn_exit");
    }

    /// Fail-closed bound: a schema-legal argv whose joined tail
    /// exceeds GCP_EXEC_ARGS_MAX (512 B) is refused
    /// LaunchDenied/E2BIG at park time -- never truncated into the
    /// mailbox, never reaching the agent.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_deferred_exec_oversize_tail_refused_e2big() {
        let mut channel =
            ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC);
        channel.set_exec_deferred(true);
        let mut cmd = [0u8; 1024];
        // 3 x 200 B args + 2 separators = 602 B joined > 512 B cap;
        // each arg is under the 256 B wire cap and the blob under
        // 4 KiB, so the frame passes schema validation and the
        // refusal names the executor bound specifically.
        let big = [b'x'; 200];
        let args: [&[u8]; 4] = [b"/sbin/hello", &big, &big, &big];
        let cn = exec_command_bytes_with_args(0x5153, &args, &mut cmd);
        channel.feed_rx(&cmd[..cn]);
        assert_eq!(channel.stats().exec_dispatched, 1);
        // Refused, never parked.
        assert!(channel.take_pending_exec().is_none());

        let mut tx = [0u8; 1024];
        let total = drain_tx(&mut channel, &mut tx);
        let hello_len =
            u32::from_le_bytes(tx[12..16].try_into().unwrap()) as usize;
        let result = Frame::decode(&tx[hello_len..total]).unwrap();
        assert_eq!(result.header.request_id, 0x5153);
        assert_eq!(result.header.status, StatusCode::OK);
        let payload =
            crate::gcp_exec::ExecResultPayload::decode(result.payload).unwrap();
        assert_eq!(
            payload.term_reason,
            crate::gcp_exec::ExecTermReason::LaunchDenied
        );
        assert_eq!(payload.errno, crate::gcp_exec::ERRNO_E2BIG);
        assert_eq!(payload.exec_token, 0xE0E0_0002);
    }

    /// The single-slot concurrency bound is unchanged by the args
    /// payload: a second command while one is parked is refused
    /// EAGAIN, tail or not.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_deferred_exec_second_command_still_eagain_with_args() {
        let mut channel =
            ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC);
        channel.set_exec_deferred(true);
        let mut cmd = [0u8; 512];
        let args: [&[u8]; 2] = [b"/sbin/hello", b"a"];
        let cn = exec_command_bytes_with_args(0x5154, &args, &mut cmd);
        channel.feed_rx(&cmd[..cn]);
        let cn2 = exec_command_bytes_with_args(0x5155, &args, &mut cmd);
        channel.feed_rx(&cmd[..cn2]);
        assert_eq!(channel.stats().exec_dispatched, 2);

        let pending = channel.take_pending_exec().expect("first parked");
        assert_eq!(pending.request_id, 0x5154);
        assert_eq!(&pending.args[..pending.args_len], b"a");

        let mut tx = [0u8; 1024];
        let total = drain_tx(&mut channel, &mut tx);
        let hello_len =
            u32::from_le_bytes(tx[12..16].try_into().unwrap()) as usize;
        let result = Frame::decode(&tx[hello_len..total]).unwrap();
        assert_eq!(result.header.request_id, 0x5155);
        let payload =
            crate::gcp_exec::ExecResultPayload::decode(result.payload).unwrap();
        assert_eq!(payload.errno, crate::gcp_exec::ERRNO_EAGAIN);
    }

    /// With `gcp-exec` off the bit itself is unknown: a peer HELLO
    /// advertising `FEATURE_GUEST_EXEC` fails bounded validation — the
    /// session can never commit a capability the build does not have.
    #[cfg(not(feature = "gcp-exec"))]
    #[test]
    fn channel_guest_exec_bit_is_unknown_without_feature() {
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let (tampered, tn) =
            tampered_feature_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC);
        channel.feed_rx(&tampered[..tn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::HelloSent);
        assert_eq!(channel.stats().negotiation_errors, 1);
        assert_eq!(
            channel.stats().last_negotiation_error,
            Some(crate::guest_control::adapter::AdapterError::Payload(
                crate::guest_control::wire::PayloadError::UnsupportedFeatures
            ))
        );
    }

    /// Same wire bytes, no `gcp-exec`: the exec kind is unknown — refused
    /// silently via `UnsupportedMessageType`, no response fabricated.
    #[cfg(not(feature = "gcp-exec"))]
    #[test]
    fn channel_exec_frame_is_unknown_kind_without_feature() {
        use crate::guest_control::wire::{encode_frame, Header, StatusCode};
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        let mut out = [0u8; 256];
        let flags = Flags::from_bits(Flags::EXTENSION).unwrap();
        let header = Header::new_with_extension_for_version(
            V10,
            0x8000,
            flags,
            0x1234,
            EPOCH,
            0,
            StatusCode::OK,
            0,
            16,
        )
        .unwrap();
        let n = encode_frame(header, &[], &[0u8; 16], &mut out).unwrap();
        let tx_before = channel.stats().tx_queued;
        channel.feed_rx(&out[..n]);
        assert_eq!(channel.stats().unsupported_kinds, 1);
        assert_eq!(channel.stats().refusal_frames_sent, 0);
        assert_eq!(channel.stats().refused_silent, 0);
        // Nothing was put on the wire.
        assert_eq!(channel.stats().tx_queued, tx_before);
    }

    // ─── End-to-end guest-peer loopback (guest-side mirror) ──────────
    //
    // Every test above scripts the peer's half of the wire by hand —
    // fabricated bytes, well-formed by construction. This section
    // closes the loop: `GuestPeer` mirrors the channel's own anatomy
    // on the guest side out of the same production machines — one
    // `StreamDecoder` (host → guest reassembly), one GCP-2 `Handshake`
    // on a `GuestAgent`-local HELLO, one `GuestControlPlane` (the
    // guest's inbound ledger, component/grant registries, and outbound
    // tracker), and one bounded guest → host TX FIFO. There is no Rust
    // crate for the guest side to reuse — the shipped counterpart is
    // the freestanding C agent (`kernel/payloads/linux/agent/
    // vgcp_agent.c`), which answers HELLO and probes EXEC_COMMAND
    // only — so the guest half of an end-to-end proof lives here.
    //
    // Binding mirrors `Admission::bind`'s contract exactly: the wire
    // negotiation at this seam is HELLO-only and no NEGOTIATE_VERSION
    // frame is ever emitted — the peer derives the same selection from
    // the same HELLOs. The guest-side machine path for that derivation
    // is `receive_negotiation` → `confirm_negotiation`
    // (`begin_negotiation` is supervisor-only); the selection names the
    // *recipient's* instance id + session nonce, so it is
    // field-identical to the one the host derived. The execution
    // policy is the cooperative guest: every admitted request runs its
    // canonical `prepare` → `commit` → `complete(OK)` lifecycle
    // (`SHUTDOWN_GUEST` uses its own path — its commit crosses the
    // session boundary), and whatever response the ledger retained —
    // success or canonical rejection — is what goes on the wire.

    /// Synthetic correlation id for the peer's locally-derived version
    /// selection — the same convention the channel uses host-side
    /// (`VERSION_SELECT_ID`); the value never reaches the wire.
    const PEER_SELECT_ID: u64 = 1;

    /// The ratified feature set the cooperative peer offers and
    /// requires: `GuestControlPlane::start_initial_epoch` brings up the
    /// component registry and grant registry alongside the ledgers, and
    /// each registry fails closed (`FeatureNotNegotiated`) unless its
    /// feature bit was negotiated — a real guest-agent constraint, not
    /// a test nicety. Callers pass only *additional* bits (extension
    /// space) to `bound_pair`.
    const PEER_BASE_FEATURES: u64 = SUPPORTED_FEATURES;

    /// Guest-side accounting — `ChannelStats` conventions at mirror
    /// fidelity: every decoded frame, every admission verdict, every
    /// emitted byte is counted, and the last refusal reason is
    /// retained the way `last_admission_error` retains it host-side.
    #[allow(dead_code)]
    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    struct GuestPeerStats {
        /// Complete frames decoded from host → guest bytes.
        frames: u64,
        /// Host HELLOs accepted by the session machine.
        hellos: u64,
        /// Session-machine rejections (contradictory/late HELLOs).
        negotiation_errors: u64,
        /// Frames rejected by the stream layer.
        stream_rejected: u64,
        /// Request frames classified.
        requests: u64,
        /// Requests the inbound ledger retained (`Accepted` or a
        /// pre-cancel tombstone hit).
        admitted: u64,
        /// Byte-identical request retransmissions — the ledger's
        /// `DuplicateIdentical`; each replays its retained response.
        duplicates: u64,
        /// Requests refused by admission verdicts (or refused
        /// fail-closed before binding), plus lifecycle failures inside
        /// `execute` — a mapped refusal still answers on the wire via
        /// the retained rejection response.
        refused: u64,
        /// Response frames queued on guest → host TX.
        responses_sent: u64,
        /// Response frames observed (host → guest responses — the
        /// direction this mirror never originates requests on).
        responses_seen: u64,
        /// Non-HELLO event frames observed.
        events: u64,
        /// Frames whose kind is unknown to this build.
        unsupported: u64,
        /// Classification failures on decoded frames.
        classify_errors: u64,
        /// Emit-path failures (encode failure or missing selection —
        /// unreachable on a bound session; counted, never silent).
        emit_errors: u64,
        /// Guest → host bytes dropped at the TX bound.
        tx_dropped: u64,
        /// The most recent admission/lifecycle refusal.
        last_error: Option<RequestError>,
    }

    /// Bounded guest → host FIFO — the peer's half of the channel's
    /// `TxQueue`, same discipline (bounded, drop-counted, a partial
    /// enqueue never corrupts what already fit).
    struct PeerTx {
        buf: [u8; CHANNEL_TX_CAPACITY],
        head: usize,
        len: usize,
    }

    impl PeerTx {
        const fn new() -> Self {
            Self {
                buf: [0; CHANNEL_TX_CAPACITY],
                head: 0,
                len: 0,
            }
        }

        const fn len(&self) -> usize {
            self.len
        }

        fn pop(&mut self) -> Option<u8> {
            if self.len == 0 {
                return None;
            }
            let byte = self.buf[self.head];
            self.head = (self.head + 1) % CHANNEL_TX_CAPACITY;
            self.len -= 1;
            Some(byte)
        }

        /// Queues `bytes` in order; returns how many tail bytes did not
        /// fit (counted by the caller as `tx_dropped`).
        fn enqueue(&mut self, bytes: &[u8]) -> usize {
            let mut dropped = 0;
            for &byte in bytes {
                if self.len == CHANNEL_TX_CAPACITY {
                    dropped += 1;
                } else {
                    let tail = (self.head + self.len) % CHANNEL_TX_CAPACITY;
                    self.buf[tail] = byte;
                    self.len += 1;
                }
            }
            dropped
        }
    }

    /// The guest-side mirror endpoint: real decoder, real GCP-2
    /// session machine, real guest control plane, bounded TX — the
    /// tests wire it TX-to-RX against a `GuestChannel`.
    struct GuestPeer {
        rx: StreamDecoder<CHANNEL_RX_CAPACITY>,
        session: Handshake,
        plane: GuestControlPlane,
        bound: bool,
        tx: PeerTx,
        stats: GuestPeerStats,
    }

    impl GuestPeer {
        /// Binds an endpoint to a guest-local HELLO; the session is
        /// transport-ready awaiting the supervisor HELLO — the C
        /// agent's own ordering: read first, reply after.
        fn new(local: HelloPayload) -> Self {
            let mut session = Handshake::new(local).unwrap();
            session.transport_ready().unwrap();
            Self {
                rx: StreamDecoder::new(),
                session,
                plane: GuestControlPlane::new(),
                bound: false,
                tx: PeerTx::new(),
                stats: GuestPeerStats::default(),
            }
        }

        /// Whether the peer bound — mirrors `admission_bound`.
        const fn bound(&self) -> bool {
            self.bound
        }

        /// The guest's GCP-2 session machine (read-only audit view).
        const fn session(&self) -> &Handshake {
            &self.session
        }

        /// The guest control plane — inbound ledger and component
        /// registry (read-only audit view).
        const fn plane(&self) -> &GuestControlPlane {
            &self.plane
        }

        /// Cumulative peer accounting.
        const fn stats(&self) -> GuestPeerStats {
            self.stats
        }

        /// Guest → host bytes still queued for the test to move.
        const fn tx_pending(&self) -> usize {
            self.tx.len()
        }

        /// Pops the next guest → host byte — the mirror of `pop_tx`.
        fn pop_tx(&mut self) -> Option<u8> {
            self.tx.pop()
        }

        /// Closes the session after a committed shutdown —
        /// `ShuttingDown` → `Closed` on the guest's own machine.
        fn close(&mut self) {
            let _ = self.session.close();
        }

        /// Transport loss on the guest's own machines: the session
        /// drops to `Reconnecting` (peer + selection cleared, the
        /// expected peer identity retained for the re-HELLO) and the
        /// plane terminalizes in-flight work — the mirror of the
        /// channel's `fail()`. Refusals are terminal states
        /// (`Closed`/`ShuttingDown`/`Incompatible`) the caller owns.
        fn disconnect(&mut self) {
            if self.session.disconnect().is_ok() {
                let _ = self.plane.on_disconnect(self.plane.inbound().epoch());
            }
            self.bound = false;
        }

        /// Re-arms the transport after a disconnect —
        /// `Reconnecting`/`ResetCommitted` → `TransportReady`,
        /// retaining the expected peer identity so only the same
        /// supervisor can re-bind. Refusals (terminal states) are
        /// absorbed; the caller asserts the state it needs.
        fn reconnect(&mut self) {
            let _ = self.session.transport_ready();
        }

        /// Commits the supervisor's epoch reset on the guest's own
        /// machines: `Operational → ResetProposed → ResetCommitted →
        /// transport_ready`, then drops the plane's old binding so the
        /// re-HELLO at the new epoch binds through `start_new_epoch`.
        /// The payload binds to the guest's own instance — exactly
        /// what the supervisor's `propose_reset` would have put on the
        /// wire.
        fn commit_epoch_reset(&mut self, request_id: u64, new_epoch: u64) {
            let local = self.session.local_hello();
            let payload = ResetEpochPayload {
                new_epoch,
                peer_instance_id: local.instance_id,
                session_nonce: local.session_nonce,
            };
            self.session.receive_reset(request_id, payload).unwrap();
            self.session.commit_reset_ack_sent(request_id).unwrap();
            let _ = self.plane.on_disconnect(self.plane.inbound().epoch());
            self.session.transport_ready().unwrap();
            self.bound = false;
        }

        /// Feeds host → guest transport bytes — the mirror of
        /// `feed_rx`: decode, route, answer. Never fails; every outcome
        /// lands in `stats`.
        fn feed_rx(&mut self, bytes: &[u8]) {
            self.rx.push(bytes);
            loop {
                match self.rx.poll() {
                    StreamPoll::NeedMore => break,
                    StreamPoll::Rejected(_) => {
                        self.stats.stream_rejected += 1;
                    }
                    StreamPoll::Ready => {
                        {
                            // `frame` borrows only `self.rx`; every
                            // consumer touches disjoint fields.
                            let Some(frame) = self.rx.frame() else {
                                break;
                            };
                            self.stats.frames += 1;
                            Self::route_frame(
                                &mut self.session,
                                &mut self.plane,
                                &mut self.bound,
                                &mut self.tx,
                                &mut self.stats,
                                &frame,
                            );
                        }
                        self.rx.consume();
                    }
                }
            }
        }

        /// Routes one decoded host → guest frame: a HELLO through the
        /// session machine (then answer ours and bind), a request
        /// through the guest control plane, anything else observed and
        /// counted — the mirror of `GuestChannel::route_frame`.
        fn route_frame(
            session: &mut Handshake,
            plane: &mut GuestControlPlane,
            bound: &mut bool,
            tx: &mut PeerTx,
            stats: &mut GuestPeerStats,
            frame: &Frame<'_>,
        ) {
            match classify_inbound(frame) {
                Ok(InboundClass::Event(meta))
                    if meta.message_type == MessageType::Hello =>
                {
                    let Ok(hello) = HelloPayload::decode(frame.payload) else {
                        stats.classify_errors += 1;
                        return;
                    };
                    match session.receive_hello(hello) {
                        Ok(HelloDisposition::Accepted) => {
                            stats.hellos += 1;
                            // Answer with the local HELLO — legal
                            // exactly once (RemoteHelloReceived →
                            // HelloExchanged) — then bind.
                            if let Ok(local) = session.local_hello_to_send() {
                                let mut out = [0u8; 256];
                                match encode_hello(&local, &mut out) {
                                    Ok(len) => {
                                        stats.tx_dropped +=
                                            tx.enqueue(&out[..len]) as u64;
                                    }
                                    Err(_) => stats.emit_errors += 1,
                                }
                            }
                            Self::bind(session, plane, bound);
                        }
                        Ok(HelloDisposition::DuplicateIdentical) => {}
                        Err(_) => stats.negotiation_errors += 1,
                    }
                }
                Ok(InboundClass::Request(meta)) => {
                    stats.requests += 1;
                    if !*bound {
                        // The host admission layer's own rule, mirrored:
                        // nothing is admitted before the binding exists.
                        stats.refused += 1;
                        stats.last_error = Some(RequestError::InvalidState);
                        return;
                    }
                    match plane.admit_request(session, meta, frame.payload) {
                        Ok(admission) => {
                            match admission.disposition {
                                RequestDisposition::DuplicateIdentical => {
                                    stats.duplicates += 1;
                                }
                                _ => stats.admitted += 1,
                            }
                            // Admission-produced answers (cancel
                            // results, tombstone hits) and duplicate
                            // replays emit the retained response.
                            if let Some(response) = admission.response {
                                Self::emit_response(session, tx, &response, stats);
                            }
                            if let Some(token) = admission.token() {
                                Self::execute(session, plane, tx, token, stats);
                            }
                        }
                        Err(error) => {
                            stats.refused += 1;
                            stats.last_error = Some(error);
                        }
                    }
                }
                Ok(InboundClass::Response(_)) => stats.responses_seen += 1,
                Ok(InboundClass::Event(_)) => stats.events += 1,
                Err(AdapterError::UnsupportedMessageType(_)) => {
                    stats.unsupported += 1;
                }
                Err(_) => stats.classify_errors += 1,
            }
        }

        /// Mirrors `Admission::bind`: `HelloExchanged` → `Operational`
        /// via the locally-derived selection, committed through the
        /// guest-side machine path (`receive_negotiation` →
        /// `confirm_negotiation` — `begin_negotiation` refuses a
        /// non-supervisor local role). Any gap leaves `bound` false —
        /// fail-closed, like the host layer.
        fn bind(session: &mut Handshake, plane: &mut GuestControlPlane, bound: &mut bool) {
            if *bound || session.state() != HandshakeState::HelloExchanged {
                return;
            }
            let local = session.local_hello();
            let Some(peer) = session.peer_hello() else {
                return;
            };
            let Ok(version) = select_version(
                local.versions,
                local.minimum_acceptable,
                peer.versions,
                peer.minimum_acceptable,
            ) else {
                return;
            };
            // Field-identical to the supervisor's `begin_negotiation`
            // product: the highest common version, the feature
            // intersection at 1.1+, bound to the endpoint whose HELLO
            // is being selected — the guest's instance id + nonce.
            let selection = VersionSelectionPayload {
                version,
                features: if version.minor >= 1 {
                    local.features & peer.features & SUPPORTED_FEATURES
                } else {
                    0
                },
                peer_instance_id: local.instance_id,
                session_nonce: local.session_nonce,
            };
            if session
                .receive_negotiation(PEER_SELECT_ID, selection)
                .is_err()
            {
                return;
            }
            if session
                .confirm_negotiation(PEER_SELECT_ID, selection)
                .is_err()
            {
                return;
            }
            // The ledger's bound epoch picks the entry point: a fresh
            // plane starts its first epoch, a re-HELLO at the same
            // epoch resumes the retained session, and a committed
            // reset binds the strictly newer epoch — clearing every
            // record, tombstone, and registry the old session held.
            *bound = if plane.inbound().epoch() == 0 {
                plane.start_initial_epoch(session).is_ok()
            } else if plane.inbound().epoch() == session.epoch() {
                plane.resume_same_epoch(session).is_ok()
            } else {
                plane.start_new_epoch(session).is_ok()
            };
        }

        /// The mirror's execution policy — the cooperative guest: an
        /// admitted request runs its canonical lifecycle (prepare →
        /// commit → complete OK) and the retained response is emitted.
        /// `SHUTDOWN_GUEST` uses its own path — its commit crosses the
        /// session boundary (`Operational` → `ShuttingDown`). A
        /// lifecycle failure emits whatever rejection the ledger
        /// retained; a record with no retained response stays silent.
        fn execute(
            session: &mut Handshake,
            plane: &mut GuestControlPlane,
            tx: &mut PeerTx,
            token: AdmittedRequestToken,
            stats: &mut GuestPeerStats,
        ) {
            let id = token.key().request_id();
            let response = execute_admitted(session, plane, token);
            match response {
                Ok(response) => Self::emit_response(session, tx, &response, stats),
                Err(error) => {
                    stats.refused += 1;
                    stats.last_error = Some(error);
                    if let Some(retained) = plane
                        .inbound()
                        .get(id)
                        .and_then(|record| record.response())
                    {
                        Self::emit_response(session, tx, &retained, stats);
                    }
                }
            }
        }

        /// Encodes a ledger-produced response onto guest → host TX at
        /// the session's epoch and selected version — exactly what the
        /// host's `apply_response` correlation requires (RESPONSE|ACK,
        /// matching kind, request id, epoch, version).
        fn emit_response(
            session: &Handshake,
            tx: &mut PeerTx,
            response: &InboundResponse,
            stats: &mut GuestPeerStats,
        ) {
            let Some(version) = session.selected_version() else {
                // `bound` implies `Operational` implies a selection —
                // unreachable; counted, never silently dropped.
                stats.emit_errors += 1;
                return;
            };
            let mut out = [0u8; 256];
            match encode_response_frame(response, session.epoch(), version, &mut out) {
                Ok(len) => {
                    stats.tx_dropped += tx.enqueue(&out[..len]) as u64;
                    stats.responses_sent += 1;
                }
                Err(_) => stats.emit_errors += 1,
            }
        }
    }

    /// The cooperative lifecycle, factored out of `GuestPeer::execute`
    /// so the borrow stays linear: `SHUTDOWN_GUEST` commits through
    /// the session boundary (`Operational` → `ShuttingDown`); every
    /// other admitted kind runs prepare → commit → complete(OK).
    fn execute_admitted(
        session: &mut Handshake,
        plane: &mut GuestControlPlane,
        token: AdmittedRequestToken,
    ) -> Result<InboundResponse, RequestError> {
        if token.message_type() == MessageType::ShutdownGuest {
            plane.prepare_shutdown(token)?;
            plane.commit_shutdown(session, token)?;
            plane.complete_shutdown(token, StatusCode::OK)
        } else {
            plane.prepare(token)?;
            plane.commit(token)?;
            plane.complete(token, StatusCode::OK)
        }
    }

    /// Drains the peer's guest → host TX into `buf`; returns the
    /// drained length — the mirror of `drain_tx`.
    fn drain_peer_tx(peer: &mut GuestPeer, buf: &mut [u8]) -> usize {
        let mut len = 0;
        while let Some(b) = peer.pop_tx() {
            buf[len] = b;
            len += 1;
        }
        len
    }

    /// Runs the HELLO exchange between a fresh channel and a fresh
    /// peer over real wire bytes — host `arm` → guest decode → guest
    /// HELLO → host `Ready` — and asserts both sides committed the
    /// same operational binding. `extra_features` are offered on top of
    /// [`PEER_BASE_FEATURES`] by both ends (the guest control plane
    /// refuses to start without them). Returns the bound pair; the
    /// channel TX is empty afterwards (the HELLO moved), so later
    /// sends are the only bytes queued.
    fn bound_pair(extra_features: u64) -> (GuestChannel, GuestPeer) {
        bound_pair_at(EPOCH, extra_features)
    }

    /// `bound_pair` at an explicit session epoch — a new session
    /// numbers a new epoch; both ends agree on it through the same
    /// wire exchange.
    fn bound_pair_at(epoch: u64, extra_features: u64) -> (GuestChannel, GuestPeer) {
        let offered = PEER_BASE_FEATURES | extra_features;
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello_at(offered, epoch), TIMEOUT).unwrap();
        let mut peer = GuestPeer::new(peer_hello_at(offered, epoch));
        channel.arm(0).unwrap();

        let mut wire = [0u8; 1024];
        let n = drain_tx(&mut channel, &mut wire);
        peer.feed_rx(&wire[..n]);
        // The guest decoded the supervisor HELLO, answered with its
        // own, and committed the derived session — before the host saw
        // a single byte back.
        assert_eq!(peer.stats().hellos, 1);
        assert!(peer.bound());
        assert_eq!(peer.session().state(), HandshakeState::Operational);

        let n = drain_peer_tx(&mut peer, &mut wire);
        assert_eq!(peer.tx_pending(), 0);
        channel.feed_rx(&wire[..n]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.admission_bound());
        assert_eq!(channel.handshake().state(), HandshakeState::Operational);
        assert_eq!(channel.tx_pending(), 0);

        // The same operational session, seen from both ends: identical
        // epoch/version/features and mirrored instance + nonce binding
        // — the identity a response's request id correlates against.
        let host = channel.handshake().operational_binding().unwrap();
        let guest = peer.session().operational_binding().unwrap();
        assert_eq!(host.epoch(), guest.epoch());
        assert_eq!(host.selected_version(), guest.selected_version());
        assert_eq!(host.selected_features(), guest.selected_features());
        assert_eq!(host.local_instance_id(), guest.peer_instance_id());
        assert_eq!(host.peer_instance_id(), guest.local_instance_id());
        assert_eq!(host.local_session_nonce(), guest.peer_session_nonce());
        assert_eq!(host.peer_session_nonce(), guest.local_session_nonce());
        (channel, peer)
    }

    /// A `START_COMPONENT` request schema-encoded for `send_request`.
    fn start_component_bytes(component: u64, out: &mut [u8]) -> usize {
        let payload = StartComponentPayload {
            component_instance_id: ComponentInstanceId::new(component).unwrap(),
            component_type_id: ComponentTypeId::new([4; 16]).unwrap(),
            launch_profile_id: LaunchProfileId::new(11).unwrap(),
            start_flags: 0,
        }
        .encode()
        .unwrap();
        out[..payload.len()].copy_from_slice(&payload);
        payload.len()
    }

    /// The first complete request → response round trip through both
    /// trackers on real wire bytes: `send_request` emits through the
    /// host's outbound tracker, the guest's inbound ledger admits and
    /// executes it through its canonical commit points, and the
    /// retained response flows back through the host's inbound path —
    /// completing both ledgers on one correlation id.
    #[test]
    fn channel_guest_peer_round_trip_completes_both_ledgers() {
        let (mut channel, mut peer) =
            bound_pair(0);

        let mut payload = [0u8; 64];
        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        assert_eq!(channel.stats().sent_requests, 1);
        assert_eq!(channel.stats().send_refused, 0);

        // Hop 1 — host outbound tracker: a live `Pending` record keyed
        // on (epoch, supervisor, id); the guest side has never seen it.
        let record = channel.outbound().get(id).unwrap();
        assert_eq!(record.state, OutboundRequestState::Pending);
        assert_eq!(record.kind, MessageType::StartComponent);
        assert_eq!(record.epoch, EPOCH);
        assert_eq!(record.request_payload_bytes(), &payload[..plen]);
        assert!(peer.plane().inbound().get(id).is_none());

        // Hop 2 — host → guest on the wire, byte-at-a-time behind
        // console noise: the shape the COM1-shared UART delivers.
        let mut wire = [0u8; 512];
        let n = drain_tx(&mut channel, &mut wire);
        peer.feed_rx(b"[    9.1203] guest console noise\r\n");
        for &byte in &wire[..n] {
            peer.feed_rx(&[byte]);
        }
        assert_eq!(peer.stats().requests, 1);
        assert_eq!(peer.stats().admitted, 1);
        assert_eq!(peer.stats().refused, 0);
        assert_eq!(peer.stats().responses_sent, 1);
        assert!(peer.rx.stats().resyncs >= 1); // console text was resynced past

        // Hop 3 — guest inbound ledger: the record ran
        // Validated → Prepared → Committed → Completed(OK), its
        // canonical response is retained, and the component registry
        // crossed its commit points.
        let inbound = peer.plane().inbound().get(id).unwrap();
        assert_eq!(inbound.kind, MessageType::StartComponent);
        assert_eq!(inbound.state, InboundRequestState::Completed(StatusCode::OK));
        let retained = inbound.response().unwrap();
        assert_eq!(retained.request_id, id);
        assert_eq!(retained.status, StatusCode::OK);
        let component = peer
            .plane()
            .components()
            .get(ComponentInstanceId::new(9).unwrap())
            .unwrap();
        assert_eq!(component.state, ComponentRegistryState::Running);

        // Hop 4 — guest → host: the retained response, nothing else.
        assert!(peer.tx_pending() > 0);
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..n]);
        assert_eq!(channel.stats().registry_responses, 1);
        assert_eq!(channel.stats().admitted_responses, 1);
        assert_eq!(channel.stats().admission_refused, 0);

        // The host record completed with the exact payload the guest
        // ledger retained — the byte-level proof the response crossed.
        let record = channel.outbound().get(id).unwrap();
        assert_eq!(record.state, OutboundRequestState::Completed(StatusCode::OK));
        assert_eq!(record.response_status, Some(StatusCode::OK));
        assert_eq!(record.response_payload_bytes(), retained.payload_bytes());
        let decoded =
            crate::guest_control::wire::StartComponentResponsePayload::decode(
                record.response_payload_bytes(),
            )
            .unwrap();
        assert_eq!(
            decoded.component_instance_id,
            ComponentInstanceId::new(9).unwrap()
        );
        assert_eq!(decoded.state, crate::guest_control::wire::ComponentState::Running);
    }

    /// Two outstanding requests on one session: both emit, both cross,
    /// and the responses may arrive out of order — correlation is by
    /// request id inside the epoch+identity binding, never by wire
    /// order or content.
    #[test]
    fn channel_guest_peer_requests_correlate_out_of_order() {
        let (mut channel, mut peer) =
            bound_pair(0);

        let mut payload_a = [0u8; 64];
        let alen = start_component_bytes(9, &mut payload_a);
        let mut payload_b = [0u8; 64];
        let blen = start_component_bytes(10, &mut payload_b);
        let a = channel
            .send_request(MessageType::StartComponent, &payload_a[..alen], 1_000)
            .unwrap();
        let b = channel
            .send_request(MessageType::StartComponent, &payload_b[..blen], 1_000)
            .unwrap();
        assert_ne!(a, b);
        assert_eq!(channel.stats().sent_requests, 2);
        assert_eq!(
            channel.outbound().get(a).unwrap().state,
            OutboundRequestState::Pending
        );
        assert_eq!(
            channel.outbound().get(b).unwrap().state,
            OutboundRequestState::Pending
        );

        // Both requests cross in one byte stream — the decoder emits
        // both, each admitted on its own id.
        let mut wire = [0u8; 512];
        let n = drain_tx(&mut channel, &mut wire);
        peer.feed_rx(&wire[..n]);
        assert_eq!(peer.stats().requests, 2);
        assert_eq!(peer.stats().admitted, 2);
        assert_eq!(peer.stats().responses_sent, 2);
        assert_eq!(
            peer.plane().inbound().get(a).unwrap().state,
            InboundRequestState::Completed(StatusCode::OK)
        );
        assert_eq!(
            peer.plane().inbound().get(b).unwrap().state,
            InboundRequestState::Completed(StatusCode::OK)
        );
        assert_eq!(
            peer.plane()
                .components()
                .get(ComponentInstanceId::new(9).unwrap())
                .unwrap()
                .state,
            ComponentRegistryState::Running
        );
        assert_eq!(
            peer.plane()
                .components()
                .get(ComponentInstanceId::new(10).unwrap())
                .unwrap()
                .state,
            ComponentRegistryState::Running
        );

        // The responses cross in reverse wire order: B's answer first
        // — each lands on its own retained record anyway.
        let n = drain_peer_tx(&mut peer, &mut wire);
        let first_len = u32::from_le_bytes(wire[12..16].try_into().unwrap()) as usize;
        let first = Frame::decode(&wire[..first_len]).unwrap();
        assert_eq!(first.header.request_id, a);
        channel.feed_rx(&wire[first_len..n]);
        assert_eq!(channel.stats().admitted_responses, 1);
        channel.feed_rx(&wire[..first_len]);
        assert_eq!(channel.stats().admitted_responses, 2);
        assert_eq!(channel.stats().admission_refused, 0);
        assert_eq!(
            channel.outbound().get(a).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
        assert_eq!(
            channel.outbound().get(b).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
    }

    /// Duplicate handling end-to-end: a byte-identical retransmission
    /// of the request is the guest ledger's `DuplicateIdentical` and
    /// replays the retained response on the wire — and that replay is
    /// the host tracker's `DuplicateIdentical`, never a re-completion.
    /// Both ledgers' dedup verdicts, exercised by one resent frame.
    #[test]
    fn channel_guest_peer_duplicate_request_replays_response() {
        let (mut channel, mut peer) =
            bound_pair(0);

        let mut payload = [0u8; 64];
        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();

        // First crossing: keep the exact request bytes for the resend.
        let mut wire = [0u8; 512];
        let mut request = [0u8; 512];
        let n = drain_tx(&mut channel, &mut wire);
        request[..n].copy_from_slice(&wire[..n]);
        peer.feed_rx(&wire[..n]);
        let rn = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..rn]);
        assert_eq!(channel.stats().admitted_responses, 1);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );

        // Adapter retry: the identical request bytes arrive again
        // (e.g. a THR-write ambiguity on the UART model). The guest
        // ledger recognizes the resend and replays the retained
        // response — byte-identical on the wire.
        peer.feed_rx(&request[..n]);
        assert_eq!(peer.stats().requests, 2);
        assert_eq!(peer.stats().admitted, 1);
        assert_eq!(peer.stats().duplicates, 1);
        assert_eq!(peer.stats().responses_sent, 2);
        let rn2 = drain_peer_tx(&mut peer, &mut wire);
        assert_eq!(rn2, rn);

        // The replay meets the host tracker's terminal-record verdict:
        // counted a duplicate, never a second completion.
        channel.feed_rx(&wire[..rn2]);
        assert_eq!(channel.stats().registry_responses, 2);
        assert_eq!(channel.stats().duplicate_responses, 1);
        assert_eq!(channel.stats().admitted_responses, 1);
        assert_eq!(channel.stats().admission_refused, 0);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
        // And the guest ledger still holds exactly the one record —
        // the retransmission was recognized, not recounted.
        assert_eq!(
            peer.plane().inbound().get(id).unwrap().state,
            InboundRequestState::Completed(StatusCode::OK)
        );
    }

    /// Out-of-window rejection end-to-end: the guest's answer is
    /// perfectly formed — the host's response window has simply
    /// closed. `tick` past the deadline moves the record to its
    /// terminal `OutcomeUnknown`; the response that then crosses is
    /// the tracker's `LateResponse` — recorded on the record, never
    /// reopening it.
    #[test]
    fn channel_guest_peer_response_past_deadline_is_late() {
        let (mut channel, mut peer) =
            bound_pair(0);

        let mut payload = [0u8; 64];
        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 60)
            .unwrap();

        let mut wire = [0u8; 512];
        let n = drain_tx(&mut channel, &mut wire);
        peer.feed_rx(&wire[..n]);
        // The guest admitted and answered — the deadline is a
        // host-local bound the guest never sees.
        assert_eq!(peer.stats().responses_sent, 1);
        assert_eq!(
            peer.plane().inbound().get(id).unwrap().state,
            InboundRequestState::Completed(StatusCode::OK)
        );

        // The window closes before the answer crosses.
        channel.tick(60);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::OutcomeUnknown
        );

        let n = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..n]);
        assert_eq!(channel.stats().registry_responses, 1);
        assert_eq!(channel.stats().admitted_responses, 0);
        assert_eq!(channel.stats().late_responses, 1);
        assert_eq!(channel.stats().admission_refused, 0);
        let record = channel.outbound().get(id).unwrap();
        assert_eq!(record.state, OutboundRequestState::OutcomeUnknown);
        assert_eq!(record.response_status, Some(StatusCode::OK));
    }

    /// A refused request still round-trips: the guest's `prepare`
    /// fails semantically (stop a component that was never started),
    /// the ledger retains the canonical `UNKNOWN_HANDLE` rejection,
    /// and that rejection is the response on the wire — the host
    /// record completes with the refusal status rather than hanging.
    #[test]
    fn channel_guest_peer_refusal_response_crosses() {
        let (mut channel, mut peer) =
            bound_pair(0);

        let payload = StopComponentPayload {
            component_instance_id: ComponentInstanceId::new(9).unwrap(),
            mode: ShutdownMode::Graceful,
            reason_code: 3,
        }
        .encode()
        .unwrap();
        let id = channel
            .send_request(MessageType::StopComponent, &payload, 1_000)
            .unwrap();

        let mut wire = [0u8; 512];
        let n = drain_tx(&mut channel, &mut wire);
        peer.feed_rx(&wire[..n]);
        // Admitted (schema + direction + feature all pass), then
        // refused at the operation boundary: the component record
        // does not exist to stop.
        assert_eq!(peer.stats().admitted, 1);
        assert_eq!(peer.stats().refused, 1);
        assert_eq!(peer.stats().responses_sent, 1);
        let inbound = peer.plane().inbound().get(id).unwrap();
        assert_eq!(
            inbound.state,
            InboundRequestState::Rejected(StatusCode::UNKNOWN_HANDLE)
        );

        let n = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..n]);
        assert_eq!(channel.stats().admitted_responses, 1);
        assert_eq!(channel.stats().admission_refused, 0);
        let record = channel.outbound().get(id).unwrap();
        assert_eq!(
            record.state,
            OutboundRequestState::Completed(StatusCode::UNKNOWN_HANDLE)
        );
        assert_eq!(record.response_status, Some(StatusCode::UNKNOWN_HANDLE));
    }

    /// The terminal lifecycle round trip: `SHUTDOWN_GUEST` is
    /// admitted, its commit crosses the guest session boundary
    /// (`Operational` → `ShuttingDown`), the canonical echo response
    /// completes the host record, and the guest closes cleanly.
    #[test]
    fn channel_guest_peer_shutdown_round_trip_closes() {
        let (mut channel, mut peer) = bound_pair(0);

        let payload = shutdown_request_payload();
        let id = channel
            .send_request(MessageType::ShutdownGuest, &payload, 1_000)
            .unwrap();

        let mut wire = [0u8; 512];
        let n = drain_tx(&mut channel, &mut wire);
        peer.feed_rx(&wire[..n]);
        // The guest committed the shutdown before answering.
        assert_eq!(peer.session().state(), HandshakeState::ShuttingDown);
        assert_eq!(peer.stats().admitted, 1);
        assert_eq!(peer.stats().responses_sent, 1);
        assert_eq!(
            peer.plane().inbound().get(id).unwrap().state,
            InboundRequestState::Completed(StatusCode::OK)
        );

        let n = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..n]);
        assert_eq!(channel.stats().admitted_responses, 1);
        let record = channel.outbound().get(id).unwrap();
        assert_eq!(record.state, OutboundRequestState::Completed(StatusCode::OK));
        // The shutdown response echoes the request's mode + reason —
        // the correlation rule `response_payload_matches_request`
        // enforces — so the echoed bytes are the proof.
        let decoded =
            crate::guest_control::wire::ShutdownGuestResponsePayload::decode(
                record.response_payload_bytes(),
            )
            .unwrap();
        assert_eq!(decoded.mode, ShutdownMode::Graceful);
        assert_eq!(decoded.reason_code, 0xD0);

        // And the guest side closes its session cleanly — the full
        // lifecycle landed on the real machines.
        peer.close();
        assert_eq!(peer.session().state(), HandshakeState::Closed);
    }

    // ─── Real guest-agent bytes (lane05 linux-bridge /init) ────────────
    //
    // `fixtures/vgcp-hello-*.bin` are emitted by the agent's own C
    // encoder (`kernel/payloads/linux/agent/vgcp_agent.c` under
    // `-DVGCP_FIXTURE_MAIN`, regenerated by tools/build-linux-initramfs.sh
    // `--fixture-dir`), so these tests pin byte-exact agreement between
    // the guest-side speaker and the Rust decoder — not a Rust re-encode
    // of the same intent. The fixture HELLO carries the agent's real
    // constants: role=GuestAgent, versions 1.0..=1.1, epoch=1 (the SVM
    // GCP_SESSION_EPOCH), instance 0x4755455354414701, nonce
    // 0x4e4f4e4345000002, max_msg=8192, max_pending=16.

    /// Byte-exact HELLO from the checked-in (noexec) initramfs agent.
    const AGENT_HELLO_NOEXEC: &[u8] =
        include_bytes!("../fixtures/vgcp-hello-noexec.bin");
    /// Byte-exact HELLO the agent emits in `exec` mode (advertises the
    /// `guest_exec` draft bit 32).
    #[cfg(feature = "gcp-exec")]
    const AGENT_HELLO_EXEC: &[u8] =
        include_bytes!("../fixtures/vgcp-hello-exec.bin");
    /// Byte-exact `EXEC_COMMAND` the agent emits in exec/noexec modes
    /// (request id 0x1eafc001, token 0xa1e70001, argv "/sbin/vgcp-nop").
    const AGENT_EXEC_COMMAND: &[u8] =
        include_bytes!("../fixtures/vgcp-exec-command.bin");

    /// Local HELLO mirroring `svm_linux_supervisor_hello` — epoch 1 and
    /// the real supervisor identity fields, so the fixture's epoch echo
    /// lands on the exact session the SVM channel runs.
    fn svm_local_hello(features: u64) -> HelloPayload {
        HelloPayload {
            role: Role::Supervisor,
            versions: VersionRange::new(V10, Version { major: 1, minor: 1 }),
            minimum_acceptable: V10,
            epoch: 1, // GCP_SESSION_EPOCH in arch::x86_64::svm
            instance_id: 0x5645_5249_4449_4101, // GCP_SUPERVISOR_INSTANCE
            features,
            max_message_len: 8192, // CHANNEL_RX_CAPACITY
            max_pending_requests: 16,
            session_nonce: 0x4756_4d5f_4e4f_4e43, // GCP_SUPERVISOR_NONCE
        }
    }

    /// Feeds one byte at a time — the shape `SvmLinuxUart::write_thr`
    /// actually delivers to the channel (one `feed_rx` per THR exit).
    fn feed_bytes_bytewise(channel: &mut GuestChannel, bytes: &[u8]) {
        for &byte in bytes {
            channel.feed_rx(&[byte]);
        }
    }

    /// The real guest agent's HELLO, delivered byte-by-byte amid console
    /// noise exactly as the COM1 UART presents it, drives the channel to
    /// Ready with `bidirectional_requests` negotiated.
    #[test]
    fn channel_linux_guest_agent_hello_drives_ready() {
        let mut channel: GuestChannel =
            GuestChannel::new(svm_local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        let framed = channel.arm(10).unwrap();
        assert_eq!(channel.negotiation().state(), NegotiationState::HelloSent);
        assert_eq!(channel.tx_pending(), framed);

        // The supervisor HELLO the agent reads from ttyS0 is valid.
        let mut tx = [0u8; 256];
        let n = drain_tx(&mut channel, &mut tx);
        let host_hello = Frame::decode(&tx[..n]).unwrap();
        assert_eq!(
            host_hello.header.message_type,
            crate::guest_control::wire::MessageType::Hello as u16
        );
        let sent = HelloPayload::decode(host_hello.payload).unwrap();
        assert_eq!(sent.role, Role::Supervisor);
        assert_eq!(sent.epoch, 1);

        // Agent boot noise, then its exact HELLO bytes one at a time.
        feed_bytes_bytewise(
            &mut channel,
            b"[    0.0000] Run /init as init process\r\n\
              VeridianOS Linux guest init reached\r\n\
              [GCP] agent up mode=noexec\r\n",
        );
        feed_bytes_bytewise(&mut channel, AGENT_HELLO_NOEXEC);

        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(
            channel.negotiation().negotiated_features(),
            FEATURE_BIDIRECTIONAL_REQUESTS
        );
        let stats = channel.stats();
        assert_eq!(stats.hello_accepted, 1);
        assert_eq!(stats.ready_commits, 1);
        assert_eq!(stats.negotiation_errors, 0);
        assert_eq!(stats.frames, 1);
        // The accepted peer is really the agent: check identity fields
        // the negotiation committed.
        let peer = channel.negotiation().peer_hello().unwrap();
        assert_eq!(peer.role, Role::GuestAgent);
        assert_eq!(peer.epoch, 1);
        assert_eq!(peer.instance_id, 0x4755_4553_5441_4701);
        assert_eq!(peer.session_nonce, 0x4e4f_4e43_4500_0002);
    }

    /// Full noexec-mode agent session on a plain `guest-control` host:
    /// HELLO drives Ready; the agent's EXEC_COMMAND probe is then an
    /// unknown kind refused silently — no response bytes fabricated.
    #[cfg(not(feature = "gcp-exec"))]
    #[test]
    fn channel_linux_guest_agent_full_noexec_round_trip() {
        let mut channel: GuestChannel =
            GuestChannel::new(svm_local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(10).unwrap();
        feed_bytes_bytewise(&mut channel, AGENT_HELLO_NOEXEC);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);

        // The agent's exec probe is a well-formed extension frame whose
        // kind this build does not know: counted, silently refused.
        feed_bytes_bytewise(&mut channel, AGENT_EXEC_COMMAND);
        let stats = channel.stats();
        assert_eq!(stats.unsupported_kinds, 1);
        assert_eq!(stats.refusal_frames_sent, 0);
        assert_eq!(stats.refused_silent, 0);
        assert_eq!(stats.frames, 2);
        // TX still holds only the supervisor HELLO (nothing answered).
        assert_eq!(channel.tx_pending(), 120);
    }

    /// On a `gcp-exec` host the same noexec agent session negotiates only
    /// `bidirectional_requests`, so its EXEC_COMMAND probe earns the
    /// documented on-wire INVALID_STATE refusal (EXTENSION|RESPONSE|ACK,
    /// echoed request id, empty payload).
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_linux_guest_agent_noexec_probe_refused() {
        use crate::guest_control::wire::StatusCode;
        let mut channel: GuestChannel = GuestChannel::new(
            svm_local_hello(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC),
            TIMEOUT,
        )
        .unwrap();
        channel.arm(10).unwrap();
        feed_bytes_bytewise(&mut channel, AGENT_HELLO_NOEXEC);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(!channel
            .negotiation()
            .feature_negotiated(FEATURE_GUEST_EXEC));

        feed_bytes_bytewise(&mut channel, AGENT_EXEC_COMMAND);
        assert_eq!(channel.stats().refusal_frames_sent, 1);
        assert_eq!(channel.stats().exec_dispatched, 0);

        // TX = supervisor HELLO then the INVALID_STATE refusal.
        let mut tx = [0u8; 512];
        let total = drain_tx(&mut channel, &mut tx);
        let hello_len = u32::from_le_bytes(tx[12..16].try_into().unwrap()) as usize;
        let refusal = Frame::decode(&tx[hello_len..total]).unwrap();
        assert_eq!(refusal.header.message_type, 0x8000);
        assert_eq!(
            refusal.header.flags.bits(),
            Flags::EXTENSION | Flags::RESPONSE | Flags::ACK
        );
        assert_eq!(refusal.header.request_id, 0x1eaf_c001);
        assert_eq!(refusal.header.status, StatusCode::INVALID_STATE);
        assert!(refusal.payload.is_empty());
    }

    /// On a `gcp-exec` host the exec-mode agent negotiates `guest_exec`;
    /// its EXEC_COMMAND is admitted and the ENOSYS stub result answers.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_linux_guest_agent_exec_mode_dispatches() {
        let mut channel: GuestChannel = GuestChannel::new(
            svm_local_hello(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC),
            TIMEOUT,
        )
        .unwrap();
        channel.arm(10).unwrap();
        feed_bytes_bytewise(&mut channel, AGENT_HELLO_EXEC);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel
            .negotiation()
            .feature_negotiated(FEATURE_GUEST_EXEC));

        feed_bytes_bytewise(&mut channel, AGENT_EXEC_COMMAND);
        assert_eq!(channel.stats().exec_dispatched, 1);
        assert_eq!(channel.stats().exec_errors, 0);
    }

    // ─── Adversarial frames & ledger edge states ─────────────────────
    //
    // The round-trip tests above prove the happy path over real wire
    // bytes. This section attacks the same live path: the outbound
    // window filled to its bound, replays and contradictions injected
    // at *both* ledger hops, torn and patched frames mid-stream,
    // teardown with traffic still in flight, and the edges of the id /
    // sequence / deadline spaces. Every assertion is on the machines'
    // own counters and retained records — a refusal that never reached
    // a ledger cannot corrupt one, and a re-admission that did cannot
    // hide.

    /// Wire bytes of a `START_COMPONENT` response for `component` at a
    /// caller-chosen epoch — the direction-correct guest answer
    /// carrying the canonical post-commit state the tracker requires
    /// (`Running` on OK).
    fn component_response_bytes_at(
        request_id: u64,
        component: u64,
        epoch: u64,
        out: &mut [u8],
    ) -> usize {
        let payload = StartComponentResponsePayload {
            component_instance_id: ComponentInstanceId::new(component).unwrap(),
            state: ComponentState::Running,
            reason_code: 0,
        }
        .encode()
        .unwrap();
        let mut stored = [0u8; MAX_GCP_PAYLOAD_LEN];
        stored[..payload.len()].copy_from_slice(&payload);
        let response = InboundResponse {
            request_id,
            message_type: MessageType::StartComponent,
            status: StatusCode::OK,
            payload_len: payload.len() as u8,
            payload: stored,
        };
        encode_response_frame(&response, epoch, V11, out).unwrap()
    }

    /// Same at the session epoch — the common case.
    fn component_response_bytes(request_id: u64, component: u64, out: &mut [u8]) -> usize {
        component_response_bytes_at(request_id, component, EPOCH, out)
    }

    /// Wire bytes of a `HEARTBEAT` with an explicit guest logical tick —
    /// `guest_heartbeat_bytes` derives `tick = 1000 + sequence`, which
    /// overflows at the top of the sequence space this section probes.
    fn heartbeat_at(sequence: u64, guest_logical_tick: u64, out: &mut [u8]) -> usize {
        let payload = HeartbeatPayload {
            sequence,
            guest_logical_tick,
            last_health_sequence: 0,
        }
        .encode()
        .unwrap();
        encode_event_frame(MessageType::Heartbeat, EPOCH, &payload, V11, out).unwrap()
    }

    #[test]
    fn channel_outbound_window_full_refuses_bounded_not_wrap() {
        // The credit window is the tracker's fixed record table:
        // `MAX_OUTBOUND_RECORDS` live+terminal records, never evicted
        // inside an epoch. Fill every slot over real sends, then the
        // next send must meet the tracker's own bounded refusal — no
        // id reuse, no wrap to 0 or `u64::MAX`, no silent overwrite.
        let mut channel = ready_channel(SUPPORTED_FEATURES);
        let mut scratch = [0u8; 512];
        let mut payload = [0u8; 64];

        let mut ids = [0u64; MAX_OUTBOUND_RECORDS];
        for (index, slot) in ids.iter_mut().enumerate() {
            let plen = start_component_bytes(index as u64 + 1, &mut payload);
            *slot = channel
                .send_request(MessageType::StartComponent, &payload[..plen], 1_000_000)
                .unwrap();
            // Keep the 2 KiB TX queue out of the equation — the
            // tracker bound, not the transport bound, is under test.
            drain_tx(&mut channel, &mut scratch);
        }
        assert_eq!(
            channel.stats().sent_requests,
            MAX_OUTBOUND_RECORDS as u64
        );
        // Sequential, never wrapping: ids are exactly 1..=64 — 0 and
        // `u64::MAX` are structurally unreachable for the allocator.
        for (index, &id) in ids.iter().enumerate() {
            assert_eq!(id, index as u64 + 1);
            assert_eq!(
                channel.outbound().get(id).unwrap().state,
                OutboundRequestState::Pending
            );
        }
        assert!(channel
            .outbound()
            .get(MAX_OUTBOUND_RECORDS as u64 + 1)
            .is_none());

        // The 65th send is refused by the tracker itself — no record,
        // no id burned, no bytes queued. (`max_pending_requests` in
        // HELLO is an advertised hint; this table is the enforced
        // bound.)
        let plen = start_component_bytes(65, &mut payload);
        assert_eq!(
            channel.send_request(MessageType::StartComponent, &payload[..plen], 1_000_000),
            Err(ChannelError::Admission(AdmissionError::Request(
                RequestError::ResourceExhausted
            )))
        );
        assert_eq!(channel.stats().send_refused, 1);
        assert_eq!(
            channel.stats().sent_requests,
            MAX_OUTBOUND_RECORDS as u64
        );
        assert_eq!(channel.tx_pending(), 0);
        assert!(channel
            .outbound()
            .get(MAX_OUTBOUND_RECORDS as u64 + 1)
            .is_none());

        // Completion does not free the slot: terminal records are
        // retained for duplicate/conflict classification, so the
        // window stays full and id 1 is never re-issued this epoch.
        let mut resp = [0u8; 256];
        let rn = component_response_bytes(ids[0], 1, &mut resp);
        channel.feed_rx(&resp[..rn]);
        assert_eq!(channel.stats().admitted_responses, 1);
        assert_eq!(
            channel.outbound().get(ids[0]).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
        assert_eq!(
            channel.send_request(MessageType::StartComponent, &payload[..plen], 1_000_000),
            Err(ChannelError::Admission(AdmissionError::Request(
                RequestError::ResourceExhausted
            )))
        );
        assert_eq!(channel.stats().send_refused, 2);

        // The full window does not weaken correlation either: a
        // response for a still-live record admits normally.
        let rn = component_response_bytes(ids[1], 2, &mut resp);
        channel.feed_rx(&resp[..rn]);
        assert_eq!(channel.stats().admitted_responses, 2);
        assert_eq!(
            channel.outbound().get(ids[1]).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.admission_bound());
    }

    /// Sixty-four complete round trips fill the host tracker *and*
    /// the guest inbound ledger on the same wire bytes — then both
    /// machines refuse the next request at their own bound while
    /// byte-identical replays still classify on the saturated tables.
    #[test]
    fn channel_guest_peer_both_ledgers_fill_and_refuse_at_bounds() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];
        let mut payload = [0u8; 64];
        let mut first_request = [0u8; 256];
        let mut first_len = 0usize;

        for component in 1..=(MAX_OUTBOUND_RECORDS as u64) {
            let plen = start_component_bytes(component, &mut payload);
            let id = channel
                .send_request(MessageType::StartComponent, &payload[..plen], 1_000_000)
                .unwrap();
            // The allocator hands out dense ids — its only order.
            assert_eq!(id, component);
            let n = drain_tx(&mut channel, &mut wire);
            if component == 1 {
                first_request[..n].copy_from_slice(&wire[..n]);
                first_len = n;
            }
            peer.feed_rx(&wire[..n]);
            let n = drain_peer_tx(&mut peer, &mut wire);
            channel.feed_rx(&wire[..n]);
        }

        // Both bounds landed on real traffic: 64 host records all
        // `Completed(OK)`, 64 guest records all `Completed(OK)`, 64
        // components `Running`.
        assert_eq!(
            channel.stats().sent_requests,
            MAX_OUTBOUND_RECORDS as u64
        );
        assert_eq!(
            channel.stats().admitted_responses,
            MAX_OUTBOUND_RECORDS as u64
        );
        assert_eq!(peer.stats().admitted, MAX_INBOUND_RECORDS as u64);
        assert_eq!(peer.stats().refused, 0);
        for component in 1..=(MAX_INBOUND_RECORDS as u64) {
            assert_eq!(
                channel.outbound().get(component).unwrap().state,
                OutboundRequestState::Completed(StatusCode::OK)
            );
            assert_eq!(
                peer.plane().inbound().get(component).unwrap().state,
                InboundRequestState::Completed(StatusCode::OK)
            );
            assert_eq!(
                peer
                    .plane()
                    .components()
                    .get(ComponentInstanceId::new(component).unwrap())
                    .unwrap()
                    .state,
                ComponentRegistryState::Running
            );
        }

        // Host bound: the 65th send is refused before a record or an
        // id exists — terminal slots are never evicted inside an epoch.
        let plen = start_component_bytes(65, &mut payload);
        assert_eq!(
            channel.send_request(MessageType::StartComponent, &payload[..plen], 1_000_000),
            Err(ChannelError::Admission(AdmissionError::Request(
                RequestError::ResourceExhausted
            )))
        );
        assert_eq!(channel.stats().send_refused, 1);
        assert_eq!(channel.tx_pending(), 0);

        // Guest bound: a fabricated 65th request (the host allocator
        // can no longer issue one) is refused by the ledger's own
        // `first_free` — `ResourceExhausted`, no record retained.
        let mut req = [0u8; 256];
        let rn = encode_request_frame(
            MessageType::StartComponent,
            0xF00D,
            EPOCH,
            &payload[..plen],
            V11,
            &mut req,
        )
        .unwrap();
        peer.feed_rx(&req[..rn]);
        assert_eq!(peer.stats().refused, 1);
        assert_eq!(
            peer.stats().last_error,
            Some(RequestError::ResourceExhausted)
        );
        assert!(peer.plane().inbound().get(0xF00D).is_none());
        assert_eq!(peer.stats().admitted, MAX_INBOUND_RECORDS as u64);

        // Saturation does not weaken dedup: a byte-identical replay of
        // request 1 on the *full* ledger still hits `find_index` →
        // `DuplicateIdentical` → replays the retained response.
        peer.feed_rx(&first_request[..first_len]);
        assert_eq!(peer.stats().duplicates, 1);
        assert_eq!(peer.stats().admitted, MAX_INBOUND_RECORDS as u64);
        assert_eq!(
            peer.stats().responses_sent,
            MAX_OUTBOUND_RECORDS as u64 + 1
        );

        // The replayed response is the tracker's own
        // `DuplicateIdentical` — counted, never a re-completion.
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..n]);
        assert_eq!(
            channel.stats().admitted_responses,
            MAX_OUTBOUND_RECORDS as u64
        );
        assert_eq!(channel.stats().duplicate_responses, 1);
        assert_eq!(
            channel.outbound().get(1).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
    }

    /// Replay and contradiction injected at BOTH hops: the guest
    /// ledger refuses a same-id/different-payload re-admission and
    /// replays the byte-identical one; the host tracker refuses a
    /// conflicting terminal response and a kind-confused one, and
    /// counts byte-identical re-delivery `DuplicateIdentical` forever —
    /// terminal records are the audit anchor and never reopen.
    #[test]
    fn channel_guest_peer_replay_and_conflict_at_both_hops() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];
        let mut payload = [0u8; 64];

        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let n = drain_tx(&mut channel, &mut wire);
        let mut request = [0u8; 256];
        request[..n].copy_from_slice(&wire[..n]);
        let request_len = n;
        peer.feed_rx(&request[..request_len]);
        let n = drain_peer_tx(&mut peer, &mut wire);
        let mut response = [0u8; 256];
        response[..n].copy_from_slice(&wire[..n]);
        let response_len = n;
        channel.feed_rx(&response[..response_len]);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );

        // ── Guest hop: same id, different payload → `RequestConflict`;
        // nothing is retained, nothing is answered.
        let conflict_len = start_component_bytes(99, &mut payload);
        let mut conflict = [0u8; 256];
        let cn = encode_request_frame(
            MessageType::StartComponent,
            id,
            EPOCH,
            &payload[..conflict_len],
            V11,
            &mut conflict,
        )
        .unwrap();
        let fingerprint_before = peer.plane().inbound().get(id).unwrap().fingerprint;
        peer.feed_rx(&conflict[..cn]);
        assert_eq!(peer.stats().refused, 1);
        assert_eq!(
            peer.stats().last_error,
            Some(RequestError::RequestConflict)
        );
        assert_eq!(peer.stats().admitted, 1); // unchanged
        assert_eq!(peer.stats().responses_sent, 1); // refused silently
        let record = peer.plane().inbound().get(id).unwrap();
        assert_eq!(record.fingerprint, fingerprint_before);
        assert_eq!(
            record.state,
            InboundRequestState::Completed(StatusCode::OK)
        );
        assert!(peer
            .plane()
            .components()
            .get(ComponentInstanceId::new(99).unwrap())
            .is_none()); // the conflicting component was never observed

        // ── Guest hop: byte-identical re-delivery →
        // `DuplicateIdentical`, the retained response is replayed —
        // not re-executed.
        peer.feed_rx(&request[..request_len]);
        assert_eq!(peer.stats().duplicates, 1);
        assert_eq!(peer.stats().admitted, 1);
        assert_eq!(peer.stats().responses_sent, 2);
        // The replayed frame is byte-identical to the first answer —
        // the ledger emits what it retained.
        let n = drain_peer_tx(&mut peer, &mut wire);
        assert_eq!(&wire[..n], &response[..response_len]);

        // ── Host hop: the replayed response is `DuplicateIdentical`;
        // re-delivering again classifies the same way — terminal
        // records never reopen.
        channel.feed_rx(&response[..response_len]);
        channel.feed_rx(&response[..response_len]);
        assert_eq!(channel.stats().admitted_responses, 1);
        assert_eq!(channel.stats().duplicate_responses, 2);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );

        // ── Host hop: a *conflicting* terminal response — same id,
        // coherent failure shape, different outcome — is refused
        // `ConflictingResponse`; the retained answer is untouched.
        let failed = StartComponentResponsePayload {
            component_instance_id: ComponentInstanceId::new(9).unwrap(),
            state: ComponentState::StartFailed,
            reason_code: 7,
        }
        .encode()
        .unwrap();
        let mut stored = [0u8; MAX_GCP_PAYLOAD_LEN];
        stored[..failed.len()].copy_from_slice(&failed);
        let contradiction = InboundResponse {
            request_id: id,
            message_type: MessageType::StartComponent,
            status: StatusCode::INVALID_STATE,
            payload_len: failed.len() as u8,
            payload: stored,
        };
        let mut bad = [0u8; 256];
        let bn = encode_response_frame(&contradiction, EPOCH, V11, &mut bad).unwrap();
        channel.feed_rx(&bad[..bn]);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(
                RequestError::ConflictingResponse
            ))
        );
        let record = channel.outbound().get(id).unwrap();
        assert_eq!(record.state, OutboundRequestState::Completed(StatusCode::OK));
        assert_eq!(record.response_status, Some(StatusCode::OK));

        // ── Host hop: a response of the *wrong kind* for the record —
        // a syntactically valid STOP_COMPONENT answer to a START —
        // is `WrongMessageKind`, refused before state is consulted.
        let stopped = StopComponentResponsePayload {
            component_instance_id: ComponentInstanceId::new(9).unwrap(),
            state: ComponentState::Stopped,
            reason_code: 0,
        }
        .encode()
        .unwrap();
        let mut stored = [0u8; MAX_GCP_PAYLOAD_LEN];
        stored[..stopped.len()].copy_from_slice(&stopped);
        let wrong_kind = InboundResponse {
            request_id: id,
            message_type: MessageType::StopComponent,
            status: StatusCode::OK,
            payload_len: stopped.len() as u8,
            payload: stored,
        };
        let wn = encode_response_frame(&wrong_kind, EPOCH, V11, &mut bad).unwrap();
        channel.feed_rx(&bad[..wn]);
        assert_eq!(channel.stats().admission_refused, 2);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::WrongMessageKind))
        );
        let record = channel.outbound().get(id).unwrap();
        assert_eq!(record.state, OutboundRequestState::Completed(StatusCode::OK));
        assert_eq!(record.response_status, Some(StatusCode::OK));
        assert!(channel.admission_bound());
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
    }

    /// Malformed mid-stream frames never reach a ledger: a shrunken
    /// declared `total_len`, a physically torn frame reassembled
    /// against the next frame's head, a zero request id, a nonzero id
    /// on an EVENT — each is the stream layer's own rejection, the
    /// decoder resynchronizes onto the next real frame, and the
    /// session, ledgers, and retained records are exactly as before.
    #[test]
    fn channel_guest_peer_malformed_frames_resync_without_corruption() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];
        let mut payload = [0u8; 64];

        // A real record on each side first — corruption would show.
        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let n = drain_tx(&mut channel, &mut wire);
        let mut request = [0u8; 256];
        request[..n].copy_from_slice(&wire[..n]);
        let request_len = n;
        peer.feed_rx(&request[..request_len]);
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..n]);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
        let ledger_fingerprint = peer.plane().inbound().get(id).unwrap().fingerprint;

        // (a) Declared `total_len` shrunk by one inside a buffered
        // stream: decode never runs, one byte is dropped, the next
        // frame's magic resynchronizes — and the heartbeat after the
        // garbage still admits.
        let mut bad = [0u8; 256];
        let rn = guest_response_bytes(0x7777, &mut bad);
        bad[12..16].copy_from_slice(&(rn as u32 - 1).to_le_bytes());
        let mut hb = [0u8; 256];
        let hn = guest_heartbeat_bytes(1, &mut hb);
        let mut stream = [0u8; 512];
        stream[..rn].copy_from_slice(&bad[..rn]);
        stream[rn..rn + hn].copy_from_slice(&hb[..hn]);
        channel.feed_rx(&stream[..rn + hn]);
        assert_eq!(channel.stats().stream_rejected, 1);
        assert_eq!(channel.stats().admitted_events, 1);
        assert!(channel.outbound().get(0x7777).is_none());
        assert_eq!(channel.stats().admission_refused, 0);

        // Same construction at the guest hop: a shrunken declared
        // length on a request, then a real request — resync, admit.
        let plen2 = start_component_bytes(10, &mut payload);
        let mut req2 = [0u8; 256];
        let rn2 = encode_request_frame(
            MessageType::StartComponent,
            0xABCD,
            EPOCH,
            &payload[..plen2],
            V11,
            &mut req2,
        )
        .unwrap();
        req2[12..16].copy_from_slice(&(rn2 as u32 - 1).to_le_bytes());
        let plen3 = start_component_bytes(11, &mut payload);
        let mut req3 = [0u8; 256];
        let rn3 = encode_request_frame(
            MessageType::StartComponent,
            0xABCE,
            EPOCH,
            &payload[..plen3],
            V11,
            &mut req3,
        )
        .unwrap();
        let mut gstream = [0u8; 512];
        gstream[..rn2].copy_from_slice(&req2[..rn2]);
        gstream[rn2..rn2 + rn3].copy_from_slice(&req3[..rn3]);
        peer.feed_rx(&gstream[..rn2 + rn3]);
        assert_eq!(peer.stats().stream_rejected, 1);
        assert_eq!(peer.stats().admitted, 2);
        assert!(peer.plane().inbound().get(0xABCD).is_none());
        assert_eq!(
            peer.plane().inbound().get(0xABCE).unwrap().state,
            InboundRequestState::Completed(StatusCode::OK)
        );

        // (b) A physically torn delivery: half a request frame, then a
        // different whole frame — the reassembled garbage fails decode,
        // the decoder drains to the next magic, and the second frame
        // still admits. The torn prefix never became a record.
        let mut torn = [0u8; 512];
        torn[..40].copy_from_slice(&request[..40]);
        let plen4 = start_component_bytes(12, &mut payload);
        let mut req4 = [0u8; 256];
        let rn4 = encode_request_frame(
            MessageType::StartComponent,
            0xABCF,
            EPOCH,
            &payload[..plen4],
            V11,
            &mut req4,
        )
        .unwrap();
        torn[40..40 + rn4].copy_from_slice(&req4[..rn4]);
        peer.feed_rx(&torn[..40 + rn4]);
        assert_eq!(peer.stats().stream_rejected, 2);
        assert_eq!(peer.stats().admitted, 3);
        assert!(peer.plane().inbound().get(0xABCF).is_some());
        assert_eq!(
            peer.plane().inbound().get(id).unwrap().fingerprint,
            ledger_fingerprint
        );

        // The host decoder tears the same way: half a response then a
        // heartbeat — the heartbeat admits, the fragment never did.
        let mut torn2 = [0u8; 512];
        let mut resp2 = [0u8; 256];
        let _prn = guest_response_bytes(0x8888, &mut resp2);
        torn2[..40].copy_from_slice(&resp2[..40]);
        let h2 = guest_heartbeat_bytes(2, &mut hb);
        torn2[40..40 + h2].copy_from_slice(&hb[..h2]);
        channel.feed_rx(&torn2[..40 + h2]);
        assert_eq!(channel.stats().stream_rejected, 2);
        assert_eq!(channel.stats().admitted_events, 2);
        assert!(channel.outbound().get(0x8888).is_none());

        // (c) Header-invariant violations die at decode — before any
        // ledger could see them: a zero request id on a request…
        let mut zero = request;
        zero[20..28].copy_from_slice(&0u64.to_le_bytes());
        peer.feed_rx(&zero[..request_len]);
        assert_eq!(peer.stats().stream_rejected, 3);
        channel.feed_rx(&zero[..request_len]);
        assert_eq!(channel.stats().stream_rejected, 3);

        // …and a nonzero correlation id on an EVENT frame.
        let mut event = hb;
        event[20..28].copy_from_slice(&7u64.to_le_bytes());
        channel.feed_rx(&event[..h2]);
        assert_eq!(channel.stats().stream_rejected, 4);
        assert_eq!(channel.stats().admitted_events, 2);

        // The session is untouched by all of it.
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.admission_bound());
        assert_eq!(channel.stats().negotiation_errors, 0);
        assert!(peer.bound());
        assert_eq!(peer.session().state(), HandshakeState::Operational);
    }

    /// A frame stamped for any epoch but the session's is refused at
    /// the machine that owns the verdict — `InvalidEpoch` on requests,
    /// `StaleResponse`/`InvalidEpoch` split on responses,
    /// `TelemetryError::InvalidEpoch` on heartbeats — and nothing
    /// moves: record states and the session are exactly as before
    /// each injection.
    #[test]
    fn channel_guest_peer_wrong_epoch_frames_refused_at_both_hops() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];
        let mut payload = [0u8; 64];

        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let n = drain_tx(&mut channel, &mut wire);
        peer.feed_rx(&wire[..n]);
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..n]);

        // A pending record too — epoch-refused responses must leave it
        // live.
        let plen = start_component_bytes(10, &mut payload);
        let live = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();

        // A request stamped one epoch ahead — refused `InvalidEpoch`
        // at the host inbound ledger…
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0xE001, EPOCH + 1, &mut req);
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::InvalidEpoch))
        );
        assert!(channel.inbound().get(0xE001).is_none());

        // …and the same epoch-shifted host→guest request refused at
        // the guest ledger.
        let plen = start_component_bytes(11, &mut payload);
        let rn = encode_request_frame(
            MessageType::StartComponent,
            0xE002,
            EPOCH + 1,
            &payload[..plen],
            V11,
            &mut req,
        )
        .unwrap();
        peer.feed_rx(&req[..rn]);
        assert_eq!(peer.stats().refused, 1);
        assert_eq!(peer.stats().last_error, Some(RequestError::InvalidEpoch));
        assert!(peer.plane().inbound().get(0xE002).is_none());

        // Responses stamped with the wrong epoch split the verdicts
        // the tracker owns: older than the epoch → `StaleResponse`,
        // newer → `InvalidEpoch` — refused before any record is
        // consulted.
        let mut resp = [0u8; 256];
        let rn = component_response_bytes_at(live, 10, EPOCH - 1, &mut resp);
        channel.feed_rx(&resp[..rn]);
        assert_eq!(channel.stats().admission_refused, 2);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::StaleResponse))
        );
        let rn = component_response_bytes_at(live, 10, EPOCH + 1, &mut resp);
        channel.feed_rx(&resp[..rn]);
        assert_eq!(channel.stats().admission_refused, 3);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::InvalidEpoch))
        );

        // A heartbeat stamped for another epoch is the monitor's own
        // `InvalidEpoch` — the floor is not touched.
        let mut hb = [0u8; 256];
        let hn = {
            let payload = HeartbeatPayload {
                sequence: 5,
                guest_logical_tick: 1005,
                last_health_sequence: 0,
            }
            .encode()
            .unwrap();
            encode_event_frame(MessageType::Heartbeat, EPOCH + 9, &payload, V11, &mut hb)
                .unwrap()
        };
        channel.feed_rx(&hb[..hn]);
        assert_eq!(channel.stats().admission_refused, 4);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Telemetry(TelemetryError::InvalidEpoch))
        );

        // Nothing moved — and the live record still completes on a
        // correctly-stamped answer: the refusals poisoned nothing.
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
        assert_eq!(
            channel.outbound().get(live).unwrap().state,
            OutboundRequestState::Pending
        );
        assert!(peer.bound());
        assert_eq!(peer.session().state(), HandshakeState::Operational);
        let rn = component_response_bytes(live, 10, &mut resp);
        channel.feed_rx(&resp[..rn]);
        assert_eq!(channel.stats().admitted_responses, 2);
        assert_eq!(
            channel.outbound().get(live).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
    }

    /// The session nonce lives in HELLO — a "corrupted nonce" on this
    /// wire is a HELLO whose session identity no longer matches the
    /// established peer. The two machines answer that differently by
    /// design: the host's negotiation seam is fail-closed (a
    /// contradiction tears the session down through
    /// `drop_admission_if_failed`, in-flight records terminalize), the
    /// guest's GCP-2 handshake counts `ConflictingHello` and keeps the
    /// operational session. Both are pinned.
    #[test]
    fn channel_guest_peer_conflicting_nonce_hello_teardown_semantics() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];
        let mut payload = [0u8; 64];

        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::Pending
        );

        // A HELLO whose nonce field is ZEROED fails payload decode
        // (`InvalidInstance`) — counted at the seam, the machine never
        // sees it: `Ready` and the binding stay.
        let (mut zero_nonce, zn) = peer_hello_bytes(SUPPORTED_FEATURES);
        // `session_nonce` sits at payload offset 48 → wire byte 112.
        zero_nonce[112..120].copy_from_slice(&0u64.to_le_bytes());
        channel.feed_rx(&zero_nonce[..zn]);
        assert_eq!(channel.stats().negotiation_errors, 1);
        assert_eq!(
            channel.stats().last_negotiation_error,
            Some(AdapterError::Payload(PayloadError::InvalidInstance))
        );
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.admission_bound());

        // A byte-identical HELLO is the seam's `DuplicateHello` —
        // counted, harmless.
        let (dup, dn) = peer_hello_bytes(SUPPORTED_FEATURES);
        channel.feed_rx(&dup[..dn]);
        assert_eq!(channel.stats().negotiation_errors, 2);
        assert_eq!(
            channel.stats().last_negotiation_error,
            Some(AdapterError::Negotiation(NegotiationError::DuplicateHello))
        );
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.admission_bound());

        // A *valid* HELLO with a different session nonce — the peer
        // identity the session is bound to changed underneath it —
        // is `ConflictingHello`: the seam fails closed, the binding
        // drops, the in-flight record terminalizes `TransportLost`,
        // and the channel never admits again.
        let conflicting = HelloPayload {
            session_nonce: 0xDEAD_BEEF,
            ..peer_hello(SUPPORTED_FEATURES)
        };
        let mut hello = [0u8; 256];
        let hn = encode_hello(&conflicting, &mut hello).unwrap();
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.stats().negotiation_errors, 3);
        assert_eq!(
            channel.stats().last_negotiation_error,
            Some(AdapterError::Negotiation(
                NegotiationError::ConflictingHello
            ))
        );
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        assert!(!channel.admission_bound());
        assert_eq!(channel.handshake().state(), HandshakeState::Reconnecting);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::TransportLost
        );

        // Everything afterwards is `Inactive` — send and inbound alike.
        assert_eq!(
            channel.send_request(MessageType::StartComponent, &payload[..plen], 1_000),
            Err(ChannelError::Admission(AdmissionError::Inactive))
        );
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0xAAAA, EPOCH, &mut req);
        channel.feed_rx(&req[..rn]);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Inactive)
        );

        // The guest's GCP-2 machine answers the same frames with its
        // own rule — a zeroed nonce never decodes, a contradictory
        // HELLO is `ConflictingHello` counted while `Operational` is
        // kept: the established binding outlives a hostile re-HELLO
        // on the guest endpoint.
        peer.feed_rx(&zero_nonce[..zn]);
        assert_eq!(peer.stats().classify_errors, 1);
        peer.feed_rx(&hello[..hn]);
        assert_eq!(peer.stats().negotiation_errors, 1);
        assert!(peer.bound());
        assert_eq!(peer.session().state(), HandshakeState::Operational);

        // …and still admits real work on the established session.
        let plen = start_component_bytes(20, &mut payload);
        let mut req = [0u8; 256];
        let rn = encode_request_frame(
            MessageType::StartComponent,
            0xB0,
            EPOCH,
            &payload[..plen],
            V11,
            &mut req,
        )
        .unwrap();
        peer.feed_rx(&req[..rn]);
        assert_eq!(peer.stats().admitted, 1);
        assert_eq!(
            peer.plane().inbound().get(0xB0).unwrap().state,
            InboundRequestState::Completed(StatusCode::OK)
        );
        let _ = drain_peer_tx(&mut peer, &mut wire);
    }

    /// Teardown mid-flight, host side: `fail()` while a request is
    /// outstanding — the binding drops, the record terminalizes
    /// `TransportLost`, and the guest's real response arriving after
    /// the fact is refused `Inactive` at the admission gate — never
    /// correlated, never reopening the record.
    #[test]
    fn channel_guest_peer_response_after_teardown_never_reopens() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];

        let payload = shutdown_request_payload();
        let id = channel
            .send_request(MessageType::ShutdownGuest, &payload, 1_000)
            .unwrap();
        let n = drain_tx(&mut channel, &mut wire);
        peer.feed_rx(&wire[..n]);
        // The guest committed the shutdown and queued its answer; the
        // host has not seen it yet.
        assert_eq!(peer.session().state(), HandshakeState::ShuttingDown);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::Pending
        );

        // Transport dies mid-flight.
        channel.fail();
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        assert!(!channel.admission_bound());
        assert_eq!(channel.handshake().state(), HandshakeState::Reconnecting);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::TransportLost
        );

        // The in-flight response arrives — classified on the wire,
        // refused `Inactive` at the gate: `bound` is false, so the
        // tracker is never consulted. The record stays
        // `TransportLost`, no response is retained.
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..n]);
        assert_eq!(channel.stats().registry_responses, 1);
        assert_eq!(channel.stats().admitted_responses, 0);
        assert_eq!(channel.stats().late_responses, 0);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Inactive)
        );
        let record = channel.outbound().get(id).unwrap();
        assert_eq!(record.state, OutboundRequestState::TransportLost);
        assert_eq!(record.response_status, None);

        // Nothing sends again either.
        assert_eq!(
            channel.send_request(MessageType::ShutdownGuest, &payload, 1_000),
            Err(ChannelError::Admission(AdmissionError::Inactive))
        );

        // The guest side was never told — its session is still
        // `ShuttingDown` and closes on its own machine.
        assert_eq!(peer.session().state(), HandshakeState::ShuttingDown);
        peer.close();
        assert_eq!(peer.session().state(), HandshakeState::Closed);
    }

    /// Teardown mid-flight, guest side: after a committed
    /// `SHUTDOWN_GUEST` the guest session is `ShuttingDown` — new
    /// requests are refused `InvalidState` (only cancels remain
    /// admissible), while a re-delivery of the shutdown itself still
    /// classifies `DuplicateIdentical` and replays the retained
    /// response — dedup precedes the session-state check, so an
    /// idempotent shutdown stays idempotent across the boundary. The
    /// host records the silent refusal honestly: the unanswered
    /// request goes `OutcomeUnknown` on its deadline.
    #[test]
    fn channel_guest_peer_request_after_guest_shutdown_refused() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];

        // Shut the guest down for real — the round trip completes.
        let payload = shutdown_request_payload();
        let id = channel
            .send_request(MessageType::ShutdownGuest, &payload, 1_000)
            .unwrap();
        let n = drain_tx(&mut channel, &mut wire);
        let mut shutdown_request = [0u8; 256];
        shutdown_request[..n].copy_from_slice(&wire[..n]);
        let shutdown_len = n;
        peer.feed_rx(&shutdown_request[..shutdown_len]);
        assert_eq!(peer.session().state(), HandshakeState::ShuttingDown);
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..n]);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );

        // A new request against the dead session: the host sends it
        // (its own session is still `Operational`), the guest ledger
        // refuses `InvalidState` — a `ShuttingDown` session admits
        // only cancels — retaining no record and answering nothing.
        let mut payload = [0u8; 64];
        let plen = start_component_bytes(9, &mut payload);
        let live = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 5_000)
            .unwrap();
        let n = drain_tx(&mut channel, &mut wire);
        peer.feed_rx(&wire[..n]);
        assert_eq!(peer.stats().refused, 1);
        assert_eq!(peer.stats().last_error, Some(RequestError::InvalidState));
        assert!(peer.plane().inbound().get(live).is_none());
        assert_eq!(peer.tx_pending(), 0); // refusals are silent

        // The host's unanswered request meets its honest terminal
        // verdict on the deadline — `OutcomeUnknown`, not a fabricated
        // response.
        channel.tick(5_000);
        assert_eq!(
            channel.outbound().get(live).unwrap().state,
            OutboundRequestState::OutcomeUnknown
        );

        // But a re-delivery of the shutdown request still classifies:
        // `DuplicateIdentical`, replaying the retained response — the
        // dedup lookup precedes the session-state check.
        peer.feed_rx(&shutdown_request[..shutdown_len]);
        assert_eq!(peer.stats().duplicates, 1);
        assert_eq!(peer.stats().refused, 1); // still just the one refusal
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..n]);
        assert_eq!(channel.stats().duplicate_responses, 1);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );

        peer.close();
        assert_eq!(peer.session().state(), HandshakeState::Closed);
    }

    /// The id space's own edges: `u64::MAX` is a ledger verdict
    /// (`InvalidEpoch` on requests — the sentinel check shares that
    /// arm — `OrphanResponse` on responses), `0` never decodes (the
    /// stream layer rejects the frame before a machine can see it),
    /// and the allocator's dense 1..=64 sequence can never reach
    /// either value.
    #[test]
    fn channel_guest_peer_id_sentinels_refuse_at_every_layer() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut req = [0u8; 256];
        let mut resp = [0u8; 256];

        // `u64::MAX` on a guest→host request — decodes fine (the wire
        // bars only zero), then the ledger's sentinel check refuses it
        // `InvalidEpoch` — no record, no answer.
        let rn = guest_request_bytes(u64::MAX, EPOCH, &mut req);
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::InvalidEpoch))
        );
        assert!(channel.inbound().get(u64::MAX).is_none());

        // `u64::MAX` on a host→guest request — same verdict at the
        // guest ledger.
        let mut payload = [0u8; 64];
        let plen = start_component_bytes(9, &mut payload);
        let rn = encode_request_frame(
            MessageType::StartComponent,
            u64::MAX,
            EPOCH,
            &payload[..plen],
            V11,
            &mut req,
        )
        .unwrap();
        peer.feed_rx(&req[..rn]);
        assert_eq!(peer.stats().refused, 1);
        assert_eq!(peer.stats().last_error, Some(RequestError::InvalidEpoch));
        assert!(peer.plane().inbound().get(u64::MAX).is_none());

        // `u64::MAX` on a response — correlation never finds a record:
        // `OrphanResponse`.
        let rn = guest_response_bytes(u64::MAX, &mut resp);
        channel.feed_rx(&resp[..rn]);
        assert_eq!(channel.stats().admission_refused, 2);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::OrphanResponse))
        );

        // Zero is below the wire's own floor: `Frame::decode` refuses
        // it — the frame is stream noise, never a ledger input. (The
        // encoder agrees — `Header::new` rejects id 0 — so the bytes
        // are patched after encoding: exactly what a hostile peer
        // emits.)
        let rn = guest_request_bytes(0x5EED, EPOCH, &mut req);
        req[20..28].copy_from_slice(&0u64.to_le_bytes());
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().stream_rejected, 1);
        assert_eq!(channel.stats().registry_requests, 1); // only the MAX one classified
        assert!(channel.inbound().get(0x5EED).is_none());

        // Same for a zero response id — `RESPONSE` with no correlation
        // id is structurally invalid.
        let rn = guest_response_bytes(0x5EED, &mut resp);
        resp[20..28].copy_from_slice(&0u64.to_le_bytes());
        channel.feed_rx(&resp[..rn]);
        assert_eq!(channel.stats().stream_rejected, 2);

        // The session is untouched.
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.admission_bound());
        assert!(peer.bound());
    }

    /// The telemetry sequence floor at the top of its space: a
    /// heartbeat at `MAX_TELEMETRY_SEQUENCE` admits and raises the
    /// floor to the largest legal sequence — `u64::MAX` itself is a
    /// payload verdict (`InvalidSequence`), a re-sent floor is
    /// `DuplicateIdentical`, a changed floor is `ConflictingDuplicate`,
    /// and any smaller sequence is `Stale` — a "wrapped" heartbeat
    /// cannot reopen the window.
    #[test]
    fn channel_telemetry_floor_at_top_of_sequence_space() {
        let mut channel = ready_channel(SUPPORTED_FEATURES);
        let mut hb = [0u8; 256];

        let top = heartbeat_at(MAX_TELEMETRY_SEQUENCE, 9_000, &mut hb);
        channel.feed_rx(&hb[..top]);
        assert_eq!(channel.stats().admitted_events, 1);

        // `u64::MAX` is outside the legal sequence space — the payload
        // validator refuses before the floor is consulted.
        let mut raw = [0u8; 32];
        raw[0..8].copy_from_slice(&u64::MAX.to_le_bytes());
        raw[8..16].copy_from_slice(&9_001u64.to_le_bytes());
        let n = encode_event_frame(MessageType::Heartbeat, EPOCH, &raw, V11, &mut hb).unwrap();
        channel.feed_rx(&hb[..n]);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Telemetry(TelemetryError::InvalidPayload(
                PayloadError::InvalidSequence
            )))
        );

        // The floor at the top: byte-identical re-send → duplicate;
        // same sequence, different tick → `ConflictingDuplicate`;
        // anything smaller → `Stale` — the floor never walks back.
        let dup = heartbeat_at(MAX_TELEMETRY_SEQUENCE, 9_000, &mut hb);
        channel.feed_rx(&hb[..dup]);
        assert_eq!(channel.stats().duplicate_events, 1);

        let conflict = heartbeat_at(MAX_TELEMETRY_SEQUENCE, 9_002, &mut hb);
        channel.feed_rx(&hb[..conflict]);
        assert_eq!(channel.stats().admission_refused, 2);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Telemetry(
                TelemetryError::ConflictingDuplicate
            ))
        );

        let wrapped = heartbeat_at(1, 10, &mut hb);
        channel.feed_rx(&hb[..wrapped]);
        assert_eq!(channel.stats().stale_events, 1);

        // And the session is fine.
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.admission_bound());
    }

    /// The deadline space's own edge: a request sent with
    /// `deadline = u64::MAX` is live until the clock reaches it —
    /// `tick(u64::MAX)` expires it `OutcomeUnknown`, its late response
    /// is recorded `LateResponse`, and after the clock has saturated
    /// no deadline can ever be fresh — `InvalidDeadline` closes the
    /// send surface for the rest of the epoch.
    #[test]
    fn channel_send_deadline_at_top_of_tick_space() {
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS);
        let payload = shutdown_request_payload();
        let id = channel
            .send_request(MessageType::ShutdownGuest, &payload, u64::MAX)
            .unwrap();

        channel.tick(u64::MAX - 1);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::Pending
        );
        channel.tick(u64::MAX);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::OutcomeUnknown
        );

        // The response crossing at the top of the clock is recorded —
        // `LateResponse`, never a reopen.
        let mut resp = [0u8; 256];
        let rn = guest_response_bytes(id, &mut resp);
        channel.feed_rx(&resp[..rn]);
        assert_eq!(channel.stats().late_responses, 1);
        assert_eq!(
            channel.outbound().get(id).unwrap().response_status,
            Some(StatusCode::OK)
        );

        // The clock cannot regress…
        channel.tick(7);
        assert_eq!(channel.stats().negotiation_errors, 1);
        assert_eq!(
            channel.stats().last_negotiation_error,
            Some(AdapterError::Negotiation(
                NegotiationError::TickWentBackwards
            ))
        );
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);

        // …and once it has saturated, no deadline is ever in the
        // future — every send is `InvalidDeadline`. The epoch's send
        // surface is terminally closed; the session itself stays up.
        assert_eq!(
            channel.send_request(MessageType::ShutdownGuest, &payload, u64::MAX),
            Err(ChannelError::Admission(AdmissionError::Request(
                RequestError::InvalidDeadline
            )))
        );
        assert!(channel.admission_bound());
    }

    /// `NEGOTIATE_VERSION` and `RESET_EPOCH` are legal request shapes
    /// on the wire but handshake-owned: on this seam the ledger never
    /// routes them to the session machine — `WrongDirection` at both
    /// hops, epoch and state untouched. There is no wire path from a
    /// decoded frame to `start_new_epoch` here.
    #[test]
    fn channel_guest_peer_handshake_kinds_never_move_the_session() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut req = [0u8; 256];

        // A NEGOTIATE_VERSION request carrying a well-formed selection
        // — refused `WrongDirection`, not negotiated.
        let selection = VersionSelectionPayload {
            version: V11,
            features: SUPPORTED_FEATURES,
            peer_instance_id: 0xBB,
            session_nonce: 0xBBBB_0002,
        }
        .encode()
        .unwrap();
        let rn = encode_request_frame(
            MessageType::NegotiateVersion,
            0xC001,
            EPOCH,
            &selection,
            V11,
            &mut req,
        )
        .unwrap();
        channel.feed_rx(&req[..rn]);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::WrongDirection))
        );
        peer.feed_rx(&req[..rn]);
        assert_eq!(peer.stats().last_error, Some(RequestError::WrongDirection));

        // A RESET_EPOCH request proposing the next epoch — refused
        // `WrongDirection`; the epoch is a handshake commitment, not a
        // wire frame away.
        let reset = ResetEpochPayload {
            new_epoch: EPOCH + 1,
            peer_instance_id: 0xBB,
            session_nonce: 0xBBBB_0002,
        }
        .encode()
        .unwrap();
        let rn = encode_request_frame(
            MessageType::ResetEpoch,
            0xC002,
            EPOCH,
            &reset,
            V11,
            &mut req,
        )
        .unwrap();
        channel.feed_rx(&req[..rn]);
        peer.feed_rx(&req[..rn]);
        assert_eq!(peer.stats().last_error, Some(RequestError::WrongDirection));

        assert_eq!(channel.stats().admission_refused, 2);
        assert_eq!(peer.stats().refused, 2);
        assert_eq!(channel.handshake().epoch(), EPOCH);
        assert_eq!(peer.session().epoch(), EPOCH);
        assert_eq!(channel.handshake().state(), HandshakeState::Operational);
        assert_eq!(peer.session().state(), HandshakeState::Operational);
        assert!(channel.inbound().get(0xC001).is_none());
        assert!(peer.plane().inbound().get(0xC002).is_none());
    }

    /// The host inbound ledger's own bound: `MAX_INBOUND_RECORDS`
    /// parked guest→host requests fill the table, the 65th is refused
    /// `ResourceExhausted` — and a byte-identical retransmission on
    /// the saturated table still classifies `DuplicateIdentical`
    /// instead of taking the free-slot path.
    #[test]
    fn channel_inbound_window_full_refuses_bounded() {
        let mut channel = ready_channel(SUPPORTED_FEATURES);
        let mut req = [0u8; 256];
        // `arm` left the local HELLO queued — the refusal pins below
        // check no *new* bytes ever reach TX.
        let hello_len = channel.tx_pending();

        // Sixty-four distinct guest→host requests park in the
        // inbound ledger — each admitted, none executed (this seam
        // retains; dispatch is not wired at it).
        let mut first = [0u8; 256];
        let mut first_len = 0usize;
        for index in 0..MAX_INBOUND_RECORDS {
            let request_id = 0xD000 + index as u64;
            let rn = guest_request_bytes(request_id, EPOCH, &mut req);
            if index == 0 {
                first[..rn].copy_from_slice(&req[..rn]);
                first_len = rn;
            }
            channel.feed_rx(&req[..rn]);
        }
        assert_eq!(
            channel.stats().admitted_requests,
            MAX_INBOUND_RECORDS as u64
        );
        assert_eq!(channel.stats().admission_refused, 0);
        for index in 0..MAX_INBOUND_RECORDS {
            assert!(channel.inbound().get(0xD000 + index as u64).is_some());
        }

        // The 65th meets the ledger's own `first_free` bound —
        // `ResourceExhausted`, no record retained.
        let rn = guest_request_bytes(0xDEAD, EPOCH, &mut req);
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(
                RequestError::ResourceExhausted
            ))
        );
        assert!(channel.inbound().get(0xDEAD).is_none());
        assert_eq!(
            channel.stats().admitted_requests,
            MAX_INBOUND_RECORDS as u64
        );

        // Saturation does not weaken dedup either: a byte-identical
        // retransmission of the first request still hits `find_index`
        // → `DuplicateIdentical`, and since the parked request has no
        // retained response yet, nothing is fabricated onto TX.
        channel.feed_rx(&first[..first_len]);
        assert_eq!(channel.stats().duplicate_requests, 1);
        assert_eq!(
            channel.stats().admitted_requests,
            MAX_INBOUND_RECORDS as u64
        );
        assert_eq!(channel.stats().admission_responses_sent, 0);
        assert_eq!(channel.tx_pending(), hello_len);

        // A conflicting re-admission — same id, different payload —
        // is still `RequestConflict` on the full table: the
        // fingerprint check precedes the free-slot hunt.
        let mut conflict = [0u8; 256];
        let cn = {
            let payload = UnregisterServicePayload {
                service_id: ServiceId::new(0x515).unwrap(),
                registration_key: ServiceRegistrationKey::new(0xCAFE_00FF).unwrap(),
                reason_code: 9,
            }
            .encode()
            .unwrap();
            encode_request_frame(
                MessageType::UnregisterService,
                0xD000,
                EPOCH,
                &payload,
                V11,
                &mut conflict,
            )
            .unwrap()
        };
        channel.feed_rx(&conflict[..cn]);
        assert_eq!(channel.stats().admission_refused, 2);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::RequestConflict))
        );
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.admission_bound());
    }

    // ─── Session re-handshake across teardown ────────────────────────
    //
    // The gap the sweeps above leave open: a *new* session after
    // teardown. `Negotiation` is terminal-fail-closed — a `Failed`
    // machine never recovers, a new transport requires a fresh
    // `Negotiation` — so a new session at this seam is a fresh
    // `GuestChannel` + `GuestPeer` pair over the same transport (the
    // guest-restart flow the SVM owner runs), or, on the guest-side
    // machines alone, the reconnect/reset cycle the GCP-2 machine
    // carries: `Operational → disconnect → Reconnecting →
    // transport_ready → re-HELLO` (same epoch, retained session —
    // `resume_same_epoch`) and `RESET_EPOCH` commit → `ResetCommitted`
    // → `transport_ready` → re-HELLO at the new epoch
    // (`start_new_epoch` — clean ledgers). These tests pin where
    // session state ends: retained responses, tombstones, correlation
    // ids, and epoch counters must never leak across a session
    // boundary — and where state *does* persist (same-epoch resume),
    // that persistence is the designed dedup, asserted explicitly.

    /// Re-runs the HELLO exchange between a fresh channel and a peer
    /// that is already transport-ready — the same wire sequence
    /// `bound_pair_at` drives, factored for re-handshakes on a peer
    /// whose machines survived a teardown. Asserts both ends reached
    /// `Operational`/`Ready` at `epoch`; both TX queues end empty.
    fn rehandshake(channel: &mut GuestChannel, peer: &mut GuestPeer, epoch: u64) {
        channel.arm(0).unwrap();
        let mut wire = [0u8; 1024];
        let n = drain_tx(channel, &mut wire);
        peer.feed_rx(&wire[..n]);
        assert!(peer.bound());
        assert_eq!(peer.session().state(), HandshakeState::Operational);
        assert_eq!(peer.session().epoch(), epoch);
        let n = drain_peer_tx(peer, &mut wire);
        assert_eq!(peer.tx_pending(), 0);
        channel.feed_rx(&wire[..n]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.admission_bound());
        assert_eq!(channel.handshake().state(), HandshakeState::Operational);
        assert_eq!(channel.handshake().epoch(), epoch);
        assert_eq!(channel.tx_pending(), 0);
    }

    /// The complete re-handshake cycle: a session that ran real work
    /// tears down (guest shutdown commit + host transport teardown —
    /// both terminal, both verified), then a fresh session negotiates
    /// at a strictly newer epoch. The pins: the new epoch is distinct
    /// on every machine, no record/response/tombstone survives from
    /// the old session, the correlation-id space provably restarts at
    /// 1 (safe because `RequestKey` is epoch-scoped and every wire
    /// frame stamps the epoch), and requests flow normally.
    #[test]
    fn channel_guest_peer_rehandshake_after_teardown_new_epoch_is_clean() {
        const EPOCH2: u64 = EPOCH + 1;
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];
        let mut payload = [0u8; 64];

        // Session 1 — three round trips fill both ledgers with
        // terminal records; the guest retains a response for each.
        for component in [9u64, 10, 11] {
            let plen = start_component_bytes(component, &mut payload);
            let id = channel
                .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
                .unwrap();
            let n = drain_tx(&mut channel, &mut wire);
            peer.feed_rx(&wire[..n]);
            let n = drain_peer_tx(&mut peer, &mut wire);
            channel.feed_rx(&wire[..n]);
            assert_eq!(
                channel.outbound().get(id).unwrap().state,
                OutboundRequestState::Completed(StatusCode::OK)
            );
            assert_eq!(
                peer.plane().inbound().get(id).unwrap().state,
                InboundRequestState::Completed(StatusCode::OK)
            );
        }
        assert_eq!(peer.stats().admitted, 3);
        assert!(peer.plane().inbound().get(1).unwrap().response().is_some());
        assert!(peer
            .plane()
            .components()
            .get(ComponentInstanceId::new(9).unwrap())
            .is_some());

        // Teardown, guest side: `SHUTDOWN_GUEST` commits the session
        // boundary — `ShuttingDown` → `Closed`, terminal.
        let shutdown = shutdown_request_payload();
        let id = channel
            .send_request(MessageType::ShutdownGuest, &shutdown, 1_000)
            .unwrap();
        let n = drain_tx(&mut channel, &mut wire);
        peer.feed_rx(&wire[..n]);
        assert_eq!(peer.session().state(), HandshakeState::ShuttingDown);
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..n]);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
        peer.close();
        assert_eq!(peer.session().state(), HandshakeState::Closed);

        // Teardown, host side: the channel is terminal — failed
        // negotiation, dropped binding, `Reconnecting` session machine
        // — and a fresh peer HELLO can never reopen it.
        channel.fail();
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        assert!(!channel.admission_bound());
        assert_eq!(channel.handshake().state(), HandshakeState::Reconnecting);
        assert!(channel.arm(0).is_err());
        assert_eq!(
            channel.send_request(MessageType::ShutdownGuest, &shutdown, 1_000),
            Err(ChannelError::Admission(AdmissionError::Inactive))
        );
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        // The only accepted HELLO is session 1's; the post-teardown
        // feed was refused at the seam and counted as a rejection.
        assert_eq!(channel.stats().hello_accepted, 1);
        assert_eq!(channel.stats().negotiation_errors, 1);

        // The old channel's records stay retained-but-sealed:
        // teardown terminalizes, it never clears — the only honest
        // "new session" at this seam is a fresh pair.
        assert_eq!(channel.outbound().get(1).unwrap().epoch, EPOCH);

        // Session 2 — fresh channel + fresh agent, strictly newer
        // epoch on both ends.
        let (mut channel2, mut peer2) = bound_pair_at(EPOCH2, 0);

        // (a) The epoch is distinct — on every machine, not just on
        // the wire.
        assert_eq!(channel2.handshake().epoch(), EPOCH2);
        assert_eq!(channel2.inbound().epoch(), EPOCH2);
        assert_eq!(channel2.outbound().epoch(), EPOCH2);
        assert_eq!(peer2.session().epoch(), EPOCH2);
        assert_eq!(peer2.plane().inbound().epoch(), EPOCH2);
        assert_eq!(peer2.plane().outbound().epoch(), EPOCH2);

        // (b) No retained state crosses the boundary: every request id
        // the old session used is unknown to every new-session ledger,
        // and the old component registry record is gone.
        for old_id in 1..=4 {
            assert!(channel2.outbound().get(old_id).is_none());
            assert!(channel2.inbound().get(old_id).is_none());
            assert!(peer2.plane().inbound().get(old_id).is_none());
        }
        assert!(peer2
            .plane()
            .components()
            .get(ComponentInstanceId::new(9).unwrap())
            .is_none());

        // (c) The correlation-id space restarts at 1 — visible reuse,
        // not hidden: `RequestKey` carries the epoch and the frame
        // stamps it, so the same number is a different key. The record
        // proves the epoch, not the digit.
        let plen = start_component_bytes(20, &mut payload);
        let new_id = channel2
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        assert_eq!(new_id, 1);
        assert_eq!(channel2.outbound().get(new_id).unwrap().epoch, EPOCH2);
        assert_ne!(
            channel2.outbound().get(new_id).unwrap().epoch,
            channel.outbound().get(1).unwrap().epoch
        );

        // (d) And the new session round-trips normally.
        let n = drain_tx(&mut channel2, &mut wire);
        peer2.feed_rx(&wire[..n]);
        assert_eq!(peer2.stats().admitted, 1);
        assert_eq!(peer2.plane().inbound().get(new_id).unwrap().epoch, EPOCH2);
        let n = drain_peer_tx(&mut peer2, &mut wire);
        channel2.feed_rx(&wire[..n]);
        assert_eq!(channel2.stats().admitted_responses, 1);
        assert_eq!(
            channel2.outbound().get(new_id).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
    }

    /// Replay across the session boundary: a request and a response
    /// captured verbatim from the old session are fed to the new
    /// session's machines — the epoch guard refuses each before any
    /// record is consulted (`InvalidEpoch` guest-side, `StaleResponse`
    /// host-side). Old-session bytes can never match a new-session
    /// ledger — and the same numeric id at the *new* epoch is fresh
    /// work, not a replay.
    #[test]
    fn channel_guest_peer_old_session_frames_refused_after_rehandshake() {
        const EPOCH2: u64 = EPOCH + 1;
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];
        let mut payload = [0u8; 64];

        // Capture an old-session request and its answer verbatim.
        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let mut old_request = [0u8; 256];
        let request_len = drain_tx(&mut channel, &mut old_request);
        peer.feed_rx(&old_request[..request_len]);
        let n = drain_peer_tx(&mut peer, &mut wire);
        let mut old_response = [0u8; 256];
        old_response[..n].copy_from_slice(&wire[..n]);
        let response_len = n;
        channel.feed_rx(&old_response[..response_len]);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );

        // Both ends tear down; the session restarts at a new epoch.
        channel.fail();
        peer.disconnect();
        let (mut channel2, mut peer2) = bound_pair_at(EPOCH2, 0);

        // The captured request on the new guest: `InvalidEpoch`
        // before the ledger is consulted — no record, no answer.
        peer2.feed_rx(&old_request[..request_len]);
        assert_eq!(peer2.stats().requests, 1);
        assert_eq!(peer2.stats().refused, 1);
        assert_eq!(peer2.stats().last_error, Some(RequestError::InvalidEpoch));
        assert!(peer2.plane().inbound().get(id).is_none());
        assert_eq!(peer2.tx_pending(), 0);

        // The captured response on the new host tracker:
        // `StaleResponse` — refused before correlation.
        channel2.feed_rx(&old_response[..response_len]);
        assert_eq!(channel2.stats().registry_responses, 1);
        assert_eq!(channel2.stats().admitted_responses, 0);
        assert_eq!(
            channel2.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::StaleResponse))
        );

        // An old-epoch guest→host request meets the same guard on the
        // new inbound ledger — `InvalidEpoch`, no record.
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0xE1, EPOCH, &mut req);
        channel2.feed_rx(&req[..rn]);
        assert_eq!(
            channel2.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::InvalidEpoch))
        );
        assert!(channel2.inbound().get(0xE1).is_none());

        // The same id at the new epoch is fresh work — the epoch
        // scopes the key, so reuse cannot alias.
        let rn = guest_request_bytes(0xE1, EPOCH2, &mut req);
        channel2.feed_rx(&req[..rn]);
        assert_eq!(channel2.stats().admitted_requests, 1);
        assert_eq!(channel2.inbound().get(0xE1).unwrap().epoch, EPOCH2);

        // And the new session round-trips normally — the reused id
        // correlates only to the new session's record.
        let plen = start_component_bytes(9, &mut payload);
        let id2 = channel2
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        assert_eq!(id2, id); // same number, different epoch-scoped key
        let n = drain_tx(&mut channel2, &mut wire);
        peer2.feed_rx(&wire[..n]);
        assert_eq!(peer2.stats().admitted, 1);
        let n = drain_peer_tx(&mut peer2, &mut wire);
        channel2.feed_rx(&wire[..n]);
        assert_eq!(channel2.stats().admitted_responses, 1);
        assert_eq!(
            channel2.outbound().get(id2).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
    }

    /// Teardown mid-flight: an outbound request is pending when the
    /// transport dies — the record terminalizes `TransportLost`. The
    /// session re-handshakes at a new epoch, the allocator restarts
    /// and issues the *same numeric id*, and the answer the old
    /// session already produced arrives — refused `StaleResponse`
    /// before correlation. The new session's record is uncontaminated
    /// and completes on its own answer.
    #[test]
    fn channel_guest_peer_pending_at_teardown_old_epoch_response_refused() {
        const EPOCH2: u64 = EPOCH + 1;
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];
        let mut payload = [0u8; 64];

        // A request in flight when the transport dies — the guest
        // admitted and queued its answer; the host never saw it.
        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let n = drain_tx(&mut channel, &mut wire);
        peer.feed_rx(&wire[..n]);
        assert!(peer.tx_pending() > 0);
        channel.fail();
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::TransportLost
        );
        peer.disconnect();

        // The session restarts at a new epoch; the allocator restarts
        // and issues the same numeric id — the epoch scopes the key.
        let (mut channel2, mut peer2) = bound_pair_at(EPOCH2, 0);
        let new_id = channel2
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        assert_eq!(new_id, id);
        assert_eq!(channel2.outbound().get(new_id).unwrap().epoch, EPOCH2);

        // The response the dead session already produced — real
        // retained bytes, old epoch — arrives at the new session:
        // refused `StaleResponse`, the new record untouched.
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel2.feed_rx(&wire[..n]);
        assert_eq!(channel2.stats().admitted_responses, 0);
        assert_eq!(channel2.stats().late_responses, 0);
        assert_eq!(channel2.stats().admission_refused, 1);
        assert_eq!(
            channel2.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::StaleResponse))
        );
        assert_eq!(
            channel2.outbound().get(new_id).unwrap().state,
            OutboundRequestState::Pending
        );

        // The new peer's real answer — at the new epoch — completes
        // the new record: the session is uncontaminated.
        let n = drain_tx(&mut channel2, &mut wire);
        peer2.feed_rx(&wire[..n]);
        let n = drain_peer_tx(&mut peer2, &mut wire);
        channel2.feed_rx(&wire[..n]);
        assert_eq!(channel2.stats().admitted_responses, 1);
        assert_eq!(
            channel2.outbound().get(new_id).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
        assert_eq!(peer2.plane().inbound().get(new_id).unwrap().epoch, EPOCH2);
    }

    /// Teardown edge states: `fail()` is idempotent and terminal from
    /// `Init`, `HelloSent`, and `Ready`; a peer HELLO after teardown
    /// is counted and refused. The guest mirrors the discipline —
    /// `disconnect` is idempotent, a HELLO that reaches a
    /// `Reconnecting` machine is refused until `transport_ready`
    /// re-arms it, and `Closed` never reopens.
    #[test]
    fn channel_guest_peer_double_teardown_and_teardown_during_hello() {
        // `fail()` before `arm` — the channel never spoke. Terminal,
        // idempotent, no re-handshake, no peer HELLO admission.
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.fail();
        channel.fail();
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        assert_eq!(channel.handshake().state(), HandshakeState::Reconnecting);
        assert!(channel.arm(0).is_err());
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        assert_eq!(channel.stats().hello_accepted, 0);
        assert_eq!(channel.stats().negotiation_errors, 1);
        assert!(!channel.admission_bound());

        // `fail()` mid-HELLO — armed, then torn down before the peer
        // answered. A late HELLO is counted, refused, never binds.
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        channel.fail();
        channel.fail();
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        assert_eq!(channel.stats().hello_accepted, 0);
        assert_eq!(channel.stats().negotiation_errors, 1);

        // The guest mirror: disconnect before HELLO and disconnect
        // twice are both absorbed; a HELLO reaching the still-`Reconnecting`
        // machine is refused (the transport must re-arm first) — and
        // the endpoint binds normally once re-armed.
        let mut peer = GuestPeer::new(peer_hello(SUPPORTED_FEATURES));
        peer.disconnect();
        peer.disconnect();
        assert_eq!(peer.session().state(), HandshakeState::Reconnecting);
        let mut wire = [0u8; 1024];
        let mut supervisor: GuestChannel =
            GuestChannel::new(local_hello(SUPPORTED_FEATURES), TIMEOUT).unwrap();
        supervisor.arm(0).unwrap();
        let n = drain_tx(&mut supervisor, &mut wire);
        peer.feed_rx(&wire[..n]); // HELLO while `Reconnecting` — refused
        assert_eq!(peer.stats().hellos, 0);
        assert_eq!(peer.stats().negotiation_errors, 1);
        assert_eq!(peer.session().state(), HandshakeState::Reconnecting);
        assert!(!peer.bound());
        peer.reconnect();
        peer.feed_rx(&wire[..n]);
        assert_eq!(peer.stats().hellos, 1);
        assert!(peer.bound());
        assert_eq!(peer.session().state(), HandshakeState::Operational);
        let n = drain_peer_tx(&mut peer, &mut wire);
        supervisor.feed_rx(&wire[..n]);
        assert_eq!(supervisor.negotiation().state(), NegotiationState::Ready);
        assert!(supervisor.admission_bound());

        // `close()` is terminal and idempotent: `ShuttingDown` →
        // `Closed`, then a second close is absorbed, `disconnect` and
        // `transport_ready` are refused, and neither an identical
        // re-delivery nor a hostile re-HELLO reopens the machine.
        let shutdown = shutdown_request_payload();
        let id = supervisor
            .send_request(MessageType::ShutdownGuest, &shutdown, 1_000)
            .unwrap();
        let n = drain_tx(&mut supervisor, &mut wire);
        peer.feed_rx(&wire[..n]);
        assert_eq!(peer.session().state(), HandshakeState::ShuttingDown);
        let n = drain_peer_tx(&mut peer, &mut wire);
        supervisor.feed_rx(&wire[..n]);
        assert_eq!(
            supervisor.outbound().get(id).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
        peer.close();
        assert_eq!(peer.session().state(), HandshakeState::Closed);
        peer.close(); // absorbed — stays `Closed`
        peer.disconnect(); // refused — a `Closed` session never reconnects
        assert_eq!(peer.session().state(), HandshakeState::Closed);
        peer.reconnect(); // `transport_ready` refused — `Closed` is terminal
        assert_eq!(peer.session().state(), HandshakeState::Closed);
        let mut sup_hello = [0u8; 256];
        let shn = encode_hello(&local_hello(SUPPORTED_FEATURES), &mut sup_hello).unwrap();
        peer.feed_rx(&sup_hello[..shn]); // identical re-delivery — ignored
        assert_eq!(peer.session().state(), HandshakeState::Closed);
        assert_eq!(peer.stats().hellos, 1);
        let mut hostile = local_hello(SUPPORTED_FEATURES);
        hostile.session_nonce = 0xDEAD_0001;
        let shn = encode_hello(&hostile, &mut sup_hello).unwrap();
        peer.feed_rx(&sup_hello[..shn]); // changed identity — refused
        assert_eq!(peer.session().state(), HandshakeState::Closed);
        assert_eq!(peer.stats().negotiation_errors, 2);
        assert_eq!(peer.stats().hellos, 1);
    }

    /// Same-machines reconnect at the same epoch: the transport can
    /// flap and the guest *resumes* the retained session — records,
    /// tombstones, and the dedup table persist by design — while the
    /// host side is a fresh channel (its `Negotiation` is terminal).
    /// The pins: `resume_same_epoch` rebinds the plane on the same
    /// binding; an identical re-request replays the retained response
    /// (dedup survives the flap) but the fresh host tracker refuses
    /// that replay `OrphanResponse` until it re-sends the request
    /// itself — after which the retained answer completes it
    /// idempotently; a changed supervisor identity is
    /// `ConflictingHello`, unable to steal the retained session; and
    /// components the flap orphaned stay honestly marked
    /// `ReconciliationRequired` rather than silently trusted.
    #[test]
    fn channel_guest_peer_same_epoch_reconnect_resumes_retained_session() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];
        let mut payload = [0u8; 64];

        // One completed round trip — a terminal record with a retained
        // response on the guest ledger.
        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let mut request = [0u8; 256];
        let request_len = drain_tx(&mut channel, &mut request);
        peer.feed_rx(&request[..request_len]);
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..n]);
        assert_eq!(
            peer.plane().inbound().get(id).unwrap().state,
            InboundRequestState::Completed(StatusCode::OK)
        );
        assert_eq!(
            peer.plane()
                .components()
                .get(ComponentInstanceId::new(9).unwrap())
                .unwrap()
                .state,
            ComponentRegistryState::Running
        );

        // Transport flap at both ends.
        channel.fail();
        peer.disconnect();
        assert_eq!(peer.session().state(), HandshakeState::Reconnecting);
        assert!(!peer.bound());
        // Terminal records survive the flap — the resume semantics
        // dedup depends on — but the orphaned component record is
        // honestly degraded to `ReconciliationRequired`, not trusted.
        assert_eq!(
            peer.plane().inbound().get(id).unwrap().state,
            InboundRequestState::Completed(StatusCode::OK)
        );
        assert_eq!(
            peer.plane()
                .components()
                .get(ComponentInstanceId::new(9).unwrap())
                .unwrap()
                .state,
            ComponentRegistryState::ReconciliationRequired
        );

        // A supervisor that re-HELLOs with a different identity cannot
        // take over the retained session — `ConflictingHello` on the
        // expected-peer check, the guest stays unbound.
        let mut impostor = local_hello(FEATURE_BIDIRECTIONAL_REQUESTS);
        impostor.session_nonce = 0xDEAD_0001;
        let mut hello = [0u8; 256];
        let ihn = encode_hello(&impostor, &mut hello).unwrap();
        peer.reconnect();
        peer.feed_rx(&hello[..ihn]);
        assert_eq!(peer.stats().negotiation_errors, 1);
        assert!(!peer.bound());
        assert_eq!(peer.session().state(), HandshakeState::TransportReady);

        // The real supervisor re-handshakes — fresh channel, same
        // identity, same epoch — the guest resumes its retained
        // session: `resume_same_epoch` on the same binding.
        let mut channel2: GuestChannel =
            GuestChannel::new(local_hello(SUPPORTED_FEATURES), TIMEOUT).unwrap();
        rehandshake(&mut channel2, &mut peer, EPOCH);
        assert_eq!(peer.stats().hellos, 2);
        assert_eq!(peer.plane().inbound().epoch(), EPOCH);
        assert_eq!(
            peer.plane().inbound().get(id).unwrap().state,
            InboundRequestState::Completed(StatusCode::OK)
        );

        // Same retained id, different content — `RequestConflict`:
        // replay protection survives the flap.
        let plen2 = start_component_bytes(30, &mut payload);
        let mut req = [0u8; 256];
        let rn = encode_request_frame(
            MessageType::StartComponent,
            id,
            EPOCH,
            &payload[..plen2],
            V11,
            &mut req,
        )
        .unwrap();
        peer.feed_rx(&req[..rn]);
        assert_eq!(peer.stats().last_error, Some(RequestError::RequestConflict));
        assert_eq!(
            peer.plane().inbound().get(id).unwrap().state,
            InboundRequestState::Completed(StatusCode::OK)
        );

        // A byte-identical retransmission of the original request is
        // the retained session's `DuplicateIdentical` — the retained
        // response replays on the wire…
        peer.feed_rx(&request[..request_len]);
        assert_eq!(peer.stats().duplicates, 1);
        let n = drain_peer_tx(&mut peer, &mut wire);
        assert!(n > 0);
        // …but the *fresh* host tracker never sent that id — the
        // replay is `OrphanResponse`, never correlated.
        channel2.feed_rx(&wire[..n]);
        assert_eq!(channel2.stats().admitted_responses, 0);
        assert_eq!(
            channel2.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::OrphanResponse))
        );

        // The host actually re-sends the request — the same
        // component-9 payload (re-encoded; the conflict probe clobbered
        // the scratch buffer), so its allocator emits the same id —
        // and the guest's dedup replays the retained response, which
        // now correlates and completes the fresh record idempotently.
        let plen = start_component_bytes(9, &mut payload);
        let id2 = channel2
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        assert_eq!(id2, id);
        let n = drain_tx(&mut channel2, &mut wire);
        peer.feed_rx(&wire[..n]);
        assert_eq!(peer.stats().duplicates, 2);
        assert_eq!(peer.stats().admitted, 1); // still just the original admit
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel2.feed_rx(&wire[..n]);
        assert_eq!(channel2.stats().admitted_responses, 1);
        assert_eq!(
            channel2.outbound().get(id2).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );

        // And new work on a fresh id flows on the resumed session.
        let plen3 = start_component_bytes(40, &mut payload);
        let id3 = channel2
            .send_request(MessageType::StartComponent, &payload[..plen3], 1_000)
            .unwrap();
        assert_ne!(id3, id2);
        let n = drain_tx(&mut channel2, &mut wire);
        peer.feed_rx(&wire[..n]);
        assert_eq!(peer.stats().admitted, 2);
        assert_eq!(
            peer.plane().inbound().get(id3).unwrap().state,
            InboundRequestState::Completed(StatusCode::OK)
        );
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel2.feed_rx(&wire[..n]);
        assert_eq!(channel2.stats().admitted_responses, 2);
        assert_eq!(
            channel2.outbound().get(id3).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
    }

    /// The epoch-reset re-handshake on the *same* guest machines: the
    /// `RESET_EPOCH` commit moves the session's epoch
    /// (`ResetCommitted` → `transport_ready` → re-HELLO), the plane's
    /// `start_new_epoch` clears records, tombstones, and registries,
    /// and the correlation-id space restarts. Old-session frames are
    /// refused before ledger lookup (`InvalidEpoch`), a same-id
    /// request at the new epoch is fresh work — never a duplicate of
    /// the cleared record, never a retained-response replay — and the
    /// re-executed operation rebuilds the cleared registry. This is
    /// the guest-restart path where stale state *could* leak; the
    /// machines prove clean.
    #[test]
    fn channel_guest_peer_epoch_reset_rehandshake_starts_clean() {
        const EPOCH2: u64 = EPOCH + 1;
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];
        let mut payload = [0u8; 64];

        // Session 1: a completed component start — terminal record,
        // retained response, registry record.
        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let mut old_request = [0u8; 256];
        let request_len = drain_tx(&mut channel, &mut old_request);
        peer.feed_rx(&old_request[..request_len]);
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..n]);
        assert_eq!(
            peer.plane().inbound().get(id).unwrap().state,
            InboundRequestState::Completed(StatusCode::OK)
        );
        assert_eq!(peer.stats().admitted, 1);

        // A bare new-epoch HELLO at the still-bound session is
        // `FutureEpoch` — refused, the established session unmoved:
        // the epoch is a handshake commitment, not a wire frame away.
        let mut channel2: GuestChannel =
            GuestChannel::new(local_hello_at(SUPPORTED_FEATURES, EPOCH2), TIMEOUT).unwrap();
        channel2.arm(0).unwrap();
        let mut wide = [0u8; 1024];
        let wn = drain_tx(&mut channel2, &mut wide);
        peer.feed_rx(&wide[..wn]);
        assert_eq!(peer.stats().negotiation_errors, 1);
        assert!(peer.bound());
        assert_eq!(peer.session().state(), HandshakeState::Operational);
        assert_eq!(peer.session().epoch(), EPOCH);

        // The host channel dies with the transport; the guest commits
        // the supervisor's epoch reset and re-arms — `ResetCommitted`
        // moves `local.epoch`, disconnects the plane's old binding,
        // and updates the retained `expected_peer` to the new epoch.
        channel.fail();
        peer.commit_epoch_reset(0x5EED_0001, EPOCH2);
        assert_eq!(peer.session().state(), HandshakeState::TransportReady);
        assert_eq!(peer.session().epoch(), EPOCH2);
        assert!(!peer.bound());
        assert_eq!(peer.plane().inbound().epoch(), EPOCH); // still the old binding

        // The re-handshake at the new epoch — the same supervisor
        // identity binds (the reset updated `expected_peer`), and
        // `start_new_epoch` clears every retained record, tombstone,
        // and registry entry.
        rehandshake(&mut channel2, &mut peer, EPOCH2);
        assert_eq!(peer.plane().inbound().epoch(), EPOCH2);
        assert!(peer.plane().inbound().get(id).is_none());
        assert!(peer
            .plane()
            .components()
            .get(ComponentInstanceId::new(9).unwrap())
            .is_none());

        // The captured old-session request on the new session:
        // refused `InvalidEpoch` before the cleared ledger is
        // consulted — silent, no answer on the wire.
        peer.feed_rx(&old_request[..request_len]);
        assert_eq!(peer.stats().last_error, Some(RequestError::InvalidEpoch));
        assert!(peer.plane().inbound().get(id).is_none());
        assert_eq!(peer.tx_pending(), 0);

        // The id space restarted: the fresh channel's first send is
        // the same numeric id — a different epoch-scoped key — and it
        // is admitted as NEW work (a leak would be `DuplicateIdentical`
        // and replay the retained response without executing).
        let id2 = channel2
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        assert_eq!(id2, id);
        let n = drain_tx(&mut channel2, &mut wire);
        peer.feed_rx(&wire[..n]);
        assert_eq!(peer.stats().admitted, 2); // fresh admit, not a dedup hit
        assert_eq!(peer.stats().duplicates, 0);
        let inbound = peer.plane().inbound().get(id2).unwrap();
        assert_eq!(inbound.epoch, EPOCH2);
        assert_eq!(inbound.state, InboundRequestState::Completed(StatusCode::OK));
        // Re-executed, not replayed: the cleared registry rebuilt.
        assert_eq!(
            peer.plane()
                .components()
                .get(ComponentInstanceId::new(9).unwrap())
                .unwrap()
                .state,
            ComponentRegistryState::Running
        );
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel2.feed_rx(&wire[..n]);
        assert_eq!(channel2.stats().admitted_responses, 1);
        assert_eq!(
            channel2.outbound().get(id2).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
    }

    // ─── Wire-fault injection: transport corruption between the peers ──
    //
    // Every test above scripts *frames* — well-formed by construction,
    // or patched in semantically meaningful fields. This section
    // injects the remaining fault class: the byte pipe itself. Between
    // `GuestPeer`'s TX and `GuestChannel`'s RX (and back) the stream is
    // truncated, bit-corrupted, shrunk, duplicated, and polluted
    // mid-session — the virtqueue/serial/DMA failure modes a real
    // bridge sees between two otherwise-healthy endpoints.
    //
    // The wire format carries NO frame integrity field — no CRC, no
    // checksum. The decoder's anchors are the `VGCP` magic and the
    // header's self-consistency (lengths, flag rules, reserved-zero,
    // version/kind bounds); the payload's guards are per-schema field
    // validation (exact lengths, reserved-zero spans, enum ranges,
    // nonzero ids) plus the semantic machines behind admission
    // (epoch/version/binding, dedup fingerprints, response echo
    // cross-checks, the cancel `target_fingerprint`, and the lone real
    // integrity field — `CrashReport`'s FNV `detail_digest`). Every
    // test pins one of two outcomes: machine state byte-identical to a
    // clean run, or a bounded typed refusal — never a wedged
    // half-record. Where a corruption is *indistinguishable* from
    // valid input the test says so and pins the divergence: that is
    // the acceptance surface of an unchecked wire, a GCP spec finding,
    // not a silent pass.

    /// Wire bytes of a `REPORT_CRASH` event — the only payload schema
    /// carrying a real integrity field (`detail_digest`, FNV over the
    /// borrowed detail bytes; sequence/reason are outside its cover).
    fn crash_event_bytes(sequence: u64, detail: &[u8], out: &mut [u8]) -> usize {
        let report = CrashReport {
            sequence,
            guest_logical_tick: 7_000 + sequence,
            scope: CrashScope::Agent,
            kind: CrashKind::AgentFailure,
            reason_code: 0xC0DE,
            detail_digest: diagnostic_digest(detail),
            detail,
        };
        let mut payload = [0u8; 256];
        let plen = report.encode(&mut payload).unwrap();
        encode_event_frame(MessageType::ReportCrash, EPOCH, &payload[..plen], V11, out)
            .unwrap()
    }

    /// (a) Mid-HEADER truncation: the decoder holds the fragment and
    /// emits nothing until the byte pipe resumes — then the frame
    /// decodes byte-identically to a clean run, on both hops.
    #[test]
    fn channel_wire_truncated_mid_header_waits_then_completes_identically() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];
        let mut payload = [0u8; 64];

        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let n = drain_tx(&mut channel, &mut wire);
        assert_eq!(n, 104); // 64 B header + 40 B payload

        // The pipe stalls 30 bytes into the 64-byte header.
        peer.feed_rx(&wire[..30]);
        assert_eq!(peer.stats().frames, 1);
        assert_eq!(peer.stats().admitted, 0);
        assert!(peer.plane().inbound().get(id).is_none());
        // The rest of the same frame resumes the stream: the complete
        // frame emits — no partial bytes ever reached a machine.
        peer.feed_rx(&wire[30..n]);
        assert_eq!(peer.stats().frames, 2);
        assert_eq!(peer.stats().admitted, 1);
        let record = peer.plane().inbound().get(id).unwrap();
        assert_eq!(record.state, InboundRequestState::Completed(StatusCode::OK));
        assert_eq!(record.request_payload_bytes(), &payload[..plen]);
        assert_eq!(
            record.fingerprint,
            request_fingerprint(MessageType::StartComponent, &payload[..plen])
        );

        // Same discipline guest → host: the response frame returns in
        // two pieces across the pipe stall.
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..40]);
        assert_eq!(channel.stats().admitted_responses, 0);
        channel.feed_rx(&wire[40..n]);
        assert_eq!(channel.stats().admitted_responses, 1);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
    }

    /// (a) Mid-PAYLOAD truncation: same discipline inside the body —
    /// and in the guest → host direction on a scripted request.
    #[test]
    fn channel_wire_truncated_mid_payload_waits_then_completes_identically() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];
        let mut payload = [0u8; 64];

        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let n = drain_tx(&mut channel, &mut wire);

        // Header complete (64 B), pipe stalls 26 bytes into the payload.
        peer.feed_rx(&wire[..90]);
        assert_eq!(peer.stats().frames, 1);
        peer.feed_rx(&wire[90..n]);
        assert_eq!(peer.stats().frames, 2);
        assert_eq!(peer.stats().admitted, 1);
        assert_eq!(
            peer.plane().inbound().get(id).unwrap().state,
            InboundRequestState::Completed(StatusCode::OK)
        );

        // Guest → host on a scripted `UNREGISTER_SERVICE` (88 B):
        // stalled 16 bytes into its 24-byte payload, then resumed —
        // the admitted record is identical to a never-truncated run.
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0xE1, EPOCH, &mut req);
        channel.feed_rx(&req[..80]);
        assert_eq!(channel.stats().registry_requests, 0);
        channel.feed_rx(&req[80..rn]);
        assert_eq!(channel.stats().registry_requests, 1);
        assert_eq!(channel.stats().admitted_requests, 1);
        let record = channel.inbound().get(0xE1).unwrap();
        assert_eq!(
            record.fingerprint,
            request_fingerprint(
                MessageType::UnregisterService,
                record.request_payload_bytes()
            )
        );
        assert_eq!(channel.stats().stream_rejected, 0);
    }

    /// (a) The unrepaired truncation: the stream never resumes the
    /// same frame — a transport flap left a stale partial anchored on
    /// its magic, so the NEXT frame's head is absorbed as the
    /// partial's tail. Exactly ONE franken emission results: the stale
    /// header was valid, so the mixed payload meets the schema —
    /// here the absorbed bytes land nonzero in the trailing
    /// reserved-zero span and the ledger refuses `InvalidPayload`
    /// (bounded typed error, no half-record). The absorbed frame
    /// itself never arrives — its head was eaten — and a clean third
    /// frame still admits: the decoder cannot know the old partial
    /// died; that is the documented magic-anchor trade-off of a
    /// no-CRC stream.
    #[test]
    fn channel_wire_truncated_then_new_frame_is_one_bounded_franken() {
        // guest → host: 80 B of an 88 B request, then a heartbeat —
        // the franken payload is `req_payload[0..16] ++ hb[0..8]`; the
        // heartbeat's version bytes land in the payload's trailing
        // reserved span.
        let mut channel = ready_channel(SUPPORTED_FEATURES);
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0xE1, EPOCH, &mut req);
        assert_eq!(rn, 88); // 64 B header + 24 B payload; 80 is mid-payload
        channel.feed_rx(&req[..80]);
        assert_eq!(channel.stats().frames, 1);
        let mut hb = [0u8; 256];
        let bn = heartbeat_at(1, 5_000, &mut hb);
        channel.feed_rx(&hb[..bn]);
        assert_eq!(channel.stats().frames, 2);
        assert_eq!(channel.stats().registry_requests, 1);
        assert_eq!(channel.stats().admitted_requests, 0);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::InvalidPayload(
                PayloadError::ReservedNotZero
            )))
        );
        assert!(channel.inbound().get(0xE1).is_none());
        // The heartbeat never emitted — its head was absorbed into the
        // franken payload, its tail resynced past as noise.
        assert_eq!(channel.stats().admitted_events, 0);
        // No wedge: the next clean heartbeat admits on its own.
        let cn = heartbeat_at(2, 5_001, &mut hb);
        channel.feed_rx(&hb[..cn]);
        assert_eq!(channel.stats().admitted_events, 1);
        assert_eq!(channel.telemetry().heartbeat_floor(), 2);
        assert!(channel.admission_bound());

        // host → guest mirror: 80 B of a 104 B `START_COMPONENT`, then
        // a different whole request — one franken, one bounded refusal,
        // the second request eaten (never a record), and the pending
        // host record ages to its own typed outcome at the deadline.
        let (mut channel, mut peer) = bound_pair(0);
        let mut payload = [0u8; 64];
        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let mut wire = [0u8; 512];
        drain_tx(&mut channel, &mut wire);
        peer.feed_rx(&wire[..80]);
        assert_eq!(peer.stats().frames, 1);
        let plen2 = start_component_bytes(10, &mut payload);
        let mut req2 = [0u8; 256];
        let rn2 = encode_request_frame(
            MessageType::StartComponent,
            0xABCF,
            EPOCH,
            &payload[..plen2],
            V11,
            &mut req2,
        )
        .unwrap();
        peer.feed_rx(&req2[..rn2]);
        // Franken: first request's header + its payload[0..16] +
        // second frame's head — `req2`'s request id lands nonzero in
        // the payload's trailing reserved span → bounded refusal.
        assert_eq!(peer.stats().frames, 2);
        assert_eq!(peer.stats().requests, 1);
        assert_eq!(peer.stats().admitted, 0);
        assert_eq!(peer.stats().refused, 1);
        assert_eq!(
            peer.stats().last_error,
            Some(RequestError::InvalidPayload(PayloadError::ReservedNotZero))
        );
        assert!(peer.plane().inbound().get(id).is_none());
        assert!(peer.plane().inbound().get(0xABCF).is_none());
        // The host record never saw an answer — the request was eaten
        // by the fault, not refused — so it ages to the tracker's own
        // bounded terminal outcome.
        channel.tick(1_000);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::OutcomeUnknown
        );
    }

    /// (a) The self-repairing case: the byte pipe resumes *at the stall
    /// point* — a serial FIFO or ring that checkpoints its write
    /// position, not a frame retransmission. `partial ++ tail` IS the
    /// real frame byte-for-byte; it admits exactly once, identical to
    /// a never-truncated run, and nothing is ever emitted twice.
    #[test]
    fn channel_wire_truncated_tail_resume_completes_identically() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];
        let mut payload = [0u8; 64];

        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let n = drain_tx(&mut channel, &mut wire);
        let mut request = [0u8; 256];
        request[..n].copy_from_slice(&wire[..n]);

        // The pipe stalls 6 bytes into the payload, then resumes
        // exactly where it stopped — the checkpointed tail.
        peer.feed_rx(&request[..70]);
        assert_eq!(peer.stats().frames, 1);
        peer.feed_rx(&request[70..n]);
        // The emission is the real frame — the held head plus the
        // resumed tail are byte-identical to a clean send.
        assert_eq!(peer.stats().frames, 2);
        assert_eq!(peer.stats().admitted, 1);
        assert_eq!(peer.stats().duplicates, 0);
        let record = peer.plane().inbound().get(id).unwrap();
        assert_eq!(record.state, InboundRequestState::Completed(StatusCode::OK));
        assert_eq!(record.request_payload_bytes(), &payload[..plen]);
        assert_eq!(
            record.fingerprint,
            request_fingerprint(MessageType::StartComponent, &payload[..plen])
        );
    }

    /// (a — acceptance surface) The *other* retransmission: a sender
    /// that re-sends the WHOLE frame after a stall does not repair
    /// anything — the held partial's anchor absorbs the resend's head
    /// and one franken emits. Here the schema cannot see the splice:
    /// the resend's header bytes land in nonzero-accepted payload
    /// fields, so the franken is ADMITTED — a phantom component
    /// instance nobody asked for (the sharpest no-CRC blind spot).
    /// Every consequence stays bounded: the ledger retains the record
    /// honestly (payload provably different from sent), the honest
    /// re-delivery is `RequestConflict` (the franken poisoned the
    /// id's fingerprint), the guest's response echoes the corrupted
    /// identity so the host cross-check refuses `RequestConflict`,
    /// and the host record dies `OutcomeUnknown` at its deadline —
    /// never a completion on corrupted bytes.
    #[test]
    fn channel_wire_identical_retransmit_after_truncation_is_a_franken() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];
        let mut payload = [0u8; 64];

        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let n = drain_tx(&mut channel, &mut wire);
        let mut request = [0u8; 256];
        request[..n].copy_from_slice(&wire[..n]);

        // Stall 6 bytes into the payload, then the sender re-sends
        // the whole frame — the resend's first 34 bytes complete the
        // partial into a franken (`req[0..70] ++ req[0..34]`).
        peer.feed_rx(&request[..70]);
        assert_eq!(peer.stats().frames, 1);
        peer.feed_rx(&request[..n]);
        assert_eq!(peer.stats().frames, 2);
        // The franken validates and admits — the splice lands in
        // nonzero-accepted fields, so the ledger retains a record
        // whose payload is provably not what the host sent.
        assert_eq!(peer.stats().admitted, 1);
        let record = peer.plane().inbound().get(id).unwrap();
        assert_eq!(record.state, InboundRequestState::Completed(StatusCode::OK));
        assert_ne!(record.request_payload_bytes(), &payload[..plen]);
        // The franken payload bytes: real payload[0..6], then the
        // resend's own header — 'VGCP' sits inside the composite id.
        let mut franken = [0u8; 40];
        franken[..6].copy_from_slice(&request[64..70]);
        franken[6..].copy_from_slice(&request[..34]);
        assert_eq!(record.request_payload_bytes(), &franken);
        // The guest executed the corruption: the spliced component
        // instance id ('VG' as the id's high bytes) is Running; the
        // real component 9 was never observed.
        let phantom = u64::from_le_bytes(franken[..8].try_into().unwrap());
        assert_eq!(phantom, 0x4756_0000_0000_0009);
        assert!(peer
            .plane()
            .components()
            .get(ComponentInstanceId::new(phantom).unwrap())
            .is_some());
        assert!(peer
            .plane()
            .components()
            .get(ComponentInstanceId::new(9).unwrap())
            .is_none());

        // The honest re-delivery of the real frame is `RequestConflict`
        // — the franken retained the id under a different fingerprint.
        peer.feed_rx(&request[..n]);
        assert_eq!(peer.stats().refused, 1);
        assert_eq!(peer.stats().last_error, Some(RequestError::RequestConflict));

        // The guest's response echoes the corrupted payload — the
        // host's `response_payload_matches_request` cross-check
        // refuses `RequestConflict`; the pending record can never
        // complete on corrupted bytes and dies `OutcomeUnknown`.
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..n]);
        assert_eq!(channel.stats().admitted_responses, 0);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::RequestConflict))
        );
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::Pending
        );
        channel.tick(1_000);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::OutcomeUnknown
        );
        assert!(channel.admission_bound());
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
    }

    /// (b) Single-bit corruption battery over *checked* fields: magic
    /// (pure noise), `total_len` (resync skip), flag rules, reserved
    /// bytes, `request_id = 0` (decode layer), and epoch / service_id /
    /// status / payload schema / the crash digest (typed admission
    /// verdicts). Every refusal lands at its own bounded layer; the
    /// session and ledgers stay byte-identical to a clean run.
    #[test]
    fn channel_wire_bitflip_checked_fields_are_bounded_refusals() {
        let mut channel = ready_channel(SUPPORTED_FEATURES);
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0xE1, EPOCH, &mut req);
        let mut hb = [0u8; 256];
        let mut clean = [0u8; 256];

        // (1) Corrupt the magic — the frame is indistinguishable from
        // console noise: no frame, no verdict, bytes dropped.
        let mut bad = req;
        bad[0] ^= 0x01;
        channel.feed_rx(&bad[..rn]);
        assert_eq!(channel.stats().frames, 1);
        assert_eq!(channel.stats().stream_rejected, 0);
        assert!(channel.stream_stats().dropped >= rn as u64);

        // (2) Corrupt `total_len` into a legal-looking declaration that
        // can never fit the decoder's capacity — the cheap header sanity
        // check skips the marker as `oversized`, resync counted, rather
        // than waiting on 12 KiB that will never arrive.
        let mut bad = req;
        bad[13] = 0x30; // total_len 88 -> 12,376 (> 8 KiB CAP, < 64 KiB max)
        channel.feed_rx(&bad[..rn]);
        assert_eq!(channel.stats().frames, 1);
        assert_eq!(channel.stream_stats().oversized, 1);
        assert!(channel.stream_stats().resyncs >= 1);

        // (3) Corrupt flags: EVENT on a request kind —
        // `InvalidMessageFlags` at decode, before any machine.
        let mut bad = req;
        bad[10] = Flags::EVENT as u8;
        channel.feed_rx(&bad[..rn]);
        assert_eq!(channel.stats().stream_rejected, 1);
        assert_eq!(channel.stats().frames, 1);

        // (4) Corrupt a header reserved byte — `ReservedNotZero`.
        let mut bad = req;
        bad[56] = 0x01;
        channel.feed_rx(&bad[..rn]);
        assert_eq!(channel.stats().stream_rejected, 2);
        assert_eq!(channel.stats().frames, 1);

        // (5) Corrupt request_id to the reserved zero — `InvalidRequestId`.
        let mut bad = req;
        bad[20..28].copy_from_slice(&0u64.to_le_bytes());
        channel.feed_rx(&bad[..rn]);
        assert_eq!(channel.stats().stream_rejected, 3);
        assert_eq!(channel.stats().frames, 1);

        // (6) Corrupt the epoch — decodes fine, the ledger owns the
        // verdict: `InvalidEpoch`, nothing retained.
        let mut bad = req;
        bad[28] ^= 0x01;
        channel.feed_rx(&bad[..rn]);
        assert_eq!(channel.stats().frames, 2);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::InvalidEpoch))
        );
        assert!(channel.inbound().get(0xE1).is_none());

        // (7) Corrupt service_id / status to nonzero — the meta check's
        // `InvalidHeader` on both.
        let mut bad = req;
        bad[36] = 0x01;
        channel.feed_rx(&bad[..rn]);
        assert_eq!(channel.stats().admission_refused, 2);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::InvalidHeader))
        );
        let mut bad = req;
        bad[44] = 0x01;
        channel.feed_rx(&bad[..rn]);
        assert_eq!(channel.stats().admission_refused, 3);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::InvalidHeader))
        );

        // (8) Corrupt a checked payload field — the reserved span —
        // the schema's `ReservedNotZero` at the ledger.
        let mut bad = req;
        bad[rn - 1] = 0x01;
        channel.feed_rx(&bad[..rn]);
        assert_eq!(channel.stats().admission_refused, 4);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::InvalidPayload(
                PayloadError::ReservedNotZero
            )))
        );

        // (9) Corrupt a heartbeat's diagnostic tick beyond the
        // protocol's telemetry bound — the monitor's
        // `InvalidPayload(InvalidTick)`.
        let hn = heartbeat_at(1, 5_000, &mut hb);
        clean[..hn].copy_from_slice(&hb[..hn]);
        clean[72..80].copy_from_slice(&u64::MAX.to_le_bytes());
        channel.feed_rx(&clean[..hn]);
        assert_eq!(channel.stats().admission_refused, 5);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Telemetry(TelemetryError::InvalidPayload(
                PayloadError::InvalidTick
            )))
        );
        assert_eq!(channel.telemetry().heartbeat_floor(), 0);

        // (10) Corrupt inside `REPORT_CRASH` detail — the ONLY real
        // payload integrity field on the wire (FNV `detail_digest`)
        // catches what every other schema would accept: `DigestMismatch`.
        let mut crash = [0u8; 512];
        let cn = crash_event_bytes(1, b"agent blew up at pc=0xdead", &mut crash);
        let last = cn - 1;
        crash[last] ^= 0x01;
        channel.feed_rx(&crash[..cn]);
        assert_eq!(channel.stats().admission_refused, 6);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Telemetry(TelemetryError::InvalidPayload(
                PayloadError::DigestMismatch
            )))
        );
        assert_eq!(channel.telemetry().crash_floor(), 0);

        // The session and both ledgers are exactly as they were — a
        // clean request and heartbeat still admit.
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().admitted_requests, 1);
        channel.feed_rx(&hb[..hn]);
        assert_eq!(channel.stats().admitted_events, 1);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.admission_bound());
    }

    /// (b — acceptance surface) The flip the wire cannot see:
    /// `request_id` is checked for nonzero/reserved only — a
    /// nonzero→nonzero flip IS a different valid request and the
    /// ledger admits it. No CRC exists to say the bytes arrived
    /// corrupt. The divergence is real but bounded: a retained record
    /// for a request nobody sent occupies one epoch-scoped slot until
    /// the epoch dies; the real request still admits on its own id.
    /// Pinned, not silently passed — a GCP spec finding.
    #[test]
    fn channel_wire_bitflip_request_id_creates_a_phantom_record() {
        // guest → host: the corrupted frame carries the real payload
        // with a corrupted correlation id — retained as fresh work.
        let mut channel = ready_channel(SUPPORTED_FEATURES);
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0xE1, EPOCH, &mut req);
        let mut bad = req;
        bad[20] ^= 0x40; // 0xE1 -> 0xA1
        channel.feed_rx(&bad[..rn]);
        assert_eq!(channel.stats().admitted_requests, 1);
        assert_eq!(channel.stats().admission_refused, 0);
        // The phantom: a ledger record for a request nobody sent.
        let phantom = channel.inbound().get(0xA1).unwrap();
        assert!(channel.inbound().get(0xE1).is_none());
        // It is internally consistent — valid schema payload, real
        // fingerprint — the ledger cannot distinguish it.
        assert_eq!(
            phantom.fingerprint,
            request_fingerprint(
                MessageType::UnregisterService,
                phantom.request_payload_bytes()
            )
        );
        // The real request still admits on its own id — two records
        // for one logical send, the bounded divergence.
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().admitted_requests, 2);
        assert!(channel.inbound().get(0xE1).is_some());

        // host → guest mirror: a flipped correlation id crosses to the
        // guest ledger as fresh work — it executes, answers under the
        // flipped id, and the host tracker refuses the echo
        // `OrphanResponse`; the real record ages out `OutcomeUnknown`.
        let (mut channel, mut peer) = bound_pair(0);
        let mut payload = [0u8; 64];
        let mut wire = [0u8; 512];
        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let n = drain_tx(&mut channel, &mut wire);
        let mut bad = [0u8; 512];
        bad[..n].copy_from_slice(&wire[..n]);
        let flipped = id ^ 0x40;
        bad[20] ^= 0x40;
        peer.feed_rx(&bad[..n]);
        // The guest admitted and executed the phantom — component 9 is
        // running guest-side under an id the host never sent.
        assert_eq!(peer.stats().admitted, 1);
        assert!(peer.plane().inbound().get(flipped).is_some());
        assert_eq!(
            peer.plane()
                .components()
                .get(ComponentInstanceId::new(9).unwrap())
                .unwrap()
                .state,
            ComponentRegistryState::Running
        );
        // Its answer is a valid response under the flipped id — and an
        // orphan the moment it reaches the host.
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..n]);
        assert_eq!(channel.stats().admitted_responses, 0);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::OrphanResponse))
        );
        // The real record can never complete now (the guest already
        // consumed the work): the deadline ends it `OutcomeUnknown` —
        // bounded typed outcome, never a wedge.
        channel.tick(1_000);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::OutcomeUnknown
        );
    }

    /// (b — acceptance surface) Corruption of an *echoed* payload
    /// field diverges the two ledgers honestly: the guest commits the
    /// corrupted identity (schema can't tell it apart), its response
    /// echoes it, and the host's `response_payload_matches_request`
    /// cross-check refuses `RequestConflict` — the host never
    /// completes on corrupted data. Bounded: host record expires
    /// `OutcomeUnknown`, guest keeps a phantom component.
    #[test]
    fn channel_wire_bitflip_payload_id_diverges_the_ledgers() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];
        let mut payload = [0u8; 64];

        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let n = drain_tx(&mut channel, &mut wire);
        let mut bad = [0u8; 512];
        bad[..n].copy_from_slice(&wire[..n]);
        // Flip one bit of component_instance_id (payload offset 0 →
        // wire 64): 9 -> 8, still a valid nonzero handle.
        bad[64] ^= 0x01;
        peer.feed_rx(&bad[..n]);
        assert_eq!(peer.stats().admitted, 1);
        // The guest committed the corrupted identity: component 8 ran,
        // component 9 was never observed.
        assert_eq!(
            peer.plane()
                .components()
                .get(ComponentInstanceId::new(8).unwrap())
                .unwrap()
                .state,
            ComponentRegistryState::Running
        );
        assert!(peer
            .plane()
            .components()
            .get(ComponentInstanceId::new(9).unwrap())
            .is_none());
        let corrupted_fp = peer.plane().inbound().get(id).unwrap().fingerprint;
        assert_ne!(
            corrupted_fp,
            request_fingerprint(MessageType::StartComponent, &payload[..plen])
        );

        // The echo cross-check catches it host-side: the response
        // carries component 8 against the retained request's 9 —
        // `RequestConflict`, refused before state changes.
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..n]);
        assert_eq!(channel.stats().admitted_responses, 0);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::RequestConflict))
        );
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::Pending
        );
        channel.tick(1_000);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::OutcomeUnknown
        );
    }

    /// (b — acceptance surface) Telemetry has the same blind spot in
    /// range: a sequence flip inside the validated range is *different
    /// valid telemetry* — the floor moves to a sequence never sent and
    /// real events then go `Stale`/`ConflictingDuplicate`; a tick flip
    /// poisons `TickWentBackwards` until the guest's own monotonic
    /// progression passes the corrupted mark. Bounded, self-healing
    /// divergence — the wire cannot tell corrupted from sent.
    #[test]
    fn channel_wire_bitflip_telemetry_moves_the_floor() {
        let mut channel = ready_channel(SUPPORTED_FEATURES);
        let mut hb = [0u8; 256];

        // seq 1 with its low byte flipped to 3 — valid, admitted,
        // floor moves to a sequence the guest never sent.
        let hn = heartbeat_at(1, 5_001, &mut hb);
        let mut bad = hb;
        bad[64] = 0x03;
        channel.feed_rx(&bad[..hn]);
        assert_eq!(channel.stats().admitted_events, 1);
        assert_eq!(channel.telemetry().heartbeat_floor(), 3);

        // Real sequence 1 is now `Stale` — older than the phantom floor.
        let hn = heartbeat_at(1, 5_001, &mut hb);
        channel.feed_rx(&hb[..hn]);
        assert_eq!(channel.stats().stale_events, 1);
        // Real sequence 3 with its own content is a
        // `ConflictingDuplicate` — the retained seq-3 report differs.
        let hn = heartbeat_at(3, 5_003, &mut hb);
        channel.feed_rx(&hb[..hn]);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Telemetry(
                TelemetryError::ConflictingDuplicate
            ))
        );
        // The guest's own progression heals it: seq 4 admits, floor
        // moves on. Bounded divergence, never corruption of the floor
        // semantics themselves.
        let hn = heartbeat_at(4, 5_004, &mut hb);
        channel.feed_rx(&hb[..hn]);
        assert_eq!(channel.stats().admitted_events, 2);
        assert_eq!(channel.telemetry().heartbeat_floor(), 4);

        // A tick flip poisons the monotonic guard the same way: the
        // corrupted tick is inside the valid range, admitted — then
        // real ticks regress against it and refuse `TickWentBackwards`
        // until the guest's own clock passes the corrupted mark.
        let mut channel = ready_channel(SUPPORTED_FEATURES);
        let hn = heartbeat_at(1, 5_001, &mut hb);
        let mut bad = hb;
        bad[72..80].copy_from_slice(&1_000_000u64.to_le_bytes());
        channel.feed_rx(&bad[..hn]);
        assert_eq!(channel.stats().admitted_events, 1);
        let hn = heartbeat_at(2, 5_002, &mut hb);
        channel.feed_rx(&hb[..hn]);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Telemetry(TelemetryError::TickWentBackwards))
        );
        // Recovery is the guest's own clock, not a reset: a tick past
        // the corrupted mark admits again.
        let hn = heartbeat_at(3, 1_000_001, &mut hb);
        channel.feed_rx(&hb[..hn]);
        assert_eq!(channel.stats().admitted_events, 2);
        assert_eq!(channel.telemetry().heartbeat_floor(), 3);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.admission_bound());
    }

    /// (c) Byte DROP mid-stream — loss, not corruption. Inside the
    /// payload the trailing reserved-zero span is the incidental trip
    /// wire: the following frame's head byte lands nonzero in it and
    /// the schema refuses `ReservedNotZero`. Inside the header the
    /// shifted fields die at decode. Either way the emitted candidate
    /// is bounded-refused — and the frame whose head was consumed is
    /// simply lost, never half-recorded.
    #[test]
    fn channel_wire_byte_drop_mid_stream_is_bounded() {
        // (1) Drop inside the payload: an UnregisterService missing
        // wire byte 70 (a registration-key byte). Emitted payload is
        // shifted with the next frame's head in the reserved tail.
        let mut channel = ready_channel(SUPPORTED_FEATURES);
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0xE1, EPOCH, &mut req);
        let mut hb = [0u8; 256];
        let hn = heartbeat_at(1, 5_000, &mut hb);
        let mut stream = [0u8; 512];
        stream[..70].copy_from_slice(&req[..70]);
        stream[70..rn - 1].copy_from_slice(&req[71..rn]);
        stream[rn - 1..rn - 1 + hn].copy_from_slice(&hb[..hn]);
        channel.feed_rx(&stream[..rn - 1 + hn]);
        assert_eq!(channel.stats().frames, 2);
        assert_eq!(channel.stats().admitted_requests, 0);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::InvalidPayload(
                PayloadError::ReservedNotZero
            )))
        );
        assert!(channel.inbound().get(0xE1).is_none());
        // The heartbeat's head was consumed — it never emitted.
        assert_eq!(channel.stats().admitted_events, 0);
        // The stream is honest afterwards: a clean heartbeat admits.
        let hn2 = heartbeat_at(2, 5_001, &mut hb);
        channel.feed_rx(&hb[..hn2]);
        assert_eq!(channel.stats().admitted_events, 1);

        // (2) Drop inside the header (the version's second byte —
        // wire 5): every header field after the gap shifts, and the
        // composite `header_len` lands at zero — the decoder's cheap
        // sanity check skips the marker before `Frame::decode` even
        // runs (a resync, not a `Rejected`); the next frame's magic
        // resynchronizes and admits normally.
        let resyncs = channel.stream_stats().resyncs;
        let hn = heartbeat_at(3, 5_002, &mut hb);
        stream[..5].copy_from_slice(&req[..5]);
        stream[5..rn - 1].copy_from_slice(&req[6..rn]);
        stream[rn - 1..rn - 1 + hn].copy_from_slice(&hb[..hn]);
        channel.feed_rx(&stream[..rn - 1 + hn]);
        assert_eq!(channel.stats().stream_rejected, 0);
        assert!(channel.stream_stats().resyncs >= resyncs + 2);
        assert_eq!(channel.stats().admitted_events, 2);
        assert_eq!(channel.telemetry().heartbeat_floor(), 3);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.admission_bound());
    }

    /// (d) Byte DUPLICATION mid-stream — the case the reserved tail
    /// does NOT catch: the pushed-out tail byte is itself a reserved
    /// zero, so the emitted payload passes reserved checks with
    /// *shifted* opaque fields and is ADMITTED — a phantom
    /// `UnregisterService` for composite ids nobody sent, retained
    /// under the real request id. The honest re-delivery is then
    /// `RequestConflict` — the id is poisoned for the epoch. This is
    /// the sharpest acceptance-surface pin: a single duplicated byte
    /// writes a divergent record the machines cannot see is wrong.
    #[test]
    fn channel_wire_byte_dup_inside_payload_is_the_acceptance_surface() {
        let mut channel = ready_channel(SUPPORTED_FEATURES);
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0xE1, EPOCH, &mut req);
        assert_eq!(rn, 88);

        // Duplicate wire byte 66 (inside service_id). The emitted
        // 88-byte frame is the request with every payload field after
        // offset 2 shifted by one — all nonzero ids stay nonzero, and
        // the pushed-out last byte is a reserved zero: reserved checks
        // still pass. One noise byte follows.
        let mut stream = [0u8; 512];
        stream[..67].copy_from_slice(&req[..67]);
        stream[67..rn + 1].copy_from_slice(&req[66..rn]);
        channel.feed_rx(&stream[..rn + 1]);
        assert_eq!(channel.stats().frames, 2);
        assert_eq!(channel.stats().admitted_requests, 1);
        assert_eq!(channel.stats().admission_refused, 0);
        let retained = channel.inbound().get(0xE1).unwrap();
        // The retained record carries the corrupted composite payload
        // — provably not what the guest sent.
        assert_eq!(retained.request_payload_bytes(), &stream[64..88]);
        let mut clean_payload = [0u8; 64];
        let plen = {
            let p = UnregisterServicePayload {
                service_id: ServiceId::new(0x515).unwrap(),
                registration_key: ServiceRegistrationKey::new(0xCAFE_0001).unwrap(),
                reason_code: 7,
            }
            .encode()
            .unwrap();
            clean_payload[..p.len()].copy_from_slice(&p);
            p.len()
        };
        assert_ne!(
            retained.fingerprint,
            request_fingerprint(MessageType::UnregisterService, &clean_payload[..plen])
        );

        // The honest re-delivery is `RequestConflict` — the corrupted
        // record poisoned the id for the epoch.
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::RequestConflict))
        );
        // A different request id still admits — the poisoning is
        // scoped to the corrupted id, not the session.
        let rn2 = guest_request_bytes(0xE2, EPOCH, &mut req);
        channel.feed_rx(&req[..rn2]);
        assert_eq!(channel.stats().admitted_requests, 2);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.admission_bound());
    }

    /// (d) Duplication inside the header — shifted fields die at the
    /// same bounded layers: a shifted `total_len` crosses the
    /// decoder's capacity bound and is skipped `oversized`; a shifted
    /// `payload_offset` fails self-consistency and is `Rejected`. The
    /// extra wire byte is counted noise. A header dup cannot reach
    /// admission: every byte after the insertion point shifts, and
    /// the shifted composites trip a structural check — the
    /// checksum-free header's incidental armor.
    #[test]
    fn channel_wire_byte_dup_inside_header_is_bounded() {
        let mut channel = ready_channel(SUPPORTED_FEATURES);
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0xE1, EPOCH, &mut req);
        let mut stream = [0u8; 512];

        // Duplicate wire byte 30 (inside epoch): emitted fields after
        // the insertion shift — `payload_offset` lands at 16,384 and
        // the whole candidate dies `Rejected` at decode.
        stream[..31].copy_from_slice(&req[..31]);
        stream[31..rn + 1].copy_from_slice(&req[30..rn]);
        channel.feed_rx(&stream[..rn + 1]);
        assert_eq!(channel.stats().frames, 1);
        assert_eq!(channel.stats().stream_rejected, 1);
        assert_eq!(channel.stats().admitted_requests, 0);
        assert!(channel.inbound().get(0xE1).is_none());

        // Duplicate wire byte 12 (inside total_len): the declared
        // length becomes 22,616 — over the channel's 8 KiB RX bound,
        // skipped `oversized` rather than waited on; the next frame's
        // magic resyncs cleanly.
        let mut hb = [0u8; 256];
        let hn = heartbeat_at(1, 5_000, &mut hb);
        stream[..13].copy_from_slice(&req[..13]);
        stream[13..rn + 1].copy_from_slice(&req[12..rn]);
        stream[rn + 1..rn + 1 + hn].copy_from_slice(&hb[..hn]);
        channel.feed_rx(&stream[..rn + 1 + hn]);
        assert_eq!(channel.stream_stats().oversized, 1);
        assert_eq!(channel.stats().admitted_events, 1);
        assert_eq!(channel.telemetry().heartbeat_floor(), 1);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.admission_bound());
    }

    /// (e) Garbage injection between frames — console text, a partial
    /// magic, a lone `VGCP`, a `VGCP` with an insane header, and a
    /// fully-formed fake frame. Every non-frame byte is resynced past;
    /// every real frame admits; the one *valid* injected frame is the
    /// acceptance surface again (no authentication): counted honestly.
    #[test]
    fn channel_wire_garbage_prefix_between_frames_resyncs() {
        let mut channel = ready_channel(SUPPORTED_FEATURES);
        let mut req = [0u8; 256];
        let r1 = guest_request_bytes(0xE1, EPOCH, &mut req);
        let mut req2 = [0u8; 256];
        let r2 = guest_request_bytes(0xE2, EPOCH, &mut req2);
        let mut hb = [0u8; 256];
        let mut fake = [0u8; 256];
        let f1 = heartbeat_at(99, 5_099, &mut fake);
        let mut hb2 = [0u8; 256];
        let h2 = heartbeat_at(100, 5_100, &mut hb2);

        let mut stream = [0u8; 1024];
        let mut at = 0usize;
        // Console text, then request A.
        let spew = b"[    3.141] linux console spew\r\n";
        stream[at..at + spew.len()].copy_from_slice(spew);
        at += spew.len();
        stream[at..at + r1].copy_from_slice(&req[..r1]);
        at += r1;
        // A truncated magic — never completes, dropped.
        stream[at..at + 3].copy_from_slice(b"VGC");
        at += 3;
        // Request B.
        stream[at..at + r2].copy_from_slice(&req2[..r2]);
        at += r2;
        // A lone magic with no header — waits, then resyncs.
        stream[at..at + 4].copy_from_slice(b"VGCP");
        at += 4;
        // A magic plus 60 insane bytes — skipped.
        let mut fake_hdr = [0u8; 64];
        fake_hdr[..4].copy_from_slice(b"VGCP");
        stream[at..at + 64].copy_from_slice(&fake_hdr);
        at += 64;
        // A fully-formed fake frame — a valid heartbeat never sent
        // (the acceptance surface: injected == sent on an
        // unauthenticated wire).
        stream[at..at + f1].copy_from_slice(&fake[..f1]);
        at += f1;
        // The real heartbeat.
        stream[at..at + h2].copy_from_slice(&hb2[..h2]);
        at += h2;

        channel.feed_rx(&stream[..at]);
        assert_eq!(channel.stats().registry_requests, 2);
        assert_eq!(channel.stats().admitted_requests, 2);
        assert!(channel.inbound().get(0xE1).is_some());
        assert!(channel.inbound().get(0xE2).is_some());
        // Two events admitted: the injected seq-99 fake (the wire
        // cannot tell it apart) and the real seq-100 heartbeat whose
        // floor lands above it.
        assert_eq!(channel.stats().admitted_events, 2);
        assert_eq!(channel.telemetry().heartbeat_floor(), 100);
        assert_eq!(channel.stats().admission_refused, 0);
        assert!(channel.stream_stats().dropped > 0);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.admission_bound());

        // The heartbeat floor also proves the sequence: a real seq-1
        // heartbeat is `Stale` below the injected floor — the same
        // bounded divergence the bit-flip test pins.
        let h3 = heartbeat_at(1, 5_001, &mut hb);
        channel.feed_rx(&hb[..h3]);
        assert_eq!(channel.stats().stale_events, 1);
    }

    /// RX-capacity edge: one feed larger than the decoder buffer —
    /// the documented overflow rule evicts oldest bytes (counted in
    /// `dropped`); a frame whose bytes got evicted is simply lost,
    /// never half-emitted; the stream resyncs and continues.
    #[test]
    fn channel_wire_single_feed_over_rx_capacity_evicts_oldest() {
        let mut channel = ready_channel(SUPPORTED_FEATURES);
        let mut hb = [0u8; 256];
        let h1 = heartbeat_at(1, 5_000, &mut hb);
        let h2 = heartbeat_at(2, 5_001, &mut hb);

        // 88 B heartbeat + 8.4 KiB of console noise + 88 B heartbeat
        // in ONE feed: the first frame's magic is evicted before the
        // poll ever runs — lost bytes, counted, not corrupted.
        let mut stream = [0u8; 8700];
        stream[..h1].copy_from_slice(&hb[..h1]);
        for byte in &mut stream[h1..h1 + 8400] {
            *byte = b'x';
        }
        stream[h1 + 8400..h1 + 8400 + h2].copy_from_slice(&hb[..h2]);
        channel.feed_rx(&stream[..h1 + 8400 + h2]);
        // Only the second heartbeat emitted; the first is dropped
        // bytes, not a rejected frame.
        assert_eq!(channel.stats().frames, 2);
        assert_eq!(channel.stats().admitted_events, 1);
        assert_eq!(channel.telemetry().heartbeat_floor(), 2);
        assert!(channel.stream_stats().dropped > 8400);
        assert_eq!(channel.stats().stream_rejected, 0);
        // And the stream is still honest afterwards.
        let h3 = heartbeat_at(3, 5_002, &mut hb);
        channel.feed_rx(&hb[..h3]);
        assert_eq!(channel.stats().admitted_events, 2);
        assert_eq!(channel.telemetry().heartbeat_floor(), 3);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.admission_bound());
    }

    /// Extension frames share the same wire — the same acceptance
    /// surface applies under `gcp-exec`: a corrupted `exec_token`
    /// field is the checked surface and fails `InvalidToken`; a
    /// corrupted argv byte is opaque to the schema (any non-NUL bytes
    /// parse) and the command is dispatched and stub-answered. Bounded
    /// either way.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_wire_bitflip_exec_fields_split_checked_from_opaque() {
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_GUEST_EXEC | SUPPORTED_FEATURES), TIMEOUT)
                .unwrap();
        channel.arm(0).unwrap();
        let (hello, hn) = peer_hello_bytes(FEATURE_GUEST_EXEC | SUPPORTED_FEATURES);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);

        // Corrupt the exec_token (payload offset 0 → wire 64) into
        // the reserved value: the checked field — `InvalidToken` at
        // the exec schema, counted.
        let mut cmd = [0u8; 256];
        let cn = exec_command_bytes(0x1234, &mut cmd);
        cmd[64..72].copy_from_slice(&0u64.to_le_bytes());
        channel.feed_rx(&cmd[..cn]);
        assert_eq!(channel.stats().exec_errors, 1);
        assert_eq!(channel.stats().exec_dispatched, 0);

        // Corrupt inside argv ("/bin/true" -> different opaque bytes):
        // accepted — the same acceptance surface as ratified payloads.
        let cn = exec_command_bytes(0x1235, &mut cmd);
        cmd[cn - 1] ^= 0x01; // 'e' -> 'd' inside the arg bytes
        channel.feed_rx(&cmd[..cn]);
        assert_eq!(channel.stats().exec_dispatched, 1);
        assert_eq!(channel.stats().exec_errors, 1);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.admission_bound());
    }

    /// (f) Reorder at the transport boundary. A byte-stream transport
    /// can only reorder at message granularity — a virtqueue pair
    /// completing out of order, a DMA write overtaking another — and
    /// GCP carries no frame-order requirement on work: a request is
    /// correlation-id-keyed, a response the same, so each lands on
    /// its own record in arrival order. What the protocol *does*
    /// order is telemetry, enforced by the monitor's sequence floor
    /// — a late sequence goes `Stale`, never rewinds the floor. And
    /// the one reorder that would matter — an answer before its
    /// question — cannot manufacture correlation: an unknown id is
    /// `OrphanResponse` wherever it lands.
    #[test]
    fn channel_wire_reordered_frames_land_on_their_own_keys() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];
        let mut payload = [0u8; 64];
        let mut stream = [0u8; 512];

        // (1) Two requests delivered B-then-A in ONE feed: both admit
        // in wire order — no ordering requirement exists to violate.
        let plen = start_component_bytes(9, &mut payload);
        let id_a = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let na = drain_tx(&mut channel, &mut wire);
        let mut req_a = [0u8; 256];
        req_a[..na].copy_from_slice(&wire[..na]);
        let plen = start_component_bytes(10, &mut payload);
        let id_b = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let nb = drain_tx(&mut channel, &mut wire);
        let mut req_b = [0u8; 256];
        req_b[..nb].copy_from_slice(&wire[..nb]);

        stream[..nb].copy_from_slice(&req_b[..nb]);
        stream[nb..nb + na].copy_from_slice(&req_a[..na]);
        peer.feed_rx(&stream[..nb + na]);
        assert_eq!(peer.stats().admitted, 2);
        assert_eq!(
            peer.plane().inbound().get(id_a).unwrap().state,
            InboundRequestState::Completed(StatusCode::OK)
        );
        assert_eq!(
            peer.plane().inbound().get(id_b).unwrap().state,
            InboundRequestState::Completed(StatusCode::OK)
        );
        // The guest answered in arrival order — B's response leads —
        // and the host tracker correlates each on its own id anyway.
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..n]);
        assert_eq!(channel.stats().admitted_responses, 2);
        assert_eq!(
            channel.outbound().get(id_a).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
        assert_eq!(
            channel.outbound().get(id_b).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );

        // (2) The reorder that would matter — an answer ahead of its
        // question — stays an orphan: a response for a request id
        // nobody sent is `OrphanResponse` wherever it lands, and the
        // request behind it admits on its own key.
        let mut resp = [0u8; 256];
        let rn = component_response_bytes(0x999, 9, &mut resp);
        let mut req = [0u8; 256];
        let gn = guest_request_bytes(0xE1, EPOCH, &mut req);
        stream[..rn].copy_from_slice(&resp[..rn]);
        stream[rn..rn + gn].copy_from_slice(&req[..gn]);
        channel.feed_rx(&stream[..rn + gn]);
        assert_eq!(channel.stats().admitted_responses, 2);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Request(RequestError::OrphanResponse))
        );
        assert_eq!(channel.stats().admitted_requests, 1);
        assert!(channel.inbound().get(0xE1).is_some());

        // (3) Telemetry is the one place wire order is real, and the
        // monitor owns it — a seq-2 heartbeat ahead of seq-1 admits
        // and lifts the floor; seq-1 behind it is `Stale`, never a
        // rewind. (Equal ticks so only the sequence orders.)
        let mut hb = [0u8; 256];
        let h2 = heartbeat_at(2, 5_001, &mut hb);
        let mut hb1 = [0u8; 256];
        let h1 = heartbeat_at(1, 5_001, &mut hb1);
        stream[..h2].copy_from_slice(&hb[..h2]);
        stream[h2..h2 + h1].copy_from_slice(&hb1[..h1]);
        channel.feed_rx(&stream[..h2 + h1]);
        assert_eq!(channel.stats().admitted_events, 1);
        assert_eq!(channel.stats().stale_events, 1);
        assert_eq!(channel.telemetry().heartbeat_floor(), 2);
        // The stream is honest afterwards — seq-3 lifts the floor.
        let h3 = heartbeat_at(3, 5_002, &mut hb);
        channel.feed_rx(&hb[..h3]);
        assert_eq!(channel.stats().admitted_events, 2);
        assert_eq!(channel.telemetry().heartbeat_floor(), 3);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.admission_bound());
    }

    /// (g) Byte-identical whole-frame duplication in ONE feed — a
    /// virtqueue descriptor replayed, a serial line echoing a burst.
    /// The machines' own dedup absorbs each: the guest ledger's
    /// `DuplicateIdentical` replays the retained response onto the
    /// wire, and the host tracker answers that replay with its own
    /// `DuplicateIdentical`; telemetry dedups silently. Nothing
    /// double-applies anywhere — duplication is a wire statistic,
    /// never a state change.
    #[test]
    fn channel_wire_identical_frame_dup_in_one_feed_is_idempotent() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];
        let mut payload = [0u8; 64];
        let mut stream = [0u8; 512];

        // host → guest: the same request frame twice in one feed —
        // admitted once, deduped once, and BOTH retained-response
        // emissions reach the wire (the original plus the replay).
        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let n = drain_tx(&mut channel, &mut wire);
        stream[..n].copy_from_slice(&wire[..n]);
        stream[n..2 * n].copy_from_slice(&wire[..n]);
        peer.feed_rx(&stream[..2 * n]);
        assert_eq!(peer.stats().admitted, 1);
        assert_eq!(peer.stats().duplicates, 1);
        assert_eq!(peer.stats().frames, 3); // HELLO + request + dup

        let rn = drain_peer_tx(&mut peer, &mut wire);
        channel.feed_rx(&wire[..rn]);
        assert_eq!(channel.stats().admitted_responses, 1);
        assert_eq!(channel.stats().duplicate_responses, 1);
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );

        // guest → host: the same registry request twice in one feed —
        // the ledger's own dedup, same shape as the other direction.
        let mut req = [0u8; 256];
        let gn = guest_request_bytes(0xE1, EPOCH, &mut req);
        stream[..gn].copy_from_slice(&req[..gn]);
        stream[gn..2 * gn].copy_from_slice(&req[..gn]);
        channel.feed_rx(&stream[..2 * gn]);
        assert_eq!(channel.stats().admitted_requests, 1);
        assert_eq!(channel.stats().duplicate_requests, 1);
        assert!(channel.inbound().get(0xE1).is_some());

        // And the same heartbeat twice — the monitor's dedup.
        let mut hb = [0u8; 256];
        let hn = heartbeat_at(1, 5_000, &mut hb);
        stream[..hn].copy_from_slice(&hb[..hn]);
        stream[hn..2 * hn].copy_from_slice(&hb[..hn]);
        channel.feed_rx(&stream[..2 * hn]);
        assert_eq!(channel.stats().admitted_events, 1);
        assert_eq!(channel.stats().duplicate_events, 1);
        assert_eq!(channel.telemetry().heartbeat_floor(), 1);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel.admission_bound());
    }

    /// (h) A frame split across the teardown + re-handshake boundary.
    /// The guest's decoder survives a transport flap the way a real
    /// UART FIFO survives the session above it: a partial request fed
    /// pre-flap stays anchored on its magic, and the re-handshake's
    /// HELLO lands as the partial's tail. One franken emits — a
    /// well-formed request shape meeting the unbound session's
    /// fail-closed `InvalidState` — and the HELLO's head is eaten
    /// with it. The guest then waits on the wire like any dropped
    /// HELLO: the supervisor's legal HELLO retransmission (a re-`arm`
    /// re-queueing the identical committed frame) arrives clean, the
    /// session binds on the retry, and the retained ledgers resume
    /// at the same epoch. Bounded at every step: one typed refusal,
    /// one eaten handshake, one clean retry — never a wedge, never a
    /// record built from mixed bytes.
    #[test]
    fn channel_wire_split_frame_across_teardown_rehandshake() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];
        let mut payload = [0u8; 64];

        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let mut request = [0u8; 256];
        let rn = drain_tx(&mut channel, &mut request);
        assert_eq!(rn, 104);

        // 80 of 104 bytes arrive, then the transport dies mid-frame.
        peer.feed_rx(&request[..80]);
        assert_eq!(peer.stats().frames, 1); // the HELLO only
        channel.fail();
        peer.disconnect();
        peer.reconnect();
        assert_eq!(peer.session().state(), HandshakeState::TransportReady);
        assert!(!peer.bound());

        // The host side is a fresh channel — same supervisor
        // identity, same epoch (a session resume, not a new epoch).
        let mut channel2: GuestChannel =
            GuestChannel::new(local_hello(SUPPORTED_FEATURES), TIMEOUT).unwrap();
        channel2.arm(0).unwrap();
        let hn = drain_tx(&mut channel2, &mut wire);

        // The stale partial eats the HELLO's first 24 bytes: one
        // franken — a well-formed request shape refused `InvalidState`
        // on the unbound session — and the HELLO's tail resyncs past
        // as noise. The session never saw it.
        peer.feed_rx(&wire[..hn]);
        assert_eq!(peer.stats().frames, 2); // HELLO + franken
        assert_eq!(peer.stats().requests, 1);
        assert_eq!(peer.stats().refused, 1);
        assert_eq!(peer.stats().last_error, Some(RequestError::InvalidState));
        assert_eq!(peer.stats().hellos, 1); // the new HELLO never landed
        assert_eq!(peer.session().state(), HandshakeState::TransportReady);
        assert!(!peer.bound());

        // The supervisor's HELLO retransmission — `arm` re-queues the
        // identical frame while `HelloSent` — arrives clean and the
        // session binds on the retry.
        channel2.arm(0).unwrap();
        let hn = drain_tx(&mut channel2, &mut wire);
        peer.feed_rx(&wire[..hn]);
        assert_eq!(peer.stats().hellos, 2);
        assert!(peer.bound());
        assert_eq!(peer.session().state(), HandshakeState::Operational);
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel2.feed_rx(&wire[..n]);
        assert_eq!(channel2.negotiation().state(), NegotiationState::Ready);
        assert!(channel2.admission_bound());
        // Resumed at the same epoch; the 80-byte partial never became
        // a record anywhere.
        assert_eq!(peer.plane().inbound().epoch(), EPOCH);
        assert!(peer.plane().inbound().get(id).is_none());
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::TransportLost
        );

        // The recovered session round-trips — the franken cost one
        // refusal and one re-HELLO, nothing else.
        let plen = start_component_bytes(11, &mut payload);
        let id2 = channel2
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let n = drain_tx(&mut channel2, &mut wire);
        peer.feed_rx(&wire[..n]);
        assert_eq!(peer.stats().admitted, 1);
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel2.feed_rx(&wire[..n]);
        assert_eq!(
            channel2.outbound().get(id2).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
    }

    /// (h) The complementary splice: the old frame's TAIL arrives
    /// post-flap — the partial completes into the *real* stale
    /// request (not a franken), meets the unbound session's
    /// `InvalidState`, and the HELLO right behind it binds in the
    /// same feed. Old-session bytes can't cross the boundary, but
    /// they can't block the new session either — the boundary cost
    /// is one bounded typed refusal, never a wedge.
    #[test]
    fn channel_wire_stale_tail_completes_then_hello_binds() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut wire = [0u8; 512];
        let mut payload = [0u8; 64];

        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let mut request = [0u8; 256];
        let rn = drain_tx(&mut channel, &mut request);
        assert_eq!(rn, 64 + plen);

        peer.feed_rx(&request[..80]);
        assert_eq!(peer.stats().frames, 1);
        channel.fail();
        peer.disconnect();
        peer.reconnect();

        let mut channel2: GuestChannel =
            GuestChannel::new(local_hello(SUPPORTED_FEATURES), TIMEOUT).unwrap();
        channel2.arm(0).unwrap();
        let hn = drain_tx(&mut channel2, &mut wire);

        // req[80..104] ++ HELLO in ONE feed: the completed stale
        // request is refused on the unbound session; the HELLO binds.
        let mut stream = [0u8; 512];
        stream[..24].copy_from_slice(&request[80..104]);
        stream[24..24 + hn].copy_from_slice(&wire[..hn]);
        peer.feed_rx(&stream[..24 + hn]);
        assert_eq!(peer.stats().frames, 3); // HELLO + request + hello
        assert_eq!(peer.stats().requests, 1);
        assert_eq!(peer.stats().refused, 1);
        assert_eq!(peer.stats().last_error, Some(RequestError::InvalidState));
        assert!(peer.plane().inbound().get(id).is_none());
        assert_eq!(peer.stats().hellos, 2);
        assert!(peer.bound());
        assert_eq!(peer.session().state(), HandshakeState::Operational);
        let n = drain_peer_tx(&mut peer, &mut wire);
        channel2.feed_rx(&wire[..n]);
        assert_eq!(channel2.negotiation().state(), NegotiationState::Ready);
        assert!(channel2.admission_bound());
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::TransportLost
        );
    }

    /// (h) The host side of the same boundary — a channel's decoder
    /// dies with the session (`fail()` is terminal; a new session is
    /// a new channel): a partial response fed pre-teardown completes
    /// on the dead channel into a bounded `Inactive` refusal, a
    /// fresh peer HELLO can't resurrect the `Failed` negotiation,
    /// and the pending record already terminalized `TransportLost`.
    /// The stale bytes live only in the dead channel's decoder — a
    /// fresh pair binds clean beside it.
    #[test]
    fn channel_wire_stale_tail_on_dead_channel_is_inert() {
        let mut channel = ready_channel(SUPPORTED_FEATURES);
        let mut payload = [0u8; 64];
        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let mut scratch = [0u8; 256];
        drain_tx(&mut channel, &mut scratch);

        // A partial response lands, then the transport dies with it
        // buffered — the decoder keeps the bytes (they are transport
        // bytes, not session state; teardown is not a flush).
        let mut resp = [0u8; 256];
        let rn = component_response_bytes(id, 9, &mut resp);
        channel.feed_rx(&resp[..40]);
        assert_eq!(channel.stats().frames, 1); // the HELLO only
        channel.fail();
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        assert!(!channel.admission_bound());
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::TransportLost
        );

        // The tail completes on the dead channel — bounded `Inactive`
        // — and a fresh peer HELLO meets the terminal machine.
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        let mut stream = [0u8; 512];
        stream[..rn - 40].copy_from_slice(&resp[40..rn]);
        stream[rn - 40..rn - 40 + hn].copy_from_slice(&hello[..hn]);
        channel.feed_rx(&stream[..rn - 40 + hn]);
        assert_eq!(channel.stats().frames, 3); // HELLO + response + hello
        assert_eq!(channel.stats().registry_responses, 1);
        assert_eq!(channel.stats().admission_refused, 1);
        assert_eq!(
            channel.stats().last_admission_error,
            Some(AdmissionError::Inactive)
        );
        assert_eq!(channel.stats().admitted_responses, 0);
        // The setup HELLO is still the only accepted one — the
        // post-teardown HELLO met the terminal machine, counted as a
        // negotiation rejection, never a reopen.
        assert_eq!(channel.stats().hello_accepted, 1);
        assert_eq!(channel.stats().negotiation_errors, 1);
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);

        // Nothing leaks between channel instances: a fresh pair binds
        // and round-trips with no inherited bytes or records.
        let (mut channel2, mut peer2) = bound_pair(0);
        assert!(channel2.admission_bound());
        let plen = start_component_bytes(9, &mut payload);
        let id2 = channel2
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        let n = drain_tx(&mut channel2, &mut scratch);
        peer2.feed_rx(&scratch[..n]);
        assert_eq!(peer2.stats().admitted, 1);
        let n = drain_peer_tx(&mut peer2, &mut scratch);
        channel2.feed_rx(&scratch[..n]);
        assert_eq!(
            channel2.outbound().get(id2).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
    }

    /// (h) The TX half of the same boundary — a request half-popped
    /// onto the wire when the transport dies: the host record
    /// terminalizes `TransportLost` (a fragment can never correlate
    /// a response), the FIFO reset drops the undelivered tail counted
    /// in `tx_dropped`, and the 50 delivered bytes sit inert in the
    /// guest's decoder — a held partial that emits nothing and can
    /// only ever resolve as the franken/resync cases above.
    #[test]
    fn channel_wire_half_popped_tx_then_teardown_is_bounded() {
        let (mut channel, mut peer) = bound_pair(0);
        let mut payload = [0u8; 64];

        let plen = start_component_bytes(9, &mut payload);
        let id = channel
            .send_request(MessageType::StartComponent, &payload[..plen], 1_000)
            .unwrap();
        assert_eq!(channel.tx_pending(), 104);

        // The guest consumes 50 bytes — mid-payload — then the wire
        // dies: FIFO reset on the host, disconnect on the guest.
        let mut delivered = [0u8; 512];
        for byte in &mut delivered[..50] {
            *byte = channel.pop_tx().unwrap();
        }
        peer.feed_rx(&delivered[..50]);
        assert_eq!(peer.stats().frames, 1); // HELLO only — held partial
        channel.fail();
        channel.clear_tx();
        assert_eq!(channel.stats().tx_dropped, 54); // the unsent tail
        assert_eq!(
            channel.outbound().get(id).unwrap().state,
            OutboundRequestState::TransportLost
        );
        // The 50 delivered bytes are inert: nothing ever emits from a
        // lone partial — the guest machine saw nothing at all.
        assert_eq!(peer.stats().frames, 1);
        assert_eq!(peer.stats().requests, 0);
        assert!(peer.plane().inbound().get(id).is_none());
    }


    // ─── FILE_PUSH channel dispatch (lane-05 round-4) ────────────────

    /// Wire bytes of a FILE_PUSH chunk request via the shipped encoder —
    /// the same shape the QEMU host driver emits.
    #[cfg(feature = "gcp-exec")]
    fn file_push_bytes(
        request_id: u64,
        push_token: u64,
        flags: u32,
        seq: u32,
        off: u32,
        total: u32,
        name: &[u8],
        chunk: &[u8],
        out: &mut [u8],
    ) -> usize {
        let spec = crate::gcp_exec::FilePushChunkSpec {
            push_token,
            flags,
            seq,
            file_off: off,
            total_len: total,
            name,
            chunk,
        };
        crate::guest_control::exec::encode_file_push_chunk_frame(
            &spec, request_id, EPOCH, V10, out,
        )
        .unwrap()
    }

    /// The negotiated session must carry the push bit on both ends —
    /// ready_channel applies the same feature mask to local+peer HELLOs.
    #[cfg(feature = "gcp-exec")]
    const PUSH_FEATS: u64 = FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC
        | FEATURE_GUEST_FILE_PUSH;

    /// Decodes the single FILE_PUSH result frame sitting behind the
    /// HELLO on the TX queue (drains everything, skips the HELLO by its
    /// header total_len).
    #[cfg(feature = "gcp-exec")]
    fn pop_push_result_frame<'a>(tx: &'a [u8], total: usize) -> Frame<'a> {
        let hello_len = u32::from_le_bytes(tx[12..16].try_into().unwrap()) as usize;
        Frame::decode(&tx[hello_len..total]).unwrap()
    }

    /// Deferred mode parks each schema-legal chunk once: the binding
    /// (kernel bridge) takes it for the mailbox round trip.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_deferred_push_parks_chunk_verbatim() {
        let mut channel = ready_channel(PUSH_FEATS);
        channel.set_push_deferred(true);
        let mut cmd = [0u8; 2048];
        let data = [0xCDu8; 64];
        let n = file_push_bytes(
            0x9001, 0xF00D, crate::gcp_exec::FILE_PUSH_FLAG_BEGIN, 0, 0, 2048,
            b"scratch.bin", &data, &mut cmd,
        );
        channel.feed_rx(&cmd[..n]);
        assert_eq!(channel.stats().push_dispatched, 1);
        assert_eq!(channel.stats().push_errors, 0);

        let pending = channel.take_pending_push().expect("chunk must be parked");
        assert_eq!(pending.request_id, 0x9001);
        assert_eq!(pending.push_token, 0xF00D);
        assert_eq!(pending.flags, crate::gcp_exec::FILE_PUSH_FLAG_BEGIN);
        assert_eq!(pending.seq, 0);
        assert_eq!(pending.file_off, 0);
        assert_eq!(pending.total_len, 2048);
        assert_eq!(&pending.name[..pending.name_len], b"scratch.bin");
        assert_eq!(&pending.chunk[..pending.chunk_len], &data[..]);
        // The park consumes the slot exactly once.
        assert!(channel.take_pending_push().is_none());
    }

    /// A second chunk while one is parked earns the typed
    /// DENIED/EAGAIN result on the wire — the single-slot bound.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_deferred_push_second_chunk_eagain() {
        let mut channel = ready_channel(PUSH_FEATS);
        channel.set_push_deferred(true);
        let mut cmd = [0u8; 2048];
        let data = [0xCDu8; 64];
        let n = file_push_bytes(
            0x9010, 0xF00D, crate::gcp_exec::FILE_PUSH_FLAG_BEGIN, 0, 0, 2048,
            b"a.bin", &data, &mut cmd,
        );
        channel.feed_rx(&cmd[..n]);
        let n = file_push_bytes(
            0x9011, 0xF00D, crate::gcp_exec::FILE_PUSH_FLAG_COMMIT, 1, 64, 2048,
            b"", &data, &mut cmd,
        );
        channel.feed_rx(&cmd[..n]);
        assert_eq!(channel.stats().push_dispatched, 2);

        let pending = channel.take_pending_push().expect("first parked");
        assert_eq!(pending.request_id, 0x9010);
        // The second got an on-wire DENIED/EAGAIN (11), never a park.
        let mut tx = [0u8; 2048];
        let total = drain_tx(&mut channel, &mut tx);
        let frame = pop_push_result_frame(&tx, total);
        assert_eq!(frame.header.request_id, 0x9011);
        assert_eq!(frame.header.status, StatusCode::OK);
        let result = crate::gcp_exec::FilePushResult::decode(frame.payload).unwrap();
        assert_eq!(result.status, crate::gcp_exec::GCP_PUSH_ST_DENIED);
        assert_eq!(result.errno, crate::gcp_exec::ERRNO_EAGAIN);
        assert_eq!(result.push_token, 0xF00D);
    }

    /// Without the deferred arm the stub answers every admitted chunk
    /// with the honest DENIED/ENOSYS result — feature-on but executor
    /// absent.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_push_stub_denies_enosys_when_not_deferred() {
        let mut channel = ready_channel(PUSH_FEATS);
        // No set_push_deferred — the stub path.
        let mut cmd = [0u8; 2048];
        let data = [0xCDu8; 64];
        let n = file_push_bytes(
            0x9020, 0xF00E, crate::gcp_exec::FILE_PUSH_FLAG_BEGIN, 0, 0, 64,
            b"a.bin", &data, &mut cmd,
        );
        channel.feed_rx(&cmd[..n]);
        assert_eq!(channel.stats().push_dispatched, 1);
        assert!(channel.take_pending_push().is_none());

        let mut tx = [0u8; 2048];
        let total = drain_tx(&mut channel, &mut tx);
        let frame = pop_push_result_frame(&tx, total);
        let result = crate::gcp_exec::FilePushResult::decode(frame.payload).unwrap();
        assert_eq!(result.status, crate::gcp_exec::GCP_PUSH_ST_DENIED);
        assert_eq!(result.errno, crate::gcp_exec::ERRNO_ENOSYS);
    }

    /// A FILE_PUSH request on a session that never negotiated
    /// `guest_file_push` gets the transport-level INVALID_STATE refusal
    /// (empty payload), same policy as an uncommitted EXEC_COMMAND.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_push_unnegotiated_gets_invalid_state() {
        // Session negotiates exec but not push.
        let mut channel =
            ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC);
        channel.set_push_deferred(true);
        let mut cmd = [0u8; 2048];
        let data = [0xCDu8; 16];
        let n = file_push_bytes(
            0x9030, 0xF00F, crate::gcp_exec::FILE_PUSH_FLAG_BEGIN, 0, 0, 16,
            b"a.bin", &data, &mut cmd,
        );
        channel.feed_rx(&cmd[..n]);
        assert_eq!(channel.stats().push_dispatched, 0);
        assert_eq!(channel.stats().refusal_frames_sent, 1);
        assert!(channel.take_pending_push().is_none());

        let mut tx = [0u8; 2048];
        let total = drain_tx(&mut channel, &mut tx);
        let frame = pop_push_result_frame(&tx, total);
        assert_eq!(frame.header.request_id, 0x9030);
        assert_eq!(frame.header.status, StatusCode::INVALID_STATE);
        assert_eq!(frame.payload.len(), 0);
    }

    /// Malformed chunk payloads are exec-surface errors, never parked
    /// and never dispatched.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_push_malformed_payloads_error_not_dispatch() {
        let mut channel = ready_channel(PUSH_FEATS);
        channel.set_push_deferred(true);
        let mut cmd = [0u8; 2048];
        // seq 0 without the BEGIN flag — schema-illegal.
        let data = [0xCDu8; 16];
        let spec = crate::gcp_exec::FilePushChunkSpec {
            push_token: 0xF010,
            flags: 0,
            seq: 0,
            file_off: 0,
            total_len: 16,
            name: b"a.bin",
            chunk: &data,
        };
        // The encoder itself refuses: build raw bytes by hand instead —
        // header sealed, then the schema-illegal head written verbatim.
        let mut payload = [0u8; 128];
        payload[0..8].copy_from_slice(&0xF010u64.to_le_bytes()); // token
        payload[8..12].copy_from_slice(&0u32.to_le_bytes()); // flags: none (illegal at seq0)
        payload[12..16].copy_from_slice(&0u32.to_le_bytes()); // seq 0
        payload[16..20].copy_from_slice(&0u32.to_le_bytes()); // off 0
        payload[20..24].copy_from_slice(&16u32.to_le_bytes()); // total 16
        payload[24..28].copy_from_slice(&5u32.to_le_bytes()); // name_len
        payload[28..32].copy_from_slice(&16u32.to_le_bytes()); // chunk_len
        payload[32..37].copy_from_slice(b"a.bin");
        payload[64..80].copy_from_slice(&data);
        let n = crate::guest_control::wire::encode_frame(
            Header::new_with_extension_for_version(
                V10,
                crate::gcp_exec::FILE_PUSH_TYPE,
                Flags::from_bits(Flags::EXTENSION).unwrap(),
                0x9040,
                EPOCH,
                0,
                StatusCode::OK,
                0,
                80,
            )
            .unwrap(),
            &[],
            &payload[..80],
            &mut cmd,
        )
        .unwrap();
        let _ = spec; // encoder-side proof that the spec itself is refused
        assert!(spec.encode(&mut [0u8; 128]).is_err());
        channel.feed_rx(&cmd[..n]);
        assert_eq!(channel.stats().push_dispatched, 0);
        // The payload fails classify_exec at the seam — counted on the
        // shared exec error counter (push_errors is for result-encode
        // failures only, same partition as the exec arm).
        assert_eq!(channel.stats().exec_errors, 1);
        assert!(channel.take_pending_push().is_none());
        // Zero bytes reach the wire — a malformed request earns no result.
        let mut tx = [0u8; 2048];
        let total = drain_tx(&mut channel, &mut tx);
        let hello_len = u32::from_le_bytes(tx[12..16].try_into().unwrap()) as usize;
        assert_eq!(total, hello_len);
    }

    /// The binding's answer path: `respond_push_result` encodes one
    /// EXTENSION|RESPONSE|ACK frame carrying the 24-byte result.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_push_respond_result_roundtrip() {
        let mut channel = ready_channel(PUSH_FEATS);
        channel.set_push_deferred(true);
        let mut cmd = [0u8; 2048];
        let data = [0xCDu8; 32];
        let n = file_push_bytes(
            0x9050, 0xF011, crate::gcp_exec::FILE_PUSH_FLAG_BEGIN, 0, 0, 2048,
            b"a.bin", &data, &mut cmd,
        );
        channel.feed_rx(&cmd[..n]);
        let pending = channel.take_pending_push().expect("parked");
        let result = crate::gcp_exec::FilePushResult::acked(0xF011, 32);
        channel.respond_push_result(pending.request_id, &result).unwrap();

        let mut tx = [0u8; 2048];
        let total = drain_tx(&mut channel, &mut tx);
        let frame = pop_push_result_frame(&tx, total);
        assert_eq!(frame.header.message_type, crate::gcp_exec::FILE_PUSH_TYPE);
        assert_eq!(frame.header.request_id, 0x9050);
        assert!(frame.header.flags.contains(Flags::RESPONSE));
        assert!(frame.header.flags.contains(Flags::ACK));
        let dec = crate::gcp_exec::FilePushResult::decode(frame.payload).unwrap();
        assert_eq!(dec.status, crate::gcp_exec::GCP_PUSH_ST_ACKED);
        assert_eq!(dec.written, 32);
    }
<<<<<<< HEAD

    // ─── FILE_PULL channel dispatch (lane-05 round-5) ────────────────

    /// Wire bytes of a FILE_PULL window request via the shipped encoder —
    /// the same shape the QEMU host driver emits (a BEGIN carries the
    /// source name; later windows ask for seq/off + want_len).
    #[cfg(feature = "gcp-exec")]
    fn file_pull_bytes(
        request_id: u64,
        pull_token: u64,
        flags: u32,
        seq: u32,
        off: u32,
        want: u32,
        name: &[u8],
        out: &mut [u8],
    ) -> usize {
        let spec = crate::gcp_exec::FilePullReqSpec {
            pull_token,
            flags,
            seq,
            file_off: off,
            want_len: want,
            name,
        };
        crate::guest_control::exec::encode_file_pull_request_frame(
            &spec, request_id, EPOCH, V10, out,
        )
        .unwrap()
    }

    /// The negotiated session must carry the pull bit on both ends —
    /// pull is an independent bit from exec/push.
    #[cfg(feature = "gcp-exec")]
    const PULL_FEATS: u64 = FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC
        | FEATURE_GUEST_FILE_PULL;

    /// Decodes the single FILE_PULL response frame sitting behind the
    /// HELLO on the TX queue (drains everything, skips the HELLO by its
    /// header total_len).
    #[cfg(feature = "gcp-exec")]
    fn pop_pull_result_frame<'a>(tx: &'a [u8], total: usize) -> Frame<'a> {
        let hello_len = u32::from_le_bytes(tx[12..16].try_into().unwrap()) as usize;
        Frame::decode(&tx[hello_len..total]).unwrap()
    }

    /// Deferred mode parks each schema-legal window request once: the
    /// binding (kernel bridge) takes it for the stage/mailbox path.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_deferred_pull_parks_request_verbatim() {
        let mut channel = ready_channel(PULL_FEATS);
        channel.set_pull_deferred(true);
        let mut cmd = [0u8; 256];
        let n = file_pull_bytes(
            0xA001, 0xF11E, crate::gcp_exec::FILE_PULL_FLAG_BEGIN, 0, 0, 1024,
            b"push.bin", &mut cmd,
        );
        channel.feed_rx(&cmd[..n]);
        assert_eq!(channel.stats().pull_dispatched, 1);
        assert_eq!(channel.stats().pull_errors, 0);
        assert!(channel.pull_pending());

        let pending = channel.take_pending_pull().expect("request must be parked");
        assert_eq!(pending.request_id, 0xA001);
        assert_eq!(pending.pull_token, 0xF11E);
        assert_eq!(pending.flags, crate::gcp_exec::FILE_PULL_FLAG_BEGIN);
        assert_eq!(pending.seq, 0);
        assert_eq!(pending.file_off, 0);
        assert_eq!(pending.want_len, 1024);
        assert_eq!(&pending.name[..pending.name_len], b"push.bin");
        // The park consumes the slot exactly once.
        assert!(channel.take_pending_pull().is_none());
    }

    /// A second window request while one is parked earns the typed
    /// DENIED/EAGAIN response on the wire — the single-slot bound.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_deferred_pull_second_request_eagain() {
        let mut channel = ready_channel(PULL_FEATS);
        channel.set_pull_deferred(true);
        let mut cmd = [0u8; 256];
        let n = file_pull_bytes(
            0xA010, 0xF11F, crate::gcp_exec::FILE_PULL_FLAG_BEGIN, 0, 0, 1024,
            b"a.bin", &mut cmd,
        );
        channel.feed_rx(&cmd[..n]);
        let n = file_pull_bytes(
            0xA011, 0xF11F, 0, 1, 1024, 1024, b"", &mut cmd,
        );
        channel.feed_rx(&cmd[..n]);
        assert_eq!(channel.stats().pull_dispatched, 2);

        let pending = channel.take_pending_pull().expect("first parked");
        assert_eq!(pending.request_id, 0xA010);
        // The second got an on-wire DENIED/EAGAIN (11), never a park.
        let mut tx = [0u8; 2048];
        let total = drain_tx(&mut channel, &mut tx);
        let frame = pop_pull_result_frame(&tx, total);
        assert_eq!(frame.header.request_id, 0xA011);
        assert_eq!(frame.header.status, StatusCode::OK);
        assert_eq!(frame.header.message_type, crate::gcp_exec::FILE_PULL_TYPE);
        let resp = crate::gcp_exec::FilePullResp::decode(frame.payload).unwrap();
        assert_eq!(resp.status, crate::gcp_exec::GCP_PULL_ST_DENIED);
        assert_eq!(resp.errno, crate::gcp_exec::ERRNO_EAGAIN);
        assert_eq!(resp.pull_token, 0xF11F);
    }

    /// Without the deferred arm the stub answers every admitted window
    /// request with the honest DENIED/ENOSYS response — feature-on but
    /// executor absent.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_pull_stub_denies_enosys_when_not_deferred() {
        let mut channel = ready_channel(PULL_FEATS);
        // No set_pull_deferred — the stub path.
        let mut cmd = [0u8; 256];
        let n = file_pull_bytes(
            0xA020, 0xF120, crate::gcp_exec::FILE_PULL_FLAG_BEGIN, 0, 0, 64,
            b"a.bin", &mut cmd,
        );
        channel.feed_rx(&cmd[..n]);
        assert_eq!(channel.stats().pull_dispatched, 1);
        assert!(channel.take_pending_pull().is_none());

        let mut tx = [0u8; 2048];
        let total = drain_tx(&mut channel, &mut tx);
        let frame = pop_pull_result_frame(&tx, total);
        let resp = crate::gcp_exec::FilePullResp::decode(frame.payload).unwrap();
        assert_eq!(resp.status, crate::gcp_exec::GCP_PULL_ST_DENIED);
        assert_eq!(resp.errno, crate::gcp_exec::ERRNO_ENOSYS);
    }

    /// A FILE_PULL request on a session that never negotiated
    /// `guest_file_pull` gets the transport-level INVALID_STATE refusal
    /// (empty payload), same policy as an uncommitted EXEC_COMMAND.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_pull_unnegotiated_gets_invalid_state() {
        // Session negotiates exec but not pull.
        let mut channel =
            ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC);
        channel.set_pull_deferred(true);
        let mut cmd = [0u8; 256];
        let n = file_pull_bytes(
            0xA030, 0xF121, crate::gcp_exec::FILE_PULL_FLAG_BEGIN, 0, 0, 64,
            b"a.bin", &mut cmd,
        );
        channel.feed_rx(&cmd[..n]);
        assert_eq!(channel.stats().pull_dispatched, 0);
        assert_eq!(channel.stats().refusal_frames_sent, 1);
        assert!(channel.take_pending_pull().is_none());

        let mut tx = [0u8; 2048];
        let total = drain_tx(&mut channel, &mut tx);
        let frame = pop_pull_result_frame(&tx, total);
        assert_eq!(frame.header.request_id, 0xA030);
        assert_eq!(frame.header.status, StatusCode::INVALID_STATE);
        assert_eq!(frame.payload.len(), 0);
    }

    /// Malformed window requests are exec-surface errors, never parked
    /// and never dispatched.
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_pull_malformed_payloads_error_not_dispatch() {
        let mut channel = ready_channel(PULL_FEATS);
        channel.set_pull_deferred(true);
        let mut cmd = [0u8; 256];
        // seq 0 without the BEGIN flag — schema-illegal. The encoder
        // refuses it too, so the raw 64-byte head is written verbatim.
        let mut payload = [0u8; 64];
        payload[0..8].copy_from_slice(&0xF122u64.to_le_bytes()); // token
        payload[8..12].copy_from_slice(&0u32.to_le_bytes()); // flags: none (illegal at seq0)
        payload[12..16].copy_from_slice(&0u32.to_le_bytes()); // seq 0
        payload[16..20].copy_from_slice(&0u32.to_le_bytes()); // off 0
        payload[20..24].copy_from_slice(&64u32.to_le_bytes()); // want_len
        payload[24..28].copy_from_slice(&5u32.to_le_bytes()); // name_len (but flags!=BEGIN)
        payload[32..37].copy_from_slice(b"a.bin");
        let n = crate::guest_control::wire::encode_frame(
            Header::new_with_extension_for_version(
                V10,
                crate::gcp_exec::FILE_PULL_TYPE,
                Flags::from_bits(Flags::EXTENSION).unwrap(),
                0xA040,
                EPOCH,
                0,
                StatusCode::OK,
                0,
                64,
            )
            .unwrap(),
            &[],
            &payload[..],
            &mut cmd,
        )
        .unwrap();
        channel.feed_rx(&cmd[..n]);
        assert_eq!(channel.stats().pull_dispatched, 0);
        // The payload fails classify_exec at the seam — counted on the
        // shared exec error counter (pull_errors is for response-encode
        // failures only, same partition as the push arm).
        assert_eq!(channel.stats().exec_errors, 1);
        assert!(channel.take_pending_pull().is_none());
        // Zero bytes reach the wire — a malformed request earns no result.
        let mut tx = [0u8; 2048];
        let total = drain_tx(&mut channel, &mut tx);
        let hello_len = u32::from_le_bytes(tx[12..16].try_into().unwrap()) as usize;
        assert_eq!(total, hello_len);
    }

    /// The binding's answer path: `respond_pull_result` encodes one
    /// EXTENSION|RESPONSE|ACK frame carrying the 40-byte prefix + the
    /// data chunk (the checksum round-trips through the schema decode).
    #[cfg(feature = "gcp-exec")]
    #[test]
    fn channel_pull_respond_result_roundtrip() {
        let mut channel = ready_channel(PULL_FEATS);
        channel.set_pull_deferred(true);
        let mut cmd = [0u8; 256];
        let n = file_pull_bytes(
            0xA050, 0xF123, crate::gcp_exec::FILE_PULL_FLAG_BEGIN, 0, 0, 1024,
            b"a.bin", &mut cmd,
        );
        channel.feed_rx(&cmd[..n]);
        let pending = channel.take_pending_pull().expect("parked");
        let chunk = [0x5Au8; 512];
        let spec = crate::gcp_exec::FilePullRespSpec {
            pull_token: pending.pull_token,
            flags: crate::gcp_exec::FILE_PULL_FLAG_BEGIN,
            seq: 0,
            file_off: 0,
            total_len: 2048,
            status: crate::gcp_exec::GCP_PULL_ST_DATA,
            errno: 0,
            chunk: &chunk,
        };
        channel.respond_pull_result(pending.request_id, &spec).unwrap();

        let mut tx = [0u8; 2048];
        let total = drain_tx(&mut channel, &mut tx);
        let frame = pop_pull_result_frame(&tx, total);
        assert_eq!(frame.header.message_type, crate::gcp_exec::FILE_PULL_TYPE);
        assert_eq!(frame.header.request_id, 0xA050);
        assert!(frame.header.flags.contains(Flags::RESPONSE));
        assert!(frame.header.flags.contains(Flags::ACK));
        let dec = crate::gcp_exec::FilePullResp::decode(frame.payload).unwrap();
        assert_eq!(dec.status, crate::gcp_exec::GCP_PULL_ST_DATA);
        assert_eq!(dec.total_len, 2048);
        assert_eq!(dec.chunk, &chunk[..]);
    }
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
}
