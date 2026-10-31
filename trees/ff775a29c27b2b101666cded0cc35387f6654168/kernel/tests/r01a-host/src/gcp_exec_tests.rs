//! LANE-05 (linux-bridge) — draft GCP-EXEC extension host tests.
//!
//! These tests exercise the **draft** exec extension described in
//! `docs/phase-11_5-gcp-exec-proposal.md` against the exact production
//! sources re-hosted in this crate:
//!
//! - `kernel/src/guest_control/{wire,state,adapter}.rs` — always mounted
//!   (the shipped GCP-1 surface);
//! - `kernel/src/guest_control/exec.rs` + `shared/src/gcp_exec.rs` —
//!   mounted only under this crate's `gcp-exec` feature, mirroring the
//!   kernel feature of the same name (default OFF).
//!
//! The ungated tests at the bottom pin the shipped behavior every build
//! must keep: `EXEC_*` kinds (0x8000..) are experimental extension kinds
//! that `Frame::decode` only admits under `Flags::EXTENSION`, and
//! `adapter::classify_inbound` rejects them with
//! `AdapterError::UnsupportedMessageType` before any dispatch — feature
//! on or off. Even with `gcp-exec` compiled, classification into the
//! registry state machines stays closed; only the opt-in
//! `exec::classify_exec` seam understands the draft kinds.
//!
//! Feature-on tests additionally cover: command/output/result wire
//! roundtrips, the ENOSYS stub dispatch (`ExecResultPayload::
//! not_implemented` — no execution path exists), argv bound enforcement
//! (count, per-arg length, total blob, interior NUL), result field
//! interlocks, flag-shape rejection, and `StreamDecoder` resync past
//! malformed exec frames.

#[cfg(test)]
mod tests {
    use crate::guest_control::adapter::{
        classify_inbound, encode_hello, negotiation_receive_frame, negotiation_send_hello,
        AdapterError, StreamDecoder, StreamPoll,
    };
    use crate::guest_control::state::{Negotiation, NegotiationError, NegotiationState};
    use crate::guest_control::wire::{
        encode_frame, feature_table_mask, DecodeError, Flags, Frame, Header, HelloPayload,
        MessageType, Role, StatusCode, Version, VersionRange, EXTENSION_FEATURE_TABLE,
<<<<<<< HEAD
        FEATURE_BIDIRECTIONAL_REQUESTS, FEATURE_GUEST_EXEC, FEATURE_GUEST_FILE_PULL,
        FEATURE_GUEST_FILE_PUSH, FEATURE_SERVICE_REGISTRY,
=======
        FEATURE_BIDIRECTIONAL_REQUESTS, FEATURE_GUEST_EXEC, FEATURE_GUEST_FILE_PUSH, FEATURE_SERVICE_REGISTRY,
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
        MAX_MESSAGE_LEN, NEGOTIABLE_FEATURES, NEGOTIABLE_FEATURE_TABLE,
    };

    const EPOCH: u64 = 7;
    const REQUEST_ID: u64 = 0x5150;
    const V10: Version = Version { major: 1, minor: 0 };

    /// Draft extension kinds (kept local so the ungated tests never name
    /// `gcp_exec`, which exists only under the feature).
    const EXEC_COMMAND_RAW: u16 = 0x8000;
    const EXEC_OUTPUT_RAW: u16 = 0x8001;

    /// Builds a raw `EXTENSION` frame for an unknown message kind using
    /// only the shipped wire API — the same bytes a guest agent speaking
    /// the draft protocol would emit.
    fn raw_extension_frame(
        raw_type: u16,
        flag_bits: u16,
        request_id: u64,
        payload: &[u8],
        out: &mut [u8],
    ) -> usize {
        let flags = Flags::from_bits(flag_bits).unwrap();
        let header = Header::new_with_extension_for_version(
            V10,
            raw_type,
            flags,
            request_id,
            EPOCH,
            0,
            StatusCode::OK,
            0,
            payload.len() as u32,
        )
        .unwrap();
        encode_frame(header, &[], payload, out).unwrap()
    }

    /// Builds a valid HELLO advertising `features` — max minor is 1 so a
    /// non-zero feature word is legal.
    fn neg_hello(role: Role, instance_id: u64, nonce: u64, features: u64) -> HelloPayload {
        HelloPayload {
            role,
            versions: VersionRange::new(V10, Version { major: 1, minor: 1 }),
            minimum_acceptable: V10,
            epoch: EPOCH,
            instance_id,
            features,
            max_message_len: MAX_MESSAGE_LEN,
            max_pending_requests: 64,
            session_nonce: nonce,
        }
    }

    const SUPERVISOR: (u64, u64) = (0xAA, 0xAAAA_0001);
    const GUEST: (u64, u64) = (0xBB, 0xBBBB_0002);
    const TIMEOUT: u64 = 100;

    // ─── Shipped-behavior gates (compile with and without gcp-exec) ─────

    #[test]
    fn extension_kinds_rejected_by_shipped_classifier() {
        // A well-formed EXEC_COMMAND-shaped extension frame decodes at the
        // wire layer (EXTENSION-flagged unknown kinds are legal envelope
        // bytes) but must never be routed by the ratified classifier.
        let mut out = [0u8; 256];
        for raw in [EXEC_COMMAND_RAW, EXEC_OUTPUT_RAW] {
            let flags = if raw == EXEC_OUTPUT_RAW {
                Flags::EXTENSION | Flags::EVENT
            } else {
                Flags::EXTENSION
            };
            let request_id = if raw == EXEC_OUTPUT_RAW { 0 } else { REQUEST_ID };
            let n = raw_extension_frame(raw, flags, request_id, &[0xAA; 16], &mut out);
            let frame = Frame::decode(&out[..n]).unwrap();
            assert_eq!(
                classify_inbound(&frame),
                Err(AdapterError::UnsupportedMessageType(raw)),
                "extension kind {raw:#06x} must be refused before dispatch"
            );
        }
    }

    #[test]
    fn unflagged_extension_kind_fails_header_construction() {
        // Without EXTENSION the header layer refuses to even *build* an
        // unknown-kind frame — the flag is the extension-space permit.
        let flags = Flags::empty();
        assert_eq!(
            Header::new_with_extension_for_version(
                V10,
                EXEC_COMMAND_RAW,
                flags,
                REQUEST_ID,
                EPOCH,
                0,
                StatusCode::OK,
                0,
                0,
            ),
            Err(DecodeError::UnknownMessageType)
        );
    }

    #[test]
    fn unflagged_extension_kind_rejected_at_decode_and_resyncs() {
        // Corrupt a valid extension frame by clearing EXTENSION on the
        // wire: Frame::decode must reject UnknownMessageType and the
        // stream decoder must resync to the next candidate marker.
        let mut good = [0u8; 256];
        let n = raw_extension_frame(
            EXEC_COMMAND_RAW,
            Flags::EXTENSION,
            REQUEST_ID,
            &[0u8; 8],
            &mut good,
        );
        let mut stripped = good;
        stripped[10] = 0; // flags low byte: drop EXTENSION (bit 4)
        stripped[11] = 0;

        let mut decoder: StreamDecoder = StreamDecoder::new();
        decoder.push(b"[    1.234567] guest console noise\r\n");
        decoder.push(&stripped[..n]);
        decoder.push(&good[..n]);
        assert_eq!(
            decoder.poll(),
            StreamPoll::Rejected(DecodeError::UnknownMessageType)
        );
        assert_eq!(decoder.poll(), StreamPoll::Ready);
        let frame = decoder.frame().unwrap();
        assert_eq!(frame.header.message_type, EXEC_COMMAND_RAW);
        assert_eq!(
            classify_inbound(&frame),
            Err(AdapterError::UnsupportedMessageType(EXEC_COMMAND_RAW))
        );
        assert!(decoder.stats().resyncs >= 2); // console text + bad marker
    }

    #[test]
    fn extension_frame_survives_stream_but_never_dispatches() {
        // Honest transport seam: StreamDecoder's job is frame integrity,
        // not admission — a syntactically valid extension frame arrives
        // Ready and is then refused by classification.
        let mut out = [0u8; 256];
        let n = raw_extension_frame(
            EXEC_COMMAND_RAW,
            Flags::EXTENSION,
            REQUEST_ID,
            &[7u8; 24],
            &mut out,
        );
        let mut decoder: StreamDecoder = StreamDecoder::new();
        decoder.push(&out[..n]);
        assert_eq!(decoder.poll(), StreamPoll::Ready);
        let frame = decoder.frame().unwrap();
        assert_eq!(
            classify_inbound(&frame),
            Err(AdapterError::UnsupportedMessageType(EXEC_COMMAND_RAW))
        );
    }

    #[test]
    fn oversized_declared_frame_is_skipped_by_stream() {
        // A declared total_len beyond the decoder capacity is skipped as
        // oversized rather than accumulated — the stream bound holds for
        // extension kinds too.
        let mut out = [0u8; 256];
        let n = raw_extension_frame(
            EXEC_COMMAND_RAW,
            Flags::EXTENSION,
            REQUEST_ID,
            &[0u8; 80],
            &mut out,
        );
        assert_eq!(n, 144);
        let mut decoder = StreamDecoder::<96>::new();
        decoder.push(&out[..96]);
        assert_eq!(decoder.poll(), StreamPoll::NeedMore);
        assert_eq!(decoder.stats().oversized, 1);
        // A legal registry frame behind it is still delivered.
        let mut small = [0u8; 128];
        let sn = {
            let flags = Flags::from_bits(Flags::EVENT).unwrap();
            let header = Header::new_for_version(
                V10,
                MessageType::Heartbeat,
                flags,
                0,
                EPOCH,
                0,
                StatusCode::OK,
                32,
            )
            .unwrap();
            encode_frame(header, &[], &[0u8; 32], &mut small).unwrap()
        };
        decoder.push(&small[..sn]);
        assert_eq!(decoder.poll(), StreamPoll::Ready);
    }

    // ─── HELLO / capability negotiation seam (feature-independent) ─────
    //
    // The `Negotiation` machine in `state` is the adapter's bring-up gate:
    // Init → HelloSent → CapsExchanged → Ready(negotiated bits), with a
    // deadline and a terminal Failed. These tests pin the seam itself;
    // `exec_enabled` below adds the exec-bit admission coverage.

