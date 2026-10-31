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
//! - the post-`Ready` **data-plane boundary**: ratified request/response/
//!   event frames driven through `feed_rx` are decoded, classified, and
//!   counted — the `InboundRequestLedger`/`OutboundRequestTracker`/
//!   telemetry-monitor seam that would *admit* them is not bound to this
//!   channel (and no host→guest data emit exists on TX), so the audited
//!   verdict is "counted, never answered". Stream-level fail-closed on
//!   corrupted or oversized declared lengths, duplicate/out-of-order ids
//!   counted rather than deduplicated, `fail()`/`tick`/wire-kind teardown
//!   semantics, and pre-`Ready` data frames classified but never
//!   admitted are pinned so a future ledger binding lands against an
//!   audited baseline.

#[cfg(test)]
mod tests {
    use crate::guest_control::adapter::{
        encode_event_frame, encode_hello, encode_request_frame, encode_response_frame,
        AdapterError,
    };
    use crate::guest_control::channel::{ChannelError, GuestChannel};
    use crate::guest_control::state::{
        select_version, InboundResponse, NegotiationError, NegotiationState,
        VersionSelectionError,
    };
    use crate::guest_control::wire::{
        Flags, Frame, HeartbeatPayload, HelloPayload, MessageType, Role, ServiceId,
        ServiceRegistrationKey, ShutdownGuestPayload, ShutdownGuestResponsePayload,
        ShutdownMode, UnregisterServicePayload, Version, VersionRange,
        FEATURE_BIDIRECTIONAL_REQUESTS, FEATURE_GUEST_EXEC, FEATURE_SERVICE_REGISTRY,
        MAX_GCP_PAYLOAD_LEN, MAX_MESSAGE_LEN,
    };
    #[cfg(feature = "gcp-exec")]
    use crate::guest_control::wire::{encode_frame, Header, StatusCode};

    const EPOCH: u64 = 7;
    const TIMEOUT: u64 = 100;
    const V10: Version = Version { major: 1, minor: 0 };

    /// Local supervisor HELLO for channel tests — advertises
    /// `bidirectional_requests` plus the caller's exec-bit choice.
    fn local_hello(features: u64) -> HelloPayload {
        HelloPayload {
            role: Role::Supervisor,
            versions: VersionRange::new(V10, Version { major: 1, minor: 1 }),
            minimum_acceptable: V10,
            epoch: EPOCH,
            instance_id: 0xAA,
            features,
            max_message_len: MAX_MESSAGE_LEN,
            max_pending_requests: 16,
            session_nonce: 0xAAAA_0001,
        }
    }