    #[test]
    fn negotiation_happy_path_commits_intersection() {
        // Both sides offer BIDIRECTIONAL; only it can be negotiated. The
        // supervisor also offers SERVICE_REGISTRY but the peer does not —
        // it must be masked out of the committed set.
        let local = neg_hello(
            Role::Supervisor,
            SUPERVISOR.0,
            SUPERVISOR.1,
            FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_SERVICE_REGISTRY,
        );
        let peer = neg_hello(
            Role::GuestAgent,
            GUEST.0,
            GUEST.1,
            FEATURE_BIDIRECTIONAL_REQUESTS,
        );
        let mut neg = Negotiation::new(local, TIMEOUT).unwrap();
        assert_eq!(neg.state(), NegotiationState::Init);
        assert_eq!(
            neg.offered_features(),
            FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_SERVICE_REGISTRY
        );
        assert_eq!(neg.negotiated_features(), 0);
        assert!(!neg.feature_negotiated(FEATURE_BIDIRECTIONAL_REQUESTS));

        // Commit the local HELLO: state advances, deadline is fixed.
        let sent = neg.local_hello_to_send(10).unwrap();
        assert_eq!(sent, local);
        assert_eq!(neg.state(), NegotiationState::HelloSent);
        assert_eq!(neg.deadline(), 10 + TIMEOUT);
        // Identical re-emit is legal for retransmission; deadline unmoved.
        assert_eq!(neg.local_hello_to_send(11).unwrap(), local);
        assert_eq!(neg.deadline(), 10 + TIMEOUT);

        neg.receive_hello(peer).unwrap();
        assert_eq!(neg.state(), NegotiationState::CapsExchanged);
        assert_eq!(neg.peer_hello(), Some(peer));
        // Intersection is computed but not yet committed.
        assert_eq!(neg.negotiated_features(), 0);
        assert!(!neg.feature_negotiated(FEATURE_BIDIRECTIONAL_REQUESTS));

        let committed = neg.commit().unwrap();
        assert_eq!(committed, FEATURE_BIDIRECTIONAL_REQUESTS);
        assert_eq!(neg.state(), NegotiationState::Ready);
        assert_eq!(neg.negotiated_features(), FEATURE_BIDIRECTIONAL_REQUESTS);
        assert!(neg.feature_negotiated(FEATURE_BIDIRECTIONAL_REQUESTS));
        assert!(!neg.feature_negotiated(FEATURE_SERVICE_REGISTRY));
    }

    #[test]
    fn negotiation_rejects_duplicate_hello() {
        let local = neg_hello(
            Role::Supervisor,
            SUPERVISOR.0,
            SUPERVISOR.1,
            FEATURE_BIDIRECTIONAL_REQUESTS,
        );
        let peer = neg_hello(
            Role::GuestAgent,
            GUEST.0,
            GUEST.1,
            FEATURE_BIDIRECTIONAL_REQUESTS,
        );
        let mut neg = Negotiation::new(local, TIMEOUT).unwrap();
        neg.local_hello_to_send(0).unwrap();
        neg.receive_hello(peer).unwrap();
        // Byte-identical repeat after acceptance is refused but harmless.
        assert_eq!(
            neg.receive_hello(peer),
            Err(NegotiationError::DuplicateHello)
        );
        assert_eq!(neg.state(), NegotiationState::CapsExchanged);
        neg.commit().unwrap();
        assert_eq!(
            neg.receive_hello(peer),
            Err(NegotiationError::DuplicateHello)
        );
        assert_eq!(neg.state(), NegotiationState::Ready);
        // A *different* second HELLO contradicts the accepted peer and
        // fails the session closed.
        let mut neg = Negotiation::new(local, TIMEOUT).unwrap();
        neg.local_hello_to_send(0).unwrap();
        neg.receive_hello(peer).unwrap();
        let other = neg_hello(
            Role::GuestAgent,
            0xCC,
            0xCCCC_0003,
            FEATURE_BIDIRECTIONAL_REQUESTS,
        );
        assert_eq!(
            neg.receive_hello(other),
            Err(NegotiationError::ConflictingHello)
        );
        assert_eq!(neg.state(), NegotiationState::Failed);
    }

    #[test]
    fn negotiation_masks_unoffered_and_unknown_bits() {
        // A peer advertising the whole negotiable table still gets only
        // the local offer; nothing outside the table can ever appear.
        let local = neg_hello(
            Role::Supervisor,
            SUPERVISOR.0,
            SUPERVISOR.1,
            FEATURE_BIDIRECTIONAL_REQUESTS,
        );
        let peer = neg_hello(Role::GuestAgent, GUEST.0, GUEST.1, NEGOTIABLE_FEATURES);
        let mut neg = Negotiation::new(local, TIMEOUT).unwrap();
        neg.local_hello_to_send(0).unwrap();
        neg.receive_hello(peer).unwrap();
        assert_eq!(neg.commit().unwrap(), FEATURE_BIDIRECTIONAL_REQUESTS);
        // The mask itself is closed: no bit outside the build's tables
        // can survive into a negotiated set.
        assert_eq!(u64::MAX & NEGOTIABLE_FEATURES, NEGOTIABLE_FEATURES);
        assert_eq!(
            feature_table_mask(NEGOTIABLE_FEATURE_TABLE)
                | feature_table_mask(EXTENSION_FEATURE_TABLE),
            NEGOTIABLE_FEATURES
        );
    }

    #[test]
    fn negotiation_timeout_fails_closed() {
        let local = neg_hello(
            Role::Supervisor,
            SUPERVISOR.0,
            SUPERVISOR.1,
            FEATURE_BIDIRECTIONAL_REQUESTS,
        );
        let mut neg = Negotiation::new(local, TIMEOUT).unwrap();
        neg.local_hello_to_send(50).unwrap(); // deadline = 150
        assert_eq!(neg.tick(149), Ok(()));
        assert_eq!(neg.tick(150), Err(NegotiationError::Timeout));
        assert_eq!(neg.state(), NegotiationState::Failed);
        // Failed is terminal: a late peer HELLO is refused and further
        // ticks change nothing.
        let peer = neg_hello(
            Role::GuestAgent,
            GUEST.0,
            GUEST.1,
            FEATURE_BIDIRECTIONAL_REQUESTS,
        );
        assert_eq!(
            neg.receive_hello(peer),
            Err(NegotiationError::InvalidTransition)
        );
        assert_eq!(neg.tick(10_000), Ok(()));
        assert_eq!(neg.state(), NegotiationState::Failed);
        // The same deadline also bounds a stalled CapsExchanged.
        let mut neg = Negotiation::new(local, TIMEOUT).unwrap();
        neg.local_hello_to_send(0).unwrap();
        neg.receive_hello(peer).unwrap();
        assert_eq!(neg.tick(TIMEOUT), Err(NegotiationError::Timeout));
        assert_eq!(neg.state(), NegotiationState::Failed);
        // Ready is beyond the deadline's reach — the negotiated set
        // stays committed until an explicit `fail`.
        let mut neg = Negotiation::new(local, TIMEOUT).unwrap();
        neg.local_hello_to_send(0).unwrap();
        neg.receive_hello(peer).unwrap();
        neg.commit().unwrap();
        assert_eq!(neg.tick(10_000), Ok(()));
        assert_eq!(neg.state(), NegotiationState::Ready);
        neg.fail();
        assert_eq!(neg.state(), NegotiationState::Failed);
        assert_eq!(neg.negotiated_features(), 0);
    }

    #[test]
    fn negotiation_requires_send_first_and_valid_deadline() {
        let local = neg_hello(
            Role::Supervisor,
            SUPERVISOR.0,
            SUPERVISOR.1,
            FEATURE_BIDIRECTIONAL_REQUESTS,
        );
        let peer = neg_hello(
            Role::GuestAgent,
            GUEST.0,
            GUEST.1,
            FEATURE_BIDIRECTIONAL_REQUESTS,
        );
        // A zero timeout can never bound a negotiation.
        assert!(matches!(
            Negotiation::new(local, 0),
            Err(NegotiationError::InvalidDeadline)
        ));
        // Peer HELLO before the local send commit is a sequencing error.
        let mut neg = Negotiation::new(local, TIMEOUT).unwrap();
        assert_eq!(
            neg.receive_hello(peer),
            Err(NegotiationError::InvalidTransition)
        );
        assert_eq!(neg.state(), NegotiationState::Init);
        // Logical-time regression is refused on both input paths.
        neg.local_hello_to_send(10).unwrap();
        assert_eq!(neg.tick(9), Err(NegotiationError::TickWentBackwards));
        assert_eq!(
            neg.local_hello_to_send(9),
            Err(NegotiationError::TickWentBackwards)
        );
        // A peer claiming our own role is contradictory — fail closed.
        let mut neg = Negotiation::new(local, TIMEOUT).unwrap();
        neg.local_hello_to_send(0).unwrap();
        let same_role = neg_hello(Role::Supervisor, 0xEE, 0xEEEE_0004, 0);
        assert_eq!(
            neg.receive_hello(same_role),
            Err(NegotiationError::InvalidRole)
        );
        assert_eq!(neg.state(), NegotiationState::Failed);
        // Same for a stale epoch.
        let mut neg = Negotiation::new(local, TIMEOUT).unwrap();
        neg.local_hello_to_send(0).unwrap();
        let mut stale = peer;
        stale.epoch = EPOCH - 1;
        assert_eq!(
            neg.receive_hello(stale),
            Err(NegotiationError::StaleEpoch)
        );
        assert_eq!(neg.state(), NegotiationState::Failed);
    }

    #[test]
    fn negotiation_wire_glue_roundtrip_over_stream() {
        let local = neg_hello(
            Role::Supervisor,
            SUPERVISOR.0,
            SUPERVISOR.1,
            FEATURE_BIDIRECTIONAL_REQUESTS,
        );
        let peer = neg_hello(
            Role::GuestAgent,
            GUEST.0,
            GUEST.1,
            FEATURE_BIDIRECTIONAL_REQUESTS,
        );
        let mut neg = Negotiation::new(local, TIMEOUT).unwrap();
        // Send half: the seam emits a decodable Hello EVENT frame.
        let mut out = [0u8; 256];
        let n = negotiation_send_hello(&mut neg, 0, &mut out).unwrap();
        assert_eq!(neg.state(), NegotiationState::HelloSent);
        let frame = Frame::decode(&out[..n]).unwrap();
        assert_eq!(frame.header.message_type, MessageType::Hello.raw());
        assert!(frame.header.flags.contains(Flags::EVENT));
        // Receive half: the peer HELLO arrives on the shared console
        // stream behind printable noise, like the linux-bridge UART.
        let mut peer_bytes = [0u8; 256];
        let pn = encode_hello(&peer, &mut peer_bytes).unwrap();
        let mut decoder: StreamDecoder = StreamDecoder::new();
        decoder.push(b"[    0.000123] agent up\r\n");
        decoder.push(&peer_bytes[..pn]);
        assert_eq!(decoder.poll(), StreamPoll::Ready);
        let inbound = decoder.frame().unwrap();
        assert_eq!(
            negotiation_receive_frame(&mut neg, &inbound),
            Ok(true)
        );
        assert_eq!(neg.state(), NegotiationState::CapsExchanged);
        // A non-HELLO frame is untouched by the seam.
        let mut hb = [0u8; 128];
        let hn = {
            let flags = Flags::from_bits(Flags::EVENT).unwrap();
            let header = Header::new_for_version(
                V10,
                MessageType::Heartbeat,
                flags,
                0,
                EPOCH,
                0,
                StatusCode::OK,
                32,
            )
            .unwrap();
            encode_frame(header, &[], &[0u8; 32], &mut hb).unwrap()
        };
        let hframe = Frame::decode(&hb[..hn]).unwrap();
        assert_eq!(negotiation_receive_frame(&mut neg, &hframe), Ok(false));
        assert_eq!(neg.commit().unwrap(), FEATURE_BIDIRECTIONAL_REQUESTS);
        assert_eq!(neg.state(), NegotiationState::Ready);
    }

    #[cfg(not(feature = "gcp-exec"))]
    use crate::guest_control::wire::PayloadError;

    /// Without `gcp-exec` the extension bit is just another unknown bit:
    /// it is absent from the negotiable mask/table and fails HELLO
    /// validation, so it can never be offered, accepted, or negotiated.
    #[cfg(not(feature = "gcp-exec"))]
    #[test]
    fn exec_feature_bit_unknown_without_gcp_exec() {
        assert_eq!(FEATURE_GUEST_EXEC & NEGOTIABLE_FEATURES, 0);
        assert!(EXTENSION_FEATURE_TABLE.is_empty());
        let hello = neg_hello(
            Role::Supervisor,
            SUPERVISOR.0,
            SUPERVISOR.1,
            FEATURE_GUEST_EXEC,
        );
        assert_eq!(
            hello.validate(),
            Err(PayloadError::UnsupportedFeatures)
        );
        assert!(matches!(
            Negotiation::new(hello, TIMEOUT),
            Err(NegotiationError::InvalidHello(
                PayloadError::UnsupportedFeatures
            ))
        ));
    }

    // ─── Feature-on draft coverage ──────────────────────────────────────

    #[cfg(feature = "gcp-exec")]
    mod exec_enabled {
        use super::*;
        use crate::gcp_exec::{
            ExecCommand, ExecCommandSpec, ExecError, ExecOutput, ExecOutputSpec,
            ExecResultPayload, ExecStream, ExecTermReason, ERRNO_EFBIG, ERRNO_ENOSYS,
            EXEC_COMMAND_PREFIX_LEN, EXEC_COMMAND_TYPE, EXEC_FLAG_STDERR, EXEC_FLAG_STDOUT,
<<<<<<< HEAD
            EXEC_NO_EXIT_CODE, EXEC_OUT_FLAG_FINAL, EXEC_OUTPUT_TYPE, FILE_PULL_FLAG_BEGIN,
            FILE_PULL_REQ_LEN, FILE_PULL_RESP_PREFIX_LEN, FILE_PULL_TYPE, FILE_PUSH_FLAG_BEGIN,
            FILE_PUSH_FLAG_COMMIT, FILE_PUSH_PREFIX_LEN, FILE_PUSH_TYPE, FilePullReq,
            FilePullReqSpec, FilePullResp, FilePullRespSpec, FilePushChunk,
            FilePushChunkSpec, FilePushResult, GCP_PULL_ST_DATA, GCP_PULL_ST_DENIED,
            GCP_PULL_ST_DONE, GCP_PUSH_ST_ACKED, GCP_PUSH_ST_COMMITTED,
=======
            EXEC_NO_EXIT_CODE, EXEC_OUT_FLAG_FINAL, EXEC_OUTPUT_TYPE, FILE_PUSH_FLAG_BEGIN,
            FILE_PUSH_FLAG_COMMIT, FILE_PUSH_PREFIX_LEN, FILE_PUSH_TYPE, FilePushChunk,
            FilePushChunkSpec, FilePushResult, GCP_PUSH_ST_ACKED, GCP_PUSH_ST_COMMITTED,
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
            GCP_PUSH_ST_DENIED, MAX_EXEC_ARGS, MAX_EXEC_ARGV_LEN,
            MAX_EXEC_ARG_LEN, MAX_EXEC_OUTPUT_CHUNK, MAX_EXEC_TIMEOUT_MS, MAX_EXIT_CODE,
            ERRNO_ENOENT, pull_chunk_sum,
        };
        use crate::guest_control::exec::{
            classify_exec, dispatch_exec_command, encode_exec_command_frame,
<<<<<<< HEAD
            encode_exec_output_frame, encode_exec_result_frame, encode_file_pull_request_frame,
            encode_file_pull_response_frame, encode_file_push_chunk_frame,
=======
            encode_exec_output_frame, encode_exec_result_frame, encode_file_push_chunk_frame,
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
            encode_file_push_result_frame, exec_not_implemented_response,
            is_exec_message_type, ExecAdapterError, ExecInbound,
        };

        const TOKEN: u64 = 0xA5A5_5A5A_0001;

        fn command_frame(
            args: &[&[u8]],
            out: &mut [u8],
        ) -> usize {
            let spec = ExecCommandSpec {
                exec_token: TOKEN,
                flags: EXEC_FLAG_STDOUT | EXEC_FLAG_STDERR,
                timeout_ms: 5_000,
                args,
            };
            encode_exec_command_frame(&spec, REQUEST_ID, EPOCH, V10, out).unwrap()
        }

        /// Runs the negotiation seam to `Ready`. `exec` controls whether
        /// both HELLOs advertise `FEATURE_GUEST_EXEC` (always alongside
        /// `FEATURE_BIDIRECTIONAL_REQUESTS`); asymmetric setups use
        /// `negotiated_session`.
        fn ready_negotiation(exec: bool) -> Negotiation {
            negotiated_session(exec, exec)
        }

        /// Negotiates with independent offers: `local_exec`/`peer_exec`
        /// control whether each HELLO advertises `FEATURE_GUEST_EXEC`.
        fn negotiated_session(local_exec: bool, peer_exec: bool) -> Negotiation {
            let offer = |exec: bool| {
                if exec {
                    FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC
                } else {
                    FEATURE_BIDIRECTIONAL_REQUESTS
                }
            };
            let mut neg = Negotiation::new(
                neg_hello(Role::Supervisor, SUPERVISOR.0, SUPERVISOR.1, offer(local_exec)),
                TIMEOUT,
            )
            .unwrap();
            neg.local_hello_to_send(0).unwrap();
            neg.receive_hello(neg_hello(
                Role::GuestAgent,
                GUEST.0,
                GUEST.1,
                offer(peer_exec),
            ))
            .unwrap();
            neg.commit().unwrap();
            assert_eq!(neg.state(), NegotiationState::Ready);
            neg
        }

        #[test]
        fn exec_command_request_roundtrip() {
            let neg = ready_negotiation(true);
            let args: [&[u8]; 3] = [b"/bin/echo", b"-n", b"hello"];
            let mut out = [0u8; 8192];
            let n = command_frame(&args, &mut out);
            let frame = Frame::decode(&out[..n]).unwrap();
            assert_eq!(frame.header.message_type, EXEC_COMMAND_TYPE);
            assert!(frame.header.flags.contains(Flags::EXTENSION));
            assert!(!frame.header.flags.contains(Flags::EVENT));
            assert_eq!(frame.header.request_id, REQUEST_ID);
            assert_eq!(frame.header.epoch, EPOCH);
            match classify_exec(&frame, &neg).unwrap() {
                Some(ExecInbound::Command {
                    request_id,
                    epoch,
                    command,
                }) => {
                    assert_eq!(request_id, REQUEST_ID);
                    assert_eq!(epoch, EPOCH);
                    assert_eq!(command.exec_token, TOKEN);
                    assert_eq!(
                        command.flags,
                        EXEC_FLAG_STDOUT | EXEC_FLAG_STDERR
                    );
                    assert_eq!(command.timeout_ms, 5_000);
                    let collected: Vec<&[u8]> = command.args().collect();
                    assert_eq!(&collected[..], &args[..]);
                }
                other => panic!("expected Command, got {other:?}"),
            }
        }

        #[test]
        fn exec_stub_dispatch_answers_not_implemented() {
            // The only dispatch that exists: every well-formed command
            // yields the deterministic ENOSYS result. NO execution path.
            let mut out = [0u8; 8192];
            let neg = ready_negotiation(true);
            let n = command_frame(&[b"/bin/sh", b"-c", b"true"], &mut out);
            let frame = Frame::decode(&out[..n]).unwrap();
            let result = dispatch_exec_command(&frame, &neg).unwrap();
            assert_eq!(result.exec_token, TOKEN);
            assert_eq!(result.term_reason, ExecTermReason::NotImplemented);
            assert_eq!(result.errno, ERRNO_ENOSYS);
            assert_eq!(result.exit_code, EXEC_NO_EXIT_CODE);
            assert_eq!(result.signal, 0);
            assert_eq!(result.stdout_total, 0);
            assert_eq!(result.stderr_total, 0);
        }

        #[test]
        fn exec_not_implemented_response_roundtrip_on_wire() {
            let mut req = [0u8; 8192];
            let neg = ready_negotiation(true);
            let n = command_frame(&[b"/usr/bin/env"], &mut req);
            let frame = Frame::decode(&req[..n]).unwrap();

            let mut resp = [0u8; 256];
            let rn = exec_not_implemented_response(&frame, &neg, EPOCH, V10, &mut resp).unwrap();
            let rframe = Frame::decode(&resp[..rn]).unwrap();
            assert_eq!(rframe.header.message_type, EXEC_COMMAND_TYPE);
            assert!(rframe.header.flags.contains(Flags::EXTENSION));
            assert!(rframe.header.flags.contains(Flags::RESPONSE));
            assert!(rframe.header.flags.contains(Flags::ACK));
            assert_eq!(rframe.header.request_id, REQUEST_ID);
            assert_eq!(rframe.header.status, StatusCode::OK);
            match classify_exec(&rframe, &neg).unwrap() {
                Some(ExecInbound::Result {
                    request_id,
                    status,
                    result: Some(result),
                    ..
                }) => {
                    assert_eq!(request_id, REQUEST_ID);
                    assert_eq!(status, StatusCode::OK);
                    assert_eq!(result.term_reason, ExecTermReason::NotImplemented);
                    assert_eq!(result.errno, ERRNO_ENOSYS);
                }
                other => panic!("expected Result, got {other:?}"),
            }
        }