    /// Scripted peer (guest-agent) HELLO.
    fn peer_hello(features: u64) -> HelloPayload {
        HelloPayload {
            role: Role::GuestAgent,
            versions: VersionRange::new(V10, Version { major: 1, minor: 1 }),
            minimum_acceptable: V10,
            epoch: EPOCH,
            instance_id: 0xBB,
            features,
            max_message_len: MAX_MESSAGE_LEN,
            max_pending_requests: 16,
            session_nonce: 0xBBBB_0002,
        }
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
    fn channel_heartbeat_is_classified_not_negotiated() {
        // A ratified event that is not HELLO flows to registry
        // classification — the negotiation seam does not claim it and no
        // dispatch exists yet (counted only).
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        let mut buf = [0u8; 128];
        let flags = Flags::from_bits(Flags::EVENT).unwrap();
        let header = crate::guest_control::wire::Header::new_for_version(
            V10,
            crate::guest_control::wire::MessageType::Heartbeat,
            flags,
            0,
            EPOCH,
            0,
            crate::guest_control::wire::StatusCode::OK,
            32,
        )
        .unwrap();
        let n = crate::guest_control::wire::encode_frame(header, &[], &[0u8; 32], &mut buf).unwrap();
        channel.feed_rx(&buf[..n]);
        assert_eq!(channel.stats().registry_events, 1);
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

        // Overlapping range but peer floor above our ceiling: features
        // still commit; the handshake would refuse with MinimumNotMet.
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
        let flags = Flags::from_bits(Flags::EVENT).unwrap();
        let header = crate::guest_control::wire::Header::new_for_version(
            V10,
            crate::guest_control::wire::MessageType::Heartbeat,
            flags,
            0,
            EPOCH,
            0,
            crate::guest_control::wire::StatusCode::OK,
            32,
        )
        .unwrap();
        let hb = crate::guest_control::wire::encode_frame(header, &[], &[0u8; 32], &mut buf)
            .unwrap();
        let mut burst = [0u8; 512];
        burst[..hn].copy_from_slice(&hello[..hn]);
        burst[hn..hn + hb].copy_from_slice(&buf[..hb]);
        channel.feed_rx(&burst[..hn + hb]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(channel.stats().frames, 2);
        assert_eq!(channel.stats().hello_accepted, 1);
        assert_eq!(channel.stats().registry_events, 1);
    }

    // ─── Data-plane boundary post-Ready ──────────────────────────────
    //
    // The negotiation seam commits capability bits; what a `Ready`
    // session can *do* with a data frame is deliberately thin at this
    // seam. `route_frame` classifies every non-HELLO ratified frame into
    // the Request/Response/Event audit counters and stops:
    //
    // - no `InboundRequestLedger`/`OutboundRequestTracker`/telemetry
    //   monitor is bound (state.rs owns their verdicts —
    //   `DuplicateRequest`, `OrphanResponse`, `FeatureNotNegotiated`,
    //   `WrongDirection`, `InvalidEpoch`);
    // - no payload-schema consumer runs for ratified kinds (VGCP v1
    //   carries no frame CRC — payload decode is the consumer's job);
    // - no host→guest data emit exists: TX carries HELLOs, exec
    //   refusals, and — under `gcp-exec` — exec stub results only, the
    //   one real request/response round trip this seam performs.
    //
    // These tests pin that boundary from transport bytes exactly as the
    // SVM binding delivers them, so a future dispatch binding lands
    // against an audited baseline rather than silent behavior.

    const V11: Version = Version { major: 1, minor: 1 };

    /// Arms and completes negotiation, returning the channel in `Ready`
    /// with the local HELLO still queued on TX.
    fn ready_channel(features: u64) -> GuestChannel {
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(features), TIMEOUT).unwrap();
        channel.arm(0).unwrap();
        let (hello, hn) = peer_hello_bytes(features);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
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
    /// request kind.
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
        encode_response_frame(&response, EPOCH, V10, out).unwrap()
    }

    /// Wire bytes of a guest `HEARTBEAT` telemetry event.
    fn guest_heartbeat_bytes(sequence: u64, out: &mut [u8]) -> usize {
        let payload = HeartbeatPayload {
            sequence,
            guest_logical_tick: 1000 + sequence,
            last_health_sequence: 0,
        }
        .encode()
        .unwrap();
        encode_event_frame(MessageType::Heartbeat, EPOCH, &payload, V10, out).unwrap()
    }

    #[test]
    fn channel_post_ready_frames_are_classified_and_accounted() {
        // The post-Ready data surface at this seam: every ratified frame
        // is decoded, classified, and counted — the ledger/dispatch seam
        // that would *admit* them is not bound, so nothing is answered
        // or payload-consumed.
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_SERVICE_REGISTRY);
        let hello_len = channel.tx_pending();
        assert_eq!(channel.stats().frames, 1);

        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0x1001, EPOCH, &mut req);
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().registry_requests, 1);

        let mut resp = [0u8; 256];
        let pn = guest_response_bytes(0x1001, &mut resp);
        channel.feed_rx(&resp[..pn]);
        assert_eq!(channel.stats().registry_responses, 1);

        let mut hb = [0u8; 256];
        let en = guest_heartbeat_bytes(1, &mut hb);
        channel.feed_rx(&hb[..en]);
        assert_eq!(channel.stats().registry_events, 1);

        // The classification verdict is structural — cross-checked
        // against `classify_inbound` on the same wire bytes.
        let decoded = Frame::decode(&req[..rn]).unwrap();
        assert!(matches!(
            crate::guest_control::adapter::classify_inbound(&decoded),
            Ok(crate::guest_control::adapter::InboundClass::Request(_))
        ));

        // Nothing dispatched: no ledger admission, no response
        // generator — TX still holds only the HELLO and the session
        // stays Ready.
        let stats = channel.stats();
        assert_eq!(stats.frames, 4);
        assert_eq!(stats.negotiation_errors, 0);
        assert_eq!(stats.exec_dispatched, 0);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(channel.tx_pending(), hello_len);
    }

    #[test]
    fn channel_classification_is_structural_not_semantic() {
        // Feature-dependency gating (wire-registry.toml
        // `feature_dependencies`) and session-epoch binding are
        // *semantic* verdicts owned by the unwired ledger seam
        // (`RequestError::FeatureNotNegotiated` / `InvalidEpoch`) —
        // classification at this seam is structural only. A
        // `UNREGISTER_SERVICE` request, whose registry row declares a
        // `service_registry` dependency, still counts on a session that
        // never negotiated it; a frame stamped on a foreign epoch still
        // counts. Pinned so the future ledger binding is known to own
        // both verdicts.
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS);
        assert!(!channel
            .negotiation()
            .feature_negotiated(FEATURE_SERVICE_REGISTRY));

        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0x2001, EPOCH, &mut req);
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().registry_requests, 1);

        // Same kind, stamped on a different epoch (guest claims epoch 9
        // against session epoch 7): structural decode does not bind
        // epochs.
        let rn2 = guest_request_bytes(0x2002, EPOCH + 2, &mut req);
        channel.feed_rx(&req[..rn2]);
        assert_eq!(channel.stats().registry_requests, 2);

        assert_eq!(channel.stats().negotiation_errors, 0);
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
        // still classifies.
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().registry_requests, 1);
        assert_eq!(channel.stats().frames, 2);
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
    fn channel_duplicate_and_out_of_order_ids_are_counted_not_admitted() {
        // Dedup, orphan-correlation, and sequence ordering are ledger/
        // tracker/monitor verdicts (state.rs `DuplicateRequest`,
        // `OrphanResponse`, telemetry sequencing) — all unbound here.
        // The channel counts what the wire carried, byte for byte.
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS);
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0x5001, EPOCH, &mut req);
        channel.feed_rx(&req[..rn]);
        channel.feed_rx(&req[..rn]); // byte-identical retransmission
        assert_eq!(channel.stats().registry_requests, 2);

        // A response correlated to a request this channel never sent —
        // no outbound tracker is bound, so it is counted, not matched.
        let mut resp = [0u8; 256];
        let pn = guest_response_bytes(0xBEEF, &mut resp);
        channel.feed_rx(&resp[..pn]);
        assert_eq!(channel.stats().registry_responses, 1);

        // Heartbeat sequence 9 then 4 — the reorder lives inside the
        // payload, which nothing at this seam consumes.
        let mut hb = [0u8; 256];
        let h9 = guest_heartbeat_bytes(9, &mut hb);
        channel.feed_rx(&hb[..h9]);
        let h4 = guest_heartbeat_bytes(4, &mut hb);
        channel.feed_rx(&hb[..h4]);
        assert_eq!(channel.stats().registry_events, 2);

        assert_eq!(channel.stats().negotiation_errors, 0);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
    }

    #[test]
    fn channel_registry_payload_content_is_not_validated_at_this_seam() {
        // VGCP v1 frames carry no CRC: integrity at decode is
        // structural — header lengths, flags, reserved-zero fields.
        // The *payload* of a ratified kind is decoded only by its
        // consumer seam, and no consumer is bound to this channel.
        // Corrupting payload bytes still produces a counted frame — by
        // design at this seam, pinned so the future ledger is known to
        // own the payload verdict. (Contrast: extension classification
        // under `gcp-exec` DOES decode payloads — see
        // `channel_exec_payload_corruption_is_an_exec_error`.)
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS);
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0xA001, EPOCH, &mut req);

        // Corrupt inside the payload (base header is 64 B): zeroing the
        // registration key makes the payload schema-invalid for any
        // consumer — but the frame stays structurally valid.
        req[64 + 8..64 + 16].copy_from_slice(&[0u8; 8]);
        assert!(Frame::decode(&req[..rn]).is_ok());
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().registry_requests, 1);
        assert_eq!(channel.stats().stream_rejected, 0);

        // Proof the corruption is real: the schema decoder rejects the
        // same bytes — a verdict this seam never asked for.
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
    fn channel_shutdown_request_does_not_close_the_channel() {
        // A `SHUTDOWN_GUEST` *request* arriving guest→host is even the
        // wrong direction for the kind (registry: supervisor→guest;
        // `WrongDirection` is the ledger's verdict) — but the point is
        // stronger than direction: no inbound wire kind can close this
        // channel at this seam. Only the transport owner's `fail()`
        // ends the session.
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
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert!(channel
            .negotiation()
            .feature_negotiated(FEATURE_BIDIRECTIONAL_REQUESTS));
        // No bytes fabricated: nothing at this seam turns an inbound
        // kind into an answer or a teardown.
        assert_eq!(channel.tx_pending(), tx_before);
    }

    #[test]
    fn channel_frames_after_fail_are_counted_never_admitted() {
        // `fail()` closes the negotiation terminally; inbound ratified
        // frames afterwards are still decoded and counted — the audit
        // counters record what the wire did — but nothing can admit
        // them: no dispatch exists, and the dead machine negotiates
        // nothing.
        let mut channel = ready_channel(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.fail();
        assert_eq!(channel.negotiation().state(), NegotiationState::Failed);
        assert_eq!(channel.negotiation().negotiated_features(), 0);

        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0x8001, EPOCH, &mut req);
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().registry_requests, 1);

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
    fn channel_pre_ready_request_is_classified_never_admitted() {
        // A data frame cannot be *admitted* before `Ready` because
        // nothing at this seam admits frames at all: it is decoded and
        // counted like any other structurally-valid frame. The
        // sequencing verdict (a request pre-Operational fails ledger
        // admission) belongs to the unbound seams above — pinned here
        // so the early frame is seen to neither advance nor poison the
        // negotiation. For extension kinds the pre-Ready verdict IS
        // implemented: the on-wire INVALID_STATE refusal covered below.
        let mut channel: GuestChannel =
            GuestChannel::new(local_hello(FEATURE_BIDIRECTIONAL_REQUESTS), TIMEOUT).unwrap();

        // Even in `Init` — before the local HELLO exists — the frame
        // is counted and otherwise inert.
        let mut req = [0u8; 256];
        let rn = guest_request_bytes(0x9001, EPOCH, &mut req);
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().registry_requests, 1);
        assert_eq!(channel.negotiation().state(), NegotiationState::Init);
        assert_eq!(channel.stats().negotiation_errors, 0);
        assert_eq!(channel.tx_pending(), 0);

        // During `HelloSent` the same holds; the exchange then commits
        // normally — the early bytes neither helped nor hurt it.
        channel.arm(0).unwrap();
        channel.feed_rx(&req[..rn]);
        assert_eq!(channel.stats().registry_requests, 2);
        assert_eq!(channel.negotiation().state(), NegotiationState::HelloSent);
        let (hello, hn) = peer_hello_bytes(FEATURE_BIDIRECTIONAL_REQUESTS);
        channel.feed_rx(&hello[..hn]);
        assert_eq!(channel.negotiation().state(), NegotiationState::Ready);
        assert_eq!(channel.stats().ready_commits, 1);
        assert_eq!(channel.stats().negotiation_errors, 0);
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
}