        #[test]
        fn exec_result_roundtrip_exited() {
            // A hypothetical Exited result must also survive the wire —
            // the stub never emits it, but the schema is symmetric.
            let neg = ready_negotiation(true);
            let result = ExecResultPayload {
                exec_token: TOKEN,
                exit_code: 17,
                term_reason: ExecTermReason::Exited,
                signal: 0,
                errno: 0,
                term_flags: 0,
                stdout_total: 42,
                stderr_total: 3,
            };
            let mut out = [0u8; 256];
            let n = encode_exec_result_frame(&result, REQUEST_ID, EPOCH, V10, &mut out).unwrap();
            let frame = Frame::decode(&out[..n]).unwrap();
            match classify_exec(&frame, &neg).unwrap() {
                Some(ExecInbound::Result {
                    result: Some(back), ..
                }) => assert_eq!(back, result),
                other => panic!("expected Result, got {other:?}"),
            }
        }

        #[test]
        fn exec_output_event_roundtrip() {
            let neg = ready_negotiation(true);
            let spec = ExecOutputSpec {
                exec_token: TOKEN,
                stream: ExecStream::Stderr,
                seq: 9,
                flags: EXEC_OUT_FLAG_FINAL,
                chunk: b"panic: nope",
            };
            let mut out = [0u8; 8192];
            let n = encode_exec_output_frame(&spec, EPOCH, V10, &mut out).unwrap();
            let frame = Frame::decode(&out[..n]).unwrap();
            assert_eq!(frame.header.message_type, EXEC_OUTPUT_TYPE);
            assert!(frame.header.flags.contains(Flags::EXTENSION));
            assert!(frame.header.flags.contains(Flags::EVENT));
            assert_eq!(frame.header.request_id, 0);
            match classify_exec(&frame, &neg).unwrap() {
                Some(ExecInbound::Output { epoch, output }) => {
                    assert_eq!(epoch, EPOCH);
                    assert_eq!(output.exec_token, TOKEN);
                    assert_eq!(output.stream, ExecStream::Stderr);
                    assert_eq!(output.seq, 9);
                    assert_eq!(output.flags, EXEC_OUT_FLAG_FINAL);
                    assert_eq!(output.chunk, b"panic: nope");
                }
                other => panic!("expected Output, got {other:?}"),
            }
        }

        #[test]
        fn exec_command_over_stream_roundtrip() {
            // End-to-end: exec frame bytes flow through the same
            // bounded resyncing stream the shipped frames use.
            let neg = ready_negotiation(true);
            let mut out = [0u8; 8192];
            let n = command_frame(&[b"/bin/ls", b"/"], &mut out);
            let mut decoder: StreamDecoder = StreamDecoder::new();
            decoder.push(b"ttyS0 interleave\r\n");
            decoder.push(&out[..n]);
            assert_eq!(decoder.poll(), StreamPoll::Ready);
            let frame = decoder.frame().unwrap();
            assert!(matches!(
                classify_exec(&frame, &neg),
                Ok(Some(ExecInbound::Command { .. }))
            ));
            // The shipped classifier still refuses the draft kind even
            // though the feature is compiled in — dispatch is opt-in via
            // classify_exec only.
            assert_eq!(
                classify_inbound(&frame),
                Err(AdapterError::UnsupportedMessageType(EXEC_COMMAND_TYPE))
            );
        }

        #[test]
        fn malformed_exec_frame_resyncs_stream() {
            let neg = ready_negotiation(true);
            let mut good = [0u8; 8192];
            let n = command_frame(&[b"/bin/true"], &mut good);
            // payload_len field (offset 52) no longer matches total_len.
            let mut corrupt = good;
            corrupt[52] = corrupt[52].wrapping_add(4);
            let mut decoder: StreamDecoder = StreamDecoder::new();
            decoder.push(&corrupt[..n]);
            decoder.push(&good[..n]);
            assert_eq!(
                decoder.poll(),
                StreamPoll::Rejected(DecodeError::InvalidTotalLength)
            );
            assert_eq!(decoder.poll(), StreamPoll::Ready);
            let frame = decoder.frame().unwrap();
            assert!(matches!(
                classify_exec(&frame, &neg),
                Ok(Some(ExecInbound::Command { request_id: REQUEST_ID, .. }))
            ));
            assert!(decoder.stats().resyncs >= 1);
        }

        #[test]
        fn exec_wrong_flag_shapes_rejected() {
            // Frames that pass the wire envelope but violate per-kind
            // extension flag rules must never reach dispatch.
            let neg = ready_negotiation(true);
            let payload = [0u8; EXEC_COMMAND_PREFIX_LEN + 10];
            let mut out = [0u8; 8192];
            // EXEC_COMMAND + CANCEL — not a shape the draft defines.
            let n = raw_extension_frame(
                EXEC_COMMAND_TYPE,
                Flags::EXTENSION | Flags::CANCEL,
                REQUEST_ID,
                &payload,
                &mut out,
            );
            let frame = Frame::decode(&out[..n]).unwrap();
            assert_eq!(
                classify_exec(&frame, &neg),
                Err(ExecAdapterError::Flags(DecodeError::InvalidMessageFlags))
            );
            // EXEC_COMMAND + EVENT (request_id must then be 0).
            let n = raw_extension_frame(
                EXEC_COMMAND_TYPE,
                Flags::EXTENSION | Flags::EVENT,
                0,
                &payload,
                &mut out,
            );
            let frame = Frame::decode(&out[..n]).unwrap();
            assert_eq!(
                classify_exec(&frame, &neg),
                Err(ExecAdapterError::Flags(DecodeError::InvalidMessageFlags))
            );
            // EXEC_OUTPUT as a bare request (missing EVENT).
            let n = raw_extension_frame(
                EXEC_OUTPUT_TYPE,
                Flags::EXTENSION,
                REQUEST_ID,
                &payload,
                &mut out,
            );
            let frame = Frame::decode(&out[..n]).unwrap();
            assert_eq!(
                classify_exec(&frame, &neg),
                Err(ExecAdapterError::Flags(DecodeError::InvalidMessageFlags))
            );
        }

        #[test]
        fn exec_dispatch_wrong_shape_and_non_exec() {
            // Dispatch only accepts the request shape; other exec frames
            // and non-exec frames fail closed with distinct errors.
            let neg = ready_negotiation(true);
            let spec = ExecOutputSpec {
                exec_token: TOKEN,
                stream: ExecStream::Stdout,
                seq: 0,
                flags: EXEC_OUT_FLAG_FINAL,
                chunk: b"",
            };
            let mut out = [0u8; 8192];
            let n = encode_exec_output_frame(&spec, EPOCH, V10, &mut out).unwrap();
            let frame = Frame::decode(&out[..n]).unwrap();
            assert_eq!(
                dispatch_exec_command(&frame, &neg),
                Err(ExecAdapterError::WrongShape)
            );
            // A registry frame is not exec at all.
            let flags = Flags::from_bits(Flags::EVENT).unwrap();
            let header = Header::new_for_version(
                V10,
                MessageType::Heartbeat,
                flags,
                0,
                EPOCH,
                0,
                StatusCode::OK,
                32,
            )
            .unwrap();
            let n = encode_frame(header, &[], &[0u8; 32], &mut out).unwrap();
            let frame = Frame::decode(&out[..n]).unwrap();
            assert_eq!(classify_exec(&frame, &neg), Ok(None));
            assert_eq!(
                dispatch_exec_command(&frame, &neg),
                Err(ExecAdapterError::NotExecFrame(MessageType::Heartbeat.raw()))
            );
        }

        #[test]
        fn exec_response_status_without_payload() {
            // A non-OK terminal response carries no result body; the
            // payload-free refusal path classifies cleanly.
            let neg = ready_negotiation(true);
            let mut out = [0u8; 256];
            let flags = Flags::from_bits(Flags::EXTENSION | Flags::RESPONSE | Flags::ACK).unwrap();
            let header = Header::new_with_extension_for_version(
                V10,
                EXEC_COMMAND_TYPE,
                flags,
                REQUEST_ID,
                EPOCH,
                0,
                StatusCode::INVALID_STATE,
                0,
                0,
            )
            .unwrap();
            let n = encode_frame(header, &[], &[], &mut out).unwrap();
            let frame = Frame::decode(&out[..n]).unwrap();
            match classify_exec(&frame, &neg).unwrap() {
                Some(ExecInbound::Result {
                    status: StatusCode::INVALID_STATE,
                    result: None,
                    ..
                }) => {}
                other => panic!("expected refused Result, got {other:?}"),
            }
            // ...but a refusal status WITH a body is malformed.
            let header = Header::new_with_extension_for_version(
                V10,
                EXEC_COMMAND_TYPE,
                flags,
                REQUEST_ID,
                EPOCH,
                0,
                StatusCode::INVALID_STATE,
                0,
                4,
            )
            .unwrap();
            let n = encode_frame(header, &[], &[0u8; 4], &mut out).unwrap();
            let frame = Frame::decode(&out[..n]).unwrap();
            assert_eq!(
                classify_exec(&frame, &neg),
                Err(ExecAdapterError::UnexpectedPayload)
            );
        }

        // ─── Negotiated-bit admission (open-question 6 seam) ──────────

        #[test]
        fn exec_admission_requires_negotiated_bit() {
            // The negotiated bit is the ONLY key that opens the exec
            // surface: a well-formed EXEC_COMMAND on a session that is
            // unready, or Ready without the bit, fails closed before any
            // flag/payload inspection.
            let mut out = [0u8; 8192];
            let n = command_frame(&[b"/bin/true"], &mut out);
            let frame = Frame::decode(&out[..n]).unwrap();

            // Init and HelloSent are not Ready — refused.
            let mut neg = Negotiation::new(
                neg_hello(
                    Role::Supervisor,
                    SUPERVISOR.0,
                    SUPERVISOR.1,
                    FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC,
                ),
                TIMEOUT,
            )
            .unwrap();
            assert_eq!(
                classify_exec(&frame, &neg),
                Err(ExecAdapterError::FeatureNotNegotiated)
            );
            neg.local_hello_to_send(0).unwrap();
            assert_eq!(
                classify_exec(&frame, &neg),
                Err(ExecAdapterError::FeatureNotNegotiated)
            );
            // Peer did not advertise exec → Ready WITHOUT the bit.
            neg.receive_hello(neg_hello(
                Role::GuestAgent,
                GUEST.0,
                GUEST.1,
                FEATURE_BIDIRECTIONAL_REQUESTS,
            ))
            .unwrap();
            neg.commit().unwrap();
            assert_eq!(neg.state(), NegotiationState::Ready);
            assert!(!neg.feature_negotiated(FEATURE_GUEST_EXEC));
            assert_eq!(
                classify_exec(&frame, &neg),
                Err(ExecAdapterError::FeatureNotNegotiated)
            );
            assert_eq!(
                dispatch_exec_command(&frame, &neg),
                Err(ExecAdapterError::FeatureNotNegotiated)
            );
            // Both advertised → the bit is committed → admission opens;
            // the stub still answers ENOSYS (no execution path).
            let mut ready = ready_negotiation(true);
            assert!(ready.feature_negotiated(FEATURE_GUEST_EXEC));
            assert_eq!(
                ready.negotiated_features() & FEATURE_GUEST_EXEC,
                FEATURE_GUEST_EXEC
            );
            assert!(matches!(
                classify_exec(&frame, &ready),
                Ok(Some(ExecInbound::Command { .. }))
            ));
            assert_eq!(
                dispatch_exec_command(&frame, &ready).unwrap().term_reason,
                ExecTermReason::NotImplemented
            );
            // A failed negotiation never admits — not even retroactively.
            ready.fail();
            assert_eq!(
                classify_exec(&frame, &ready),
                Err(ExecAdapterError::FeatureNotNegotiated)
            );
        }

        #[test]
        fn exec_bit_negotiated_only_when_both_advertise() {
            // Local-only offer: the peer stays silent on exec and the bit
            // is absent from the committed set — dispatch stays shut.
            let one_sided = negotiated_session(true, false);
            assert!(!one_sided.feature_negotiated(FEATURE_GUEST_EXEC));
            // Peer-only offer: symmetric refusal.
            let one_sided = negotiated_session(false, true);
            assert!(!one_sided.feature_negotiated(FEATURE_GUEST_EXEC));
            // Both: the draft bit is the only non-registry bit in play.
            let both = ready_negotiation(true);
            assert_eq!(
                both.negotiated_features(),
                FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC
            );
        }

        #[test]
        fn exec_session_end_to_end_over_wire() {
            // The honest seam: HELLO frames on the bounded resyncing
            // stream drive `Negotiation`; the exec command dispatches
            // only after Ready commits the negotiated bit.
            let mut neg = Negotiation::new(
                neg_hello(
                    Role::Supervisor,
                    SUPERVISOR.0,
                    SUPERVISOR.1,
                    FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC,
                ),
                TIMEOUT,
            )
            .unwrap();
            let mut hello_out = [0u8; 256];
            let hn = negotiation_send_hello(&mut neg, 0, &mut hello_out).unwrap();
            // Our own HELLO is a valid frame on the wire (loopback sanity).
            let _ = Frame::decode(&hello_out[..hn]).unwrap();
            // The peer HELLO arrives behind console noise.
            let peer = neg_hello(
                Role::GuestAgent,
                GUEST.0,
                GUEST.1,
                FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC,
            );
            let mut peer_bytes = [0u8; 256];
            let pn = encode_hello(&peer, &mut peer_bytes).unwrap();
            let mut decoder: StreamDecoder = StreamDecoder::new();
            decoder.push(b"[    0.004210] bridge agent up\r\n");
            decoder.push(&peer_bytes[..pn]);
            assert_eq!(decoder.poll(), StreamPoll::Ready);
            let inbound = decoder.frame().unwrap();
            assert_eq!(negotiation_receive_frame(&mut neg, &inbound), Ok(true));
            assert_eq!(
                neg.commit().unwrap(),
                FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC
            );
            // Exec admission is open; the stub still answers ENOSYS.
            let mut req = [0u8; 8192];
            let rn = command_frame(&[b"/bin/echo", b"ok"], &mut req);
            let rframe = Frame::decode(&req[..rn]).unwrap();
            let result = dispatch_exec_command(&rframe, &neg).unwrap();
            assert_eq!(result.errno, ERRNO_ENOSYS);
            assert_eq!(result.term_reason, ExecTermReason::NotImplemented);
        }

        // ─── Bound and schema rejection coverage ──────────────────────

        #[test]
        fn exec_argv_count_bound_enforced() {
            // arg_count = 0
            let spec = ExecCommandSpec {
                exec_token: TOKEN,
                flags: 0,
                timeout_ms: 0,
                args: &[],
            };
            let mut out = [0u8; 8192];
            assert_eq!(
                spec.encode(&mut out),
                Err(ExecError::TooManyArgs)
            );
            // arg_count = MAX_EXEC_ARGS + 1
            let args: [&[u8]; MAX_EXEC_ARGS + 1] = [b"x"; MAX_EXEC_ARGS + 1];
            let spec = ExecCommandSpec {
                exec_token: TOKEN,
                flags: 0,
                timeout_ms: 0,
                args: &args,
            };
            assert_eq!(spec.encode(&mut out), Err(ExecError::TooManyArgs));
            // Exactly at the bound is legal (small args fit the blob cap).
            let args: [&[u8]; MAX_EXEC_ARGS] = [b"x"; MAX_EXEC_ARGS];
            let spec = ExecCommandSpec {
                exec_token: TOKEN,
                flags: 0,
                timeout_ms: 0,
                args: &args,
            };
            assert!(spec.encode(&mut out).is_ok());
        }

        #[test]
        fn exec_argv_per_arg_length_bound_enforced() {
            let long = [b'x'; MAX_EXEC_ARG_LEN + 1];
            let spec = ExecCommandSpec {
                exec_token: TOKEN,
                flags: 0,
                timeout_ms: 0,
                args: &[b"/bin/x", &long],
            };
            let mut out = [0u8; 8192];
            assert_eq!(spec.encode(&mut out), Err(ExecError::ArgTooLong));
            // Exactly at the bound is legal.
            let at = [b'x'; MAX_EXEC_ARG_LEN];
            let spec = ExecCommandSpec {
                exec_token: TOKEN,
                flags: 0,
                timeout_ms: 0,
                args: &[b"/bin/x", &at],
            };
            assert!(spec.encode(&mut out).is_ok());
        }

        #[test]
        fn exec_argv_total_blob_bound_enforced() {
            // 16 args x 256 bytes each pass per-arg validation but the
            // packed blob (2-byte prefix + bytes) exceeds MAX_EXEC_ARGV_LEN.
            let at = [b'x'; MAX_EXEC_ARG_LEN];
            let args: [&[u8]; MAX_EXEC_ARGS] = [&at; MAX_EXEC_ARGS];
            let spec = ExecCommandSpec {
                exec_token: TOKEN,
                flags: 0,
                timeout_ms: 0,
                args: &args,
            };
            let mut out = [0u8; 8192];
            assert_eq!(
                spec.encode(&mut out),
                Err(ExecError::ArgvLengthMismatch)
            );
        }

        #[test]
        fn exec_argv_interior_nul_and_empty_rejected() {
            let mut out = [0u8; 8192];
            let spec = ExecCommandSpec {
                exec_token: TOKEN,
                flags: 0,
                timeout_ms: 0,
                args: &[b"/bin/x", b"has\0nul"],
            };
            assert_eq!(spec.encode(&mut out), Err(ExecError::ArgInteriorNul));
            let spec = ExecCommandSpec {
                exec_token: TOKEN,
                flags: 0,
                timeout_ms: 0,
                args: &[b"/bin/x", b""],
            };
            assert_eq!(spec.encode(&mut out), Err(ExecError::ArgEmpty));
        }

        #[test]
        fn exec_command_decode_rejects_malformed_blob() {
            // Well-formed baseline payload, then mutate fields.
            let spec = ExecCommandSpec {
                exec_token: TOKEN,
                flags: EXEC_FLAG_STDOUT,
                timeout_ms: 100,
                args: &[b"/bin/ls", b"-l"],
            };
            let mut payload = [0u8; 8192];
            let plen = spec.encode(&mut payload).unwrap();
            let good = ExecCommand::decode(&payload[..plen]).unwrap();
            assert_eq!(good.arg_count, 2);

            // argv_len field beyond the cap.
            let mut bad = payload;
            bad[20..24].copy_from_slice(&((MAX_EXEC_ARGV_LEN + 1) as u32).to_le_bytes());
            // Fix the declared payload length consistency by extending the
            // slice: total == prefix + argv_len would exceed the buffer, so
            // the cap check fires first.
            assert_eq!(
                ExecCommand::decode(&bad[..plen]),
                Err(ExecError::ArgvLengthMismatch)
            );

            // Reserved field non-zero.
            let mut bad = payload;
            bad[18] = 1;
            assert_eq!(
                ExecCommand::decode(&bad[..plen]),
                Err(ExecError::ReservedNotZero)
            );

            // Trailing garbage past the declared argv_len.
            assert_eq!(
                ExecCommand::decode(&payload[..plen + 1]),
                Err(ExecError::InvalidLength)
            );

            // Truncated inside the argv blob.
            assert_eq!(
                ExecCommand::decode(&payload[..plen - 1]),
                Err(ExecError::InvalidLength)
            );

            // Zero token on the wire.
            let mut bad = payload;
            bad[0..8].copy_from_slice(&0u64.to_le_bytes());
            assert_eq!(
                ExecCommand::decode(&bad[..plen]),
                Err(ExecError::InvalidToken)
            );

            // Unknown exec_flags bit.
            let mut bad = payload;
            bad[8..12].copy_from_slice(&0x8u32.to_le_bytes());
            assert_eq!(
                ExecCommand::decode(&bad[..plen]),
                Err(ExecError::InvalidFlags)
            );

            // Timeout beyond the cap.
            let mut bad = payload;
            bad[12..16].copy_from_slice(&(MAX_EXEC_TIMEOUT_MS + 1).to_le_bytes());
            assert_eq!(
                ExecCommand::decode(&bad[..plen]),
                Err(ExecError::InvalidTimeout)
            );

            // argv blob that runs past its own declared length: shrink
            // argv_len while keeping total == bytes.len() impossible —
            // instead corrupt one entry's length prefix so the walk
            // overruns the blob end.
            let mut bad = payload;
            let blob_start = EXEC_COMMAND_PREFIX_LEN;
            bad[blob_start] = 0xFF; // entry len low byte -> 255+7=~0x0707 len
            bad[blob_start + 1] = 0x07;
            assert!(matches!(
                ExecCommand::decode(&bad[..plen]),
                Err(ExecError::ArgvLengthMismatch | ExecError::ArgTooLong)
            ));
        }

        #[test]
        fn exec_output_bounds_and_interlocks() {
            let mut out = [0u8; 8192];
            // Chunk beyond per-event cap.
            let big = [0u8; MAX_EXEC_OUTPUT_CHUNK + 1];
            let spec = ExecOutputSpec {
                exec_token: TOKEN,
                stream: ExecStream::Stdout,
                seq: 0,
                flags: 0,
                chunk: &big,
            };
            assert_eq!(spec.encode(&mut out), Err(ExecError::ChunkTooLarge));
            // Empty chunk without FINAL.
            let spec = ExecOutputSpec {
                exec_token: TOKEN,
                stream: ExecStream::Stdout,
                seq: 0,
                flags: 0,
                chunk: b"",
            };
            assert_eq!(
                spec.encode(&mut out),
                Err(ExecError::EmptyChunkNotFinal)
            );
            // Unknown chunk flag bit.
            let spec = ExecOutputSpec {
                exec_token: TOKEN,
                stream: ExecStream::Stdout,
                seq: 0,
                flags: 0x40,
                chunk: b"x",
            };
            assert_eq!(
                spec.encode(&mut out),
                Err(ExecError::InvalidChunkFlags)
            );
            // Wire-side: unknown stream discriminant.
            let spec = ExecOutputSpec {
                exec_token: TOKEN,
                stream: ExecStream::Stdout,
                seq: 1,
                flags: 0,
                chunk: b"abc",
            };
            let plen = spec.encode(&mut out).unwrap();
            out[8] = 9; // stream byte
            assert_eq!(
                ExecOutput::decode(&out[..plen]),
                Err(ExecError::InvalidStream)
            );
        }

        #[test]
        fn exec_result_field_interlocks() {
            // exit_code must stay within the POSIX byte for Exited.
            let buf = [0u8; 32];
            let bad = ExecResultPayload {
                exec_token: TOKEN,
                exit_code: MAX_EXIT_CODE + 1,
                term_reason: ExecTermReason::Exited,
                signal: 0,
                errno: 0,
                term_flags: 0,
                stdout_total: 0,
                stderr_total: 0,
            };
            assert_eq!(bad.encode(), Err(ExecError::InvalidExitCode));
            // Signalled requires a non-zero in-range signal and no code.
            let bad = ExecResultPayload {
                exec_token: TOKEN,
                exit_code: EXEC_NO_EXIT_CODE,
                term_reason: ExecTermReason::Signalled,
                signal: 0,
                errno: 0,
                term_flags: 0,
                stdout_total: 0,
                stderr_total: 0,
            };
            assert_eq!(bad.encode(), Err(ExecError::InvalidSignal));
            // Non-exit reasons must carry EXEC_NO_EXIT_CODE.
            let bad = ExecResultPayload {
                exec_token: TOKEN,
                exit_code: 0,
                term_reason: ExecTermReason::NotImplemented,
                signal: 0,
                errno: ERRNO_ENOSYS,
                term_flags: 0,
                stdout_total: 0,
                stderr_total: 0,
            };
            assert_eq!(bad.encode(), Err(ExecError::InvalidExitCode));
            // Decode-side: unknown term_reason discriminant.
            let good = ExecResultPayload::not_implemented(TOKEN).encode().unwrap();
            let mut bad = good;
            bad[12] = 0x7F;
            bad[13] = 0;
            assert_eq!(
                ExecResultPayload::decode(&bad),
                Err(ExecError::InvalidTermReason)
            );
            // Wrong fixed size.
            assert_eq!(
                ExecResultPayload::decode(&buf[..31]),
                Err(ExecError::InvalidLength)
            );
        }

        #[test]
        fn exec_frame_encoders_refuse_tiny_output() {
            let spec = ExecCommandSpec {
                exec_token: TOKEN,
                flags: 0,
                timeout_ms: 0,
                args: &[b"/bin/true"],
            };
            let mut small = [0u8; 32];
            assert_eq!(
                encode_exec_command_frame(&spec, REQUEST_ID, EPOCH, V10, &mut small),
                Err(ExecAdapterError::Encode(DecodeError::OutputTooSmall))
            );
            let mut small = [0u8; 16];
            let result = ExecResultPayload::not_implemented(TOKEN);
            assert_eq!(
                encode_exec_result_frame(&result, REQUEST_ID, EPOCH, V10, &mut small),
                Err(ExecAdapterError::Encode(DecodeError::OutputTooSmall))
            );
        }

        #[test]
        fn exec_message_type_predicate() {
            assert!(is_exec_message_type(EXEC_COMMAND_TYPE));
            assert!(is_exec_message_type(EXEC_OUTPUT_TYPE));
            assert!(is_exec_message_type(FILE_PUSH_TYPE));
<<<<<<< HEAD
            assert!(is_exec_message_type(FILE_PULL_TYPE));
            assert!(!is_exec_message_type(MessageType::StartComponent.raw()));
            assert!(!is_exec_message_type(0x8004));
=======
            assert!(!is_exec_message_type(MessageType::StartComponent.raw()));
            assert!(!is_exec_message_type(0x8003));
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
        }

        // ─── FILE_PUSH (lane-05 round-4) ─────────────────────────────

        const PUSH_TOKEN: u64 = 0x5EED_0001;

        /// Same negotiation shape as `negotiated_session` but both
        /// offer masks also carry `FEATURE_GUEST_FILE_PUSH` — the push
        /// bit commits only when local AND peer advertise it.
        fn push_negotiation(local_push: bool, peer_push: bool) -> Negotiation {
            let offer = |push: bool| {
                if push {
                    FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC
                        | FEATURE_GUEST_FILE_PUSH
                } else {
                    FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC
                }
            };
            let mut neg = Negotiation::new(
                neg_hello(Role::Supervisor, SUPERVISOR.0, SUPERVISOR.1, offer(local_push)),
                TIMEOUT,
            )
            .unwrap();
            neg.local_hello_to_send(0).unwrap();
            neg.receive_hello(neg_hello(
                Role::GuestAgent,
                GUEST.0,
                GUEST.1,
                offer(peer_push),
            ))
            .unwrap();
            neg.commit().unwrap();
            assert_eq!(neg.state(), NegotiationState::Ready);
            neg
        }

        fn push_chunk_frame(
            flags: u32,
            seq: u32,
            off: u32,
            total: u32,
            name: &[u8],
            chunk: &[u8],
            out: &mut [u8],
        ) -> usize {
            let spec = FilePushChunkSpec {
                push_token: PUSH_TOKEN,
                flags,
                seq,
                file_off: off,
                total_len: total,
                name,
                chunk,
            };
            encode_file_push_chunk_frame(&spec, REQUEST_ID, EPOCH, V10, out).unwrap()
        }

        /// A two-chunk BEGIN..COMMIT stream encodes, decodes, and
        /// classifies — the wire shape the host driver emits.
        #[test]
        fn file_push_chunk_roundtrip_begin_commit() {
            let neg = push_negotiation(true, true);
            let mut out = [0u8; 8192];
            // BEGIN: seq0, off0, declares total 2048, carries the name.
            let data = [0xABu8; 1024];
            let n = push_chunk_frame(
                FILE_PUSH_FLAG_BEGIN, 0, 0, 2048, b"scratch.bin", &data, &mut out);
            let frame = Frame::decode(&out[..n]).unwrap();
            assert_eq!(frame.header.message_type, FILE_PUSH_TYPE);
            assert!(frame.header.flags.contains(Flags::EXTENSION));
            assert!(!frame.header.flags.contains(Flags::RESPONSE));
            match classify_exec(&frame, &neg).unwrap() {
                Some(ExecInbound::PushChunk { request_id, epoch, chunk }) => {
                    assert_eq!(request_id, REQUEST_ID);
                    assert_eq!(epoch, EPOCH);
                    assert_eq!(chunk.push_token, PUSH_TOKEN);
                    assert_eq!(chunk.flags, FILE_PUSH_FLAG_BEGIN);
                    assert_eq!(chunk.seq, 0);
                    assert_eq!(chunk.file_off, 0);
                    assert_eq!(chunk.total_len, 2048);
                    assert_eq!(chunk.name, b"scratch.bin");
                    assert_eq!(chunk.chunk, &data[..]);
                }
                other => panic!("expected PushChunk, got {other:?}"),
            }
            // COMMIT: seq1, off1024, no name, last 1024 bytes.
            let n = push_chunk_frame(
                FILE_PUSH_FLAG_COMMIT, 1, 1024, 2048, b"", &data, &mut out);
            let frame = Frame::decode(&out[..n]).unwrap();
            match classify_exec(&frame, &neg).unwrap() {
                Some(ExecInbound::PushChunk { chunk, .. }) => {
                    assert_eq!(chunk.seq, 1);
                    assert_eq!(chunk.file_off, 1024);
                    assert_eq!(chunk.name.len(), 0);
                }
                other => panic!("expected PushChunk, got {other:?}"),
            }
        }

        /// Schema-level refusals — every malformed head fails decode
        /// before any transport policy runs.
        #[test]
        fn file_push_schema_refusals() {
            let mut out = [0u8; 8192];
            // Own scratch buffer inside the FnMut so `out` stays free
            // for the decode-side checks below.
            let mut tmp = [0u8; 8192];
            let mut enc = move |flags: u32, seq: u32, off: u32, total: u32, name: &[u8], chunk: &[u8]| {
                FilePushChunkSpec {
                    push_token: PUSH_TOKEN,
                    flags,
                    seq,
                    file_off: off,
                    total_len: total,
                    name,
                    chunk,
                }
                .encode(&mut tmp)
            };
            // seq 0 without BEGIN.
            assert_eq!(enc(0, 0, 0, 64, b"n", b"x"), Err(ExecError::InvalidFlags));
            // BEGIN on a later seq.
            assert_eq!(
                enc(FILE_PUSH_FLAG_BEGIN, 1, 0, 64, b"n", b"x"),
                Err(ExecError::InvalidFlags)
            );
            // Unknown flag bit.
            assert_eq!(enc(0x80, 0, 0, 64, b"n", b"x"), Err(ExecError::InvalidFlags));
            // BEGIN without a name.
            assert_eq!(
                enc(FILE_PUSH_FLAG_BEGIN, 0, 0, 64, b"", b"x"),
                Err(ExecError::ArgEmpty)
            );
            // Name interior NUL.
            assert_eq!(
                enc(FILE_PUSH_FLAG_BEGIN, 0, 0, 64, b"a\0b", b"x"),
                Err(ExecError::ArgInteriorNul)
            );
            // Empty non-final chunk.
            assert_eq!(enc(0, 1, 4, 64, b"", b""), Err(ExecError::EmptyChunkNotFinal));
            // Chunk extent overruns the declared total.
            assert_eq!(
                enc(FILE_PUSH_FLAG_BEGIN, 0, 60, 64, b"n", &[0u8; 8]),
                Err(ExecError::InvalidLength)
            );
            // total_len = 0 is absurd.
            assert_eq!(
                enc(FILE_PUSH_FLAG_BEGIN, 0, 0, 0, b"n", b"x"),
                Err(ExecError::InvalidLength)
            );
            // Oversize total: between the 2048-byte stage ceiling and the
            // 64 MiB schema bound is still schema-legal — the typed EFBIG
            // refusal is the bridge's policy, not a decode failure.
            let legal = FilePushChunkSpec {
                push_token: PUSH_TOKEN,
                flags: FILE_PUSH_FLAG_BEGIN,
                seq: 0,
                file_off: 0,
                total_len: 4096,
                name: b"n",
                chunk: b"x",
            }
            .encode(&mut out);
            assert_eq!(legal, Ok(FILE_PUSH_PREFIX_LEN + 1));
            // Over the schema sanity bound is a decode-level rejection.
            assert_eq!(
                enc(FILE_PUSH_FLAG_BEGIN, 0, 0, 0x0400_0001, b"n", b"x"),
                Err(ExecError::InvalidLength)
            );
            // Chunk over the 1 KiB wire cap.
            assert_eq!(
                enc(FILE_PUSH_FLAG_BEGIN, 0, 0, 2048, b"n", &[0u8; 1025]),
                Err(ExecError::ChunkTooLarge)
            );
            // Decode-side: truncated prefix, length mismatch, zero token.
            assert_eq!(
                FilePushChunk::decode(&out[..40]),
                Err(ExecError::InvalidLength)
            );
        }

        /// Result payload interlocks — the three dispositions and their
        /// errno/written coherence rules.
        #[test]
        fn file_push_result_interlocks() {
            let ack = FilePushResult::acked(PUSH_TOKEN, 512);
            let dec = FilePushResult::decode(&ack.encode().unwrap()).unwrap();
            assert_eq!(dec.status, GCP_PUSH_ST_ACKED);
            assert_eq!(dec.written, 512);
            let done = FilePushResult::committed(PUSH_TOKEN, 2048);
            let dec = FilePushResult::decode(&done.encode().unwrap()).unwrap();
            assert_eq!(dec.status, GCP_PUSH_ST_COMMITTED);
            assert_eq!(dec.written, 2048);
            let denied = FilePushResult::denied(PUSH_TOKEN, ERRNO_EFBIG);
            let dec = FilePushResult::decode(&denied.encode().unwrap()).unwrap();
            assert_eq!(dec.status, GCP_PUSH_ST_DENIED);
            assert_eq!(dec.errno, ERRNO_EFBIG);
            assert_eq!(dec.written, 0);
            // DENIED without errno / ACKED with errno / unknown status
            // are all incoherent — encode must refuse them.
            assert_eq!(
                FilePushResult { push_token: PUSH_TOKEN, written: 0, status: GCP_PUSH_ST_DENIED, errno: 0 }.encode(),
                Err(ExecError::InvalidFlags)
            );
            assert_eq!(
                FilePushResult { push_token: PUSH_TOKEN, written: 1, status: GCP_PUSH_ST_ACKED, errno: 5 }.encode(),
                Err(ExecError::InvalidFlags)
            );
            assert_eq!(
                FilePushResult { push_token: PUSH_TOKEN, written: 0, status: 9, errno: 0 }.encode(),
                Err(ExecError::InvalidTermReason)
            );
            assert_eq!(
                FilePushResult::decode(&[0u8; 23]),
                Err(ExecError::InvalidLength)
            );
        }

        /// The result frame carries EXTENSION|RESPONSE|ACK + the 24-byte
        /// payload and classifies back as a `PushResult`.
        #[test]
        fn file_push_result_frame_on_wire() {
            let neg = push_negotiation(true, true);
            let mut out = [0u8; 256];
            let result = FilePushResult::committed(PUSH_TOKEN, 2048);
            let n = encode_file_push_result_frame(&result, REQUEST_ID, EPOCH, V10, &mut out).unwrap();
            let frame = Frame::decode(&out[..n]).unwrap();
            assert_eq!(frame.header.message_type, FILE_PUSH_TYPE);
            assert!(frame.header.flags.contains(Flags::EXTENSION));
            assert!(frame.header.flags.contains(Flags::RESPONSE));
            assert!(frame.header.flags.contains(Flags::ACK));
            assert_eq!(frame.header.request_id, REQUEST_ID);
            assert_eq!(frame.header.status, StatusCode::OK);
            match classify_exec(&frame, &neg).unwrap() {
                Some(ExecInbound::PushResult { request_id, result: Some(r), .. }) => {
                    assert_eq!(request_id, REQUEST_ID);
                    assert_eq!(r.push_token, PUSH_TOKEN);
                    assert_eq!(r.status, GCP_PUSH_ST_COMMITTED);
                    assert_eq!(r.written, 2048);
                }
                other => panic!("expected PushResult, got {other:?}"),
            }
        }

        /// `guest_file_push` is an independent bit: a push frame on a
        /// session that never committed it fails closed
        /// `FeatureNotNegotiated` before the payload is decoded.
        #[test]
        fn file_push_requires_negotiated_bit() {
            let mut out = [0u8; 8192];
            let data = [0xABu8; 64];
            let n = push_chunk_frame(
                FILE_PUSH_FLAG_BEGIN, 0, 0, 64, b"x.bin", &data, &mut out);
            let frame = Frame::decode(&out[..n]).unwrap();
            // Peer offered exec but not the push bit.
            let neg = push_negotiation(true, false);
            assert_eq!(
                classify_exec(&frame, &neg),
                Err(ExecAdapterError::FeatureNotNegotiated)
            );
            let both = push_negotiation(true, true);
            assert!(both.feature_negotiated(FEATURE_GUEST_FILE_PUSH));
            match classify_exec(&frame, &both).unwrap() {
                Some(ExecInbound::PushChunk { .. }) => {}
                other => panic!("expected PushChunk, got {other:?}"),
            }
<<<<<<< HEAD
        }

        // ─── FILE_PULL (lane-05 round-5) ─────────────────────────────
        //
        // The symmetric direction of FILE_PUSH: the host names a VRD1FS
        // file, the guest stages it and the *responses* carry the data.
        // Request = fixed 64 B head (token/flags/seq/file_off/want_len/
        // name_len/rsvd/name[32]); response = 40 B prefix + chunk with
        // an FNV-1a-32 integrity word.

        const PULL_TOKEN: u64 = 0x5EED_0002;

        /// Same negotiation shape as `push_negotiation` with the pull
        /// bit substituted — pull is an independent feature bit.
        fn pull_negotiation(local_pull: bool, peer_pull: bool) -> Negotiation {
            let offer = |pull: bool| {
                if pull {
                    FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC
                        | FEATURE_GUEST_FILE_PULL
                } else {
                    FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_GUEST_EXEC
                }
            };
            let mut neg = Negotiation::new(
                neg_hello(Role::Supervisor, SUPERVISOR.0, SUPERVISOR.1, offer(local_pull)),
                TIMEOUT,
            )
            .unwrap();
            neg.local_hello_to_send(0).unwrap();
            neg.receive_hello(neg_hello(
                Role::GuestAgent,
                GUEST.0,
                GUEST.1,
                offer(peer_pull),
            ))
            .unwrap();
            neg.commit().unwrap();
            assert_eq!(neg.state(), NegotiationState::Ready);
            neg
        }

        fn pull_req_frame(
            flags: u32,
            seq: u32,
            off: u32,
            want: u32,
            name: &[u8],
            out: &mut [u8],
        ) -> usize {
            let spec = FilePullReqSpec {
                pull_token: PULL_TOKEN,
                flags,
                seq,
                file_off: off,
                want_len: want,
                name,
            };
            encode_file_pull_request_frame(&spec, REQUEST_ID, EPOCH, V10, out).unwrap()
        }

        /// A BEGIN open plus one continuation window — the two request
        /// shapes the host driver emits — encode, decode, classify.
        #[test]
        fn file_pull_req_roundtrip_begin_and_window() {
            let neg = pull_negotiation(true, true);
            let mut out = [0u8; 512];
            let n = pull_req_frame(
                FILE_PULL_FLAG_BEGIN, 0, 0, 1024, b"push.bin", &mut out);
            let frame = Frame::decode(&out[..n]).unwrap();
            assert_eq!(frame.header.message_type, FILE_PULL_TYPE);
            assert!(frame.header.flags.contains(Flags::EXTENSION));
            assert!(!frame.header.flags.contains(Flags::RESPONSE));
            match classify_exec(&frame, &neg).unwrap() {
                Some(ExecInbound::PullReq { request_id, epoch, req }) => {
                    assert_eq!(request_id, REQUEST_ID);
                    assert_eq!(epoch, EPOCH);
                    assert_eq!(req.pull_token, PULL_TOKEN);
                    assert_eq!(req.flags, FILE_PULL_FLAG_BEGIN);
                    assert_eq!(req.seq, 0);
                    assert_eq!(req.file_off, 0);
                    assert_eq!(req.want_len, 1024);
                    assert_eq!(req.name, b"push.bin");
                }
                other => panic!("expected PullReq, got {other:?}"),
            }
            // Continuation window: seq 1, off 1024, no name, no BEGIN.
            let n = pull_req_frame(0, 1, 1024, 1024, b"", &mut out);
            let frame = Frame::decode(&out[..n]).unwrap();
            match classify_exec(&frame, &neg).unwrap() {
                Some(ExecInbound::PullReq { req, .. }) => {
                    assert_eq!(req.seq, 1);
                    assert_eq!(req.file_off, 1024);
                    assert_eq!(req.name.len(), 0);
                }
                other => panic!("expected PullReq, got {other:?}"),
            }
        }

        /// Schema-level refusals — every malformed head fails decode
        /// before any transport policy runs.
        #[test]
        fn file_pull_req_schema_refusals() {
            let mut out = [0u8; 128];
            let mut tmp = [0u8; 128];
            let mut enc = move |flags: u32, seq: u32, off: u32, want: u32, name: &[u8]| {
                FilePullReqSpec {
                    pull_token: PULL_TOKEN,
                    flags,
                    seq,
                    file_off: off,
                    want_len: want,
                    name,
                }
                .encode(&mut tmp)
            };
            // seq 0 without BEGIN.
            assert_eq!(enc(0, 0, 0, 64, b""), Err(ExecError::InvalidFlags));
            // BEGIN on a later seq.
            assert_eq!(
                enc(FILE_PULL_FLAG_BEGIN, 1, 0, 64, b"n"),
                Err(ExecError::InvalidFlags)
            );
            // Unknown flag bit.
            assert_eq!(
                enc(0x80, 0, 0, 64, b"n"),
                Err(ExecError::InvalidFlags)
            );
            // BEGIN with a non-zero file_off.
            assert_eq!(
                enc(FILE_PULL_FLAG_BEGIN, 0, 4, 64, b"n"),
                Err(ExecError::InvalidLength)
            );
            // BEGIN without a name.
            assert_eq!(
                enc(FILE_PULL_FLAG_BEGIN, 0, 0, 64, b""),
                Err(ExecError::ArgEmpty)
            );
            // Name interior NUL.
            assert_eq!(
                enc(FILE_PULL_FLAG_BEGIN, 0, 0, 64, b"a\0b"),
                Err(ExecError::ArgInteriorNul)
            );
            // want_len 0 is absurd; over the 1 KiB window cap is refused.
            assert_eq!(enc(0, 1, 4, 0, b""), Err(ExecError::InvalidLength));
            assert_eq!(enc(0, 1, 4, 1025, b""), Err(ExecError::InvalidLength));
            // Name over the 32-byte VFS bound.
            assert_eq!(
                enc(FILE_PULL_FLAG_BEGIN, 0, 0, 64, &[b'n'; 33]),
                Err(ExecError::ArgTooLong)
            );
            // A name on a non-BEGIN request is incoherent.
            assert_eq!(enc(0, 1, 4, 64, b"n"), Err(ExecError::InvalidFlags));
            // Zero token.
            let bad_tok = FilePullReqSpec {
                pull_token: 0,
                flags: FILE_PULL_FLAG_BEGIN,
                seq: 0,
                file_off: 0,
                want_len: 64,
                name: b"n",
            };
            assert_eq!(bad_tok.encode(&mut out), Err(ExecError::InvalidToken));
            // Decode-side: wrong length and non-zero reserved word.
            let n = FilePullReqSpec {
                pull_token: PULL_TOKEN,
                flags: FILE_PULL_FLAG_BEGIN,
                seq: 0,
                file_off: 0,
                want_len: 64,
                name: b"n",
            }
            .encode(&mut out)
            .unwrap();
            assert_eq!(n, FILE_PULL_REQ_LEN);
            assert_eq!(
                FilePullReq::decode(&out[..63]),
                Err(ExecError::InvalidLength)
            );
            let mut raw = [0u8; 64];
            raw[..n].copy_from_slice(&out[..n]);
            raw[28] = 1; // rsvd word must be zero on the wire
            assert_eq!(
                FilePullReq::decode(&raw),
                Err(ExecError::ReservedNotZero)
            );
        }

        /// Response payload interlocks — the three dispositions, the
        /// seq-BEGIN pairing, the served-extent arithmetic, and the
        /// FNV-1a-32 integrity word.
        #[test]
        fn file_pull_resp_interlocks() {
            let chunk = [0x5Au8; 64];
            // DONE at the tail: off + len == total.
            let done = FilePullRespSpec {
                pull_token: PULL_TOKEN,
                flags: 0,
                seq: 1,
                file_off: 1984,
                total_len: 2048,
                status: GCP_PULL_ST_DONE,
                errno: 0,
                chunk: &chunk,
            };
            let mut out = [0u8; 2048];
            let n = done.encode(&mut out).unwrap();
            assert_eq!(n, FILE_PULL_RESP_PREFIX_LEN + 64);
            let dec = FilePullResp::decode(&out[..n]).unwrap();
            assert_eq!(dec.status, GCP_PULL_ST_DONE);
            assert_eq!(dec.chunk, &chunk[..]);
            // DATA mid-stream: off + len < total.
            let data = FilePullRespSpec {
                pull_token: PULL_TOKEN,
                flags: FILE_PULL_FLAG_BEGIN,
                seq: 0,
                file_off: 0,
                total_len: 2048,
                status: GCP_PULL_ST_DATA,
                errno: 0,
                chunk: &[0x11u8; 1024],
            };
            let n = data.encode(&mut out).unwrap();
            let dec = FilePullResp::decode(&out[..n]).unwrap();
            assert_eq!(dec.status, GCP_PULL_ST_DATA);
            assert_eq!(dec.flags, FILE_PULL_FLAG_BEGIN);
            // DENIED carries no bytes and no total.
            let denied = FilePullRespSpec {
                pull_token: PULL_TOKEN,
                flags: 0,
                seq: 0,
                file_off: 0,
                total_len: 0,
                status: GCP_PULL_ST_DENIED,
                errno: ERRNO_ENOENT,
                chunk: &[],
            };
            let n = denied.encode(&mut out).unwrap();
            assert_eq!(n, FILE_PULL_RESP_PREFIX_LEN);
            let dec = FilePullResp::decode(&out[..n]).unwrap();
            assert_eq!(dec.errno, ERRNO_ENOENT);
            // DENIED without errno / DATA over the stage / DONE short of
            // the total are all incoherent at encode time.
            assert_eq!(
                FilePullRespSpec {
                    pull_token: PULL_TOKEN,
                    flags: 0,
                    seq: 0,
                    file_off: 0,
                    total_len: 0,
                    status: GCP_PULL_ST_DENIED,
                    errno: 0,
                    chunk: &[],
                }
                .encode(&mut out),
                Err(ExecError::InvalidFlags)
            );
            assert_eq!(
                FilePullRespSpec {
                    pull_token: PULL_TOKEN,
                    flags: FILE_PULL_FLAG_BEGIN,
                    seq: 0,
                    file_off: 0,
                    total_len: 2049, // over the stage bound
                    status: GCP_PULL_ST_DATA,
                    errno: 0,
                    chunk: &chunk,
                }
                .encode(&mut out),
                Err(ExecError::InvalidLength)
            );
            // DONE whose extent stops short of the declared total.
            assert_eq!(
                FilePullRespSpec {
                    pull_token: PULL_TOKEN,
                    flags: 0,
                    seq: 1,
                    file_off: 1024,
                    total_len: 2048,
                    status: GCP_PULL_ST_DONE,
                    errno: 0,
                    chunk: &chunk, // 64B lands at 1088, not 2048
                }
                .encode(&mut out),
                Err(ExecError::InvalidLength)
            );
            // DATA whose extent reaches the total must be DONE.
            assert_eq!(
                FilePullRespSpec {
                    pull_token: PULL_TOKEN,
                    flags: FILE_PULL_FLAG_BEGIN,
                    seq: 0,
                    file_off: 0,
                    total_len: 64,
                    status: GCP_PULL_ST_DATA,
                    errno: 0,
                    chunk: &chunk,
                }
                .encode(&mut out),
                Err(ExecError::InvalidLength)
            );
            // BEGIN flag on a non-zero seq.
            assert_eq!(
                FilePullRespSpec {
                    pull_token: PULL_TOKEN,
                    flags: FILE_PULL_FLAG_BEGIN,
                    seq: 1,
                    file_off: 1024,
                    total_len: 2048,
                    status: GCP_PULL_ST_DONE,
                    errno: 0,
                    chunk: &[0u8; 1024],
                }
                .encode(&mut out),
                Err(ExecError::InvalidFlags)
            );
            // Checksum tamper: flip one payload byte, decode must refuse.
            let n = done.encode(&mut out).unwrap();
            out[n - 1] ^= 0xFF;
            assert_eq!(
                FilePullResp::decode(&out[..n]),
                Err(ExecError::ChecksumMismatch)
            );
            // pull_chunk_sum is FNV-1a-32 — pin the known answer so a
            // schema-side drift cannot silently change the wire word.
            assert_eq!(pull_chunk_sum(&[]), 0x811C_9DC5);
            assert_eq!(pull_chunk_sum(b"a"), 0xE40C_292C);
        }

        /// The response frame carries EXTENSION|RESPONSE|ACK + the
        /// chunk payload and classifies back as a `PullResp`.
        #[test]
        fn file_pull_resp_frame_on_wire() {
            let neg = pull_negotiation(true, true);
            let mut out = [0u8; 2048];
            let spec = FilePullRespSpec {
                pull_token: PULL_TOKEN,
                flags: FILE_PULL_FLAG_BEGIN,
                seq: 0,
                file_off: 0,
                total_len: 2048,
                status: GCP_PULL_ST_DATA,
                errno: 0,
                chunk: &[0x77u8; 1024],
            };
            let n = encode_file_pull_response_frame(&spec, REQUEST_ID, EPOCH, V10, &mut out)
                .unwrap();
            let frame = Frame::decode(&out[..n]).unwrap();
            assert_eq!(frame.header.message_type, FILE_PULL_TYPE);
            assert!(frame.header.flags.contains(Flags::EXTENSION));
            assert!(frame.header.flags.contains(Flags::RESPONSE));
            assert!(frame.header.flags.contains(Flags::ACK));
            assert_eq!(frame.header.request_id, REQUEST_ID);
            assert_eq!(frame.header.status, StatusCode::OK);
            match classify_exec(&frame, &neg).unwrap() {
                Some(ExecInbound::PullResp { request_id, resp: Some(r), .. }) => {
                    assert_eq!(request_id, REQUEST_ID);
                    assert_eq!(r.pull_token, PULL_TOKEN);
                    assert_eq!(r.status, GCP_PULL_ST_DATA);
                    assert_eq!(r.chunk, &[0x77u8; 1024][..]);
                }
                other => panic!("expected PullResp, got {other:?}"),
            }
        }

        /// `guest_file_pull` is an independent bit: a pull frame on a
        /// session that never committed it fails closed
        /// `FeatureNotNegotiated` before the payload is decoded.
        #[test]
        fn file_pull_requires_negotiated_bit() {
            let mut out = [0u8; 512];
            let n = pull_req_frame(
                FILE_PULL_FLAG_BEGIN, 0, 0, 1024, b"x.bin", &mut out);
            let frame = Frame::decode(&out[..n]).unwrap();
            // Peer offered exec but not the pull bit.
            let neg = pull_negotiation(true, false);
            assert_eq!(
                classify_exec(&frame, &neg),
                Err(ExecAdapterError::FeatureNotNegotiated)
            );
            let both = pull_negotiation(true, true);
            assert!(both.feature_negotiated(FEATURE_GUEST_FILE_PULL));
            match classify_exec(&frame, &both).unwrap() {
                Some(ExecInbound::PullReq { .. }) => {}
                other => panic!("expected PullReq, got {other:?}"),
            }
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
        }
    }
}
