//! Lane 05 host tests for `guest_control::adapter`.
//!
//! These tests exercise the exact production `kernel/src/guest_control/`
//! sources (re-hosted via `#[path]` in this crate's lib). The centerpiece is
//! `component_start_round_trip_over_stream`: a full HELLO + NEGOTIATE_VERSION
//! handshake and a supervisor `StartComponent` request/response round trip
//! carried entirely over adapter-encoded bytes and `StreamDecoder` reassembly
//! — including Linux console text interleaved on the same byte stream, which
//! is the honest model of a COM1-muxed Linux guest channel.

use phase5_gcp_adapter_tests::guest_control::adapter::{
    classify_inbound, encode_event_frame, encode_hello, encode_request, encode_request_frame,
    encode_response_frame, AdapterError, InboundClass, StreamDecoder, StreamPoll,
};
use phase5_gcp_adapter_tests::guest_control::state::{
    ComponentRegistryState, GuestControlPlane, Handshake, InboundResponse, OutboundRequestState,
    OutboundRequestTracker, RequestDisposition, RequestMeta, ResponseDisposition,
};
use phase5_gcp_adapter_tests::guest_control::wire::{
    encode_frame, ComponentInstanceId, ComponentTypeId, DecodeError, Flags, Frame, Header,
    HelloPayload, LaunchProfileId, MessageType, Role, ShutdownGuestPayload,
    ShutdownGuestResponsePayload, ShutdownMode, StartComponentPayload, StatusCode, Version,
    VersionRange, VersionSelectionPayload, MAX_GCP_PAYLOAD_LEN, MAX_MESSAGE_LEN,
    MIN_SUPPORTED_MINOR, SUPPORTED_FEATURES,
};

/// A full GCP-1 session advertises and negotiates the complete feature set;
/// `GuestControlPlane::start_initial_epoch` requires the component and grant
/// registries' features to be negotiated before it opens an epoch.
const FEATURES: u64 = SUPPORTED_FEATURES;
const EPOCH: u64 = 1;
const NEGOTIATE_REQUEST_ID: u64 = 1;
const VERSION_FLOOR: Version = Version {
    major: 1,
    minor: MIN_SUPPORTED_MINOR,
};

fn hello(role: Role, epoch: u64, instance_id: u64, nonce: u64) -> HelloPayload {
    HelloPayload {
        role,
        versions: VersionRange::new(VERSION_FLOOR, Version { major: 1, minor: 1 }),
        minimum_acceptable: VERSION_FLOOR,
        epoch,
        instance_id,
        features: FEATURES,
        max_message_len: MAX_MESSAGE_LEN,
        max_pending_requests: 64,
        session_nonce: nonce,
    }
}

/// Pulls the next fully reassembled frame out of `decoder`, asserting that a
/// `Ready` transition is reachable within `bytes`-bounded polling.
fn next_frame<'a>(decoder: &'a mut StreamDecoder) -> Frame<'a> {
    for _ in 0..8 {
        match decoder.poll() {
            StreamPoll::Ready => return decoder.frame().expect("ready without frame"),
            StreamPoll::NeedMore | StreamPoll::Rejected(_) => {}
        }
    }
    panic!("decoder never reported Ready");
}

/// Runs HELLO and NEGOTIATE_VERSION over real wire bytes between two fresh
/// handshakes, returning the operational (supervisor, guest) pair. Every
/// cross-endpoint value travels through `encode_*` + `StreamDecoder` +
/// `classify_inbound`, so the test fails if the adapter distorts anything the
/// handshake depends on.
fn wire_handshake_pair() -> (Handshake, Handshake) {
    let mut supervisor = Handshake::new(hello(Role::Supervisor, EPOCH, 10, 100)).unwrap();
    let mut guest = Handshake::new(hello(Role::GuestAgent, EPOCH, 20, 200)).unwrap();
    supervisor.transport_ready().unwrap();
    guest.transport_ready().unwrap();

    // Supervisor's view of guest->supervisor traffic and vice versa.
    let mut sup_rx: StreamDecoder = StreamDecoder::new();
    let mut guest_rx: StreamDecoder = StreamDecoder::new();
    let mut wire = [0u8; 512];

    // supervisor -> guest : HELLO
    let n = encode_hello(&supervisor.local_hello_to_send().unwrap(), &mut wire).unwrap();
    guest_rx.push(&wire[..n]);
    let frame = next_frame(&mut guest_rx);
    let InboundClass::Event(meta) = classify_inbound(&frame).unwrap() else {
        panic!("HELLO did not classify as an event");
    };
    assert_eq!(meta.message_type, MessageType::Hello);
    let hello_in = HelloPayload::decode(frame.payload).unwrap();
    guest_rx.consume();
    assert!(guest.receive_hello(hello_in).is_ok());

    // guest -> supervisor : HELLO
    let n = encode_hello(&guest.local_hello_to_send().unwrap(), &mut wire).unwrap();
    sup_rx.push(&wire[..n]);
    let frame = next_frame(&mut sup_rx);
    let hello_in = HelloPayload::decode(frame.payload).unwrap();
    sup_rx.consume();
    assert!(supervisor.receive_hello(hello_in).is_ok());

    // supervisor -> guest : NEGOTIATE_VERSION request (pre-operational, so
    // the header is emitted at the protocol floor).
    let selection = supervisor.begin_negotiation(NEGOTIATE_REQUEST_ID).unwrap();
    let selection_bytes = selection.encode().unwrap();
    let n = encode_request_frame(
        MessageType::NegotiateVersion,
        NEGOTIATE_REQUEST_ID,
        EPOCH,
        &selection_bytes,
        VERSION_FLOOR,
        &mut wire,
    )
    .unwrap();
    guest_rx.push(&wire[..n]);
    let frame = next_frame(&mut guest_rx);
    let InboundClass::Request(meta) = classify_inbound(&frame).unwrap() else {
        panic!("NEGOTIATE_VERSION did not classify as a request");
    };
    assert_eq!(meta.request_id, NEGOTIATE_REQUEST_ID);
    let selection_in = VersionSelectionPayload::decode(frame.payload).unwrap();
    guest_rx.consume();
    assert!(guest
        .receive_negotiation(NEGOTIATE_REQUEST_ID, selection_in)
        .is_ok());
    guest
        .confirm_negotiation(NEGOTIATE_REQUEST_ID, selection_in)
        .unwrap();

    // guest -> supervisor : NEGOTIATE_VERSION response (RESPONSE|ACK echo of
    // the accepted selection; handshake-level, not a ledger response).
    let flags = Flags::from_bits(Flags::RESPONSE | Flags::ACK).unwrap();
    let header = Header::new_for_version(
        VERSION_FLOOR,
        MessageType::NegotiateVersion,
        flags,
        NEGOTIATE_REQUEST_ID,
        EPOCH,
        0,
        StatusCode::OK,
        selection_bytes.len() as u32,
    )
    .unwrap();
    let n = encode_frame(header, &[], &selection_bytes, &mut wire).unwrap();
    sup_rx.push(&wire[..n]);
    let frame = next_frame(&mut sup_rx);
    let InboundClass::Response(meta) = classify_inbound(&frame).unwrap() else {
        panic!("NEGOTIATE_VERSION ack did not classify as a response");
    };
    assert_eq!(meta.request_id, NEGOTIATE_REQUEST_ID);
    let selection_back = VersionSelectionPayload::decode(frame.payload).unwrap();
    sup_rx.consume();
    supervisor
        .confirm_negotiation(NEGOTIATE_REQUEST_ID, selection_back)
        .unwrap();

    assert_eq!(supervisor.selected_version(), guest.selected_version());
    (supervisor, guest)
}

fn start_component_payload() -> StartComponentPayload {
    StartComponentPayload {
        component_instance_id: ComponentInstanceId::new(9).unwrap(),
        component_type_id: ComponentTypeId::new([4; 16]).unwrap(),
        launch_profile_id: LaunchProfileId::new(11).unwrap(),
        start_flags: 0,
    }
}

// ─── Send-path unit tests ──────────────────────────────────────────────

#[test]
fn request_frame_encodes_canonical_header_and_payload() {
    let payload = start_component_payload().encode().unwrap();
    let mut out = [0u8; 256];
    let version = Version { major: 1, minor: 1 };
    let n = encode_request_frame(
        MessageType::StartComponent,
        77,
        EPOCH,
        &payload,
        version,
        &mut out,
    )
    .unwrap();
    let frame = Frame::decode(&out[..n]).unwrap();
    assert_eq!(frame.header.message_type, MessageType::StartComponent.raw());
    assert_eq!(frame.header.request_id, 77);
    assert_eq!(frame.header.epoch, EPOCH);
    assert_eq!(frame.header.flags, Flags::empty());
    assert_eq!(frame.header.service_id, 0);
    assert_eq!((frame.header.major, frame.header.minor), (1, 1));
    assert_eq!(frame.payload, &payload[..]);
    let InboundClass::Request(meta) = classify_inbound(&frame).unwrap() else {
        panic!("request frame misclassified");
    };
    assert_eq!(meta.version, version);
}

#[test]
fn cancel_request_carries_cancel_flag() {
    let mut out = [0u8; 128];
    let payload = [0u8; 24];
    let n = encode_request_frame(
        MessageType::CancelRequest,
        5,
        EPOCH,
        &payload,
        VERSION_FLOOR,
        &mut out,
    )
    .unwrap();
    let frame = Frame::decode(&out[..n]).unwrap();
    assert!(frame.header.flags.contains(Flags::CANCEL));
    assert!(matches!(
        classify_inbound(&frame),
        Ok(InboundClass::Request(_))
    ));
}

#[test]
fn non_request_kinds_are_rejected_by_request_encoder() {
    let mut out = [0u8; 128];
    for kind in [
        MessageType::Hello,
        MessageType::Heartbeat,
        MessageType::ReportHealth,
        MessageType::ReportCrash,
    ] {
        assert_eq!(
            encode_request_frame(kind, 1, EPOCH, &[], VERSION_FLOOR, &mut out),
            Err(AdapterError::InvalidKind)
        );
    }
    // Events likewise reject request encoding into `encode_event_frame`.
    assert_eq!(
        encode_event_frame(MessageType::ShutdownGuest, EPOCH, &[], VERSION_FLOOR, &mut out),
        Err(AdapterError::InvalidKind)
    );
}

#[test]
fn encode_request_gates_on_live_outbound_state() {
    let (supervisor, _guest) = wire_handshake_pair();
    let mut tracker = OutboundRequestTracker::new();
    tracker.start_initial_epoch(&supervisor).unwrap();
    let shutdown = ShutdownGuestPayload {
        mode: ShutdownMode::Graceful,
        reason_code: 7,
    };
    let request = tracker
        .prepare_shutdown(&supervisor, shutdown, 1_000_000)
        .unwrap();
    let version = supervisor.selected_version().unwrap();
    let mut out = [0u8; 256];
    // Prepared is sendable.
    encode_request(&request, version, &mut out).unwrap();

    // Drive the record to a terminal state with a semantically valid
    // accepted response (shutdown responses echo the request fields).
    tracker.mark_send_attempted(request.id).unwrap();
    tracker.mark_send_accepted(request.id).unwrap();
    tracker.mark_pending(request.id).unwrap();
    let response_payload = ShutdownGuestResponsePayload {
        mode: shutdown.mode,
        reason_code: shutdown.reason_code,
    }
    .encode()
    .unwrap();
    let meta = RequestMeta {
        message_type: MessageType::ShutdownGuest,
        flags: Flags::from_bits(Flags::RESPONSE | Flags::ACK).unwrap(),
        request_id: request.id,
        epoch: EPOCH,
        service_id: 0,
        status: StatusCode::OK,
        version,
    };
    assert_eq!(
        tracker.apply_response(&supervisor, meta, &response_payload),
        Ok(ResponseDisposition::Accepted)
    );
    let record = tracker.get(request.id).unwrap();
    assert_eq!(record.state, OutboundRequestState::Completed(StatusCode::OK));
    // Terminal records must never produce wire bytes again.
    assert_eq!(
        encode_request(&record, version, &mut out),
        Err(AdapterError::NotSendable)
    );
}

#[test]
fn response_frame_encodes_flags_and_round_trips() {
    let mut payload = [0u8; MAX_GCP_PAYLOAD_LEN];
    payload[..4].copy_from_slice(&[1, 2, 3, 4]);
    let response = InboundResponse {
        request_id: 42,
        message_type: MessageType::StopComponent,
        status: StatusCode::OK,
        payload_len: 4,
        payload,
    };
    let mut out = [0u8; 256];
    let n = encode_response_frame(&response, EPOCH, Version::CURRENT, &mut out).unwrap();
    let frame = Frame::decode(&out[..n]).unwrap();
    assert!(frame.header.flags.contains(Flags::RESPONSE));
    assert!(frame.header.flags.contains(Flags::ACK));
    assert_eq!(frame.header.request_id, 42);
    assert_eq!(frame.header.status, StatusCode::OK);
    assert_eq!(frame.payload, &[1, 2, 3, 4]);
    assert!(matches!(
        classify_inbound(&frame),
        Ok(InboundClass::Response(meta)) if meta.request_id == 42
    ));
}

#[test]
fn hello_frame_encodes_at_protocol_floor() {
    let hello = hello(Role::GuestAgent, EPOCH, 20, 200);
    let mut out = [0u8; 256];
    let n = encode_hello(&hello, &mut out).unwrap();
    let frame = Frame::decode(&out[..n]).unwrap();
    assert_eq!(frame.header.message_type, MessageType::Hello.raw());
    assert!(frame.header.flags.contains(Flags::EVENT));
    assert_eq!(frame.header.request_id, 0);
    assert_eq!(
        (frame.header.major, frame.header.minor),
        (1, MIN_SUPPORTED_MINOR)
    );
    let decoded = HelloPayload::decode(frame.payload).unwrap();
    assert_eq!(decoded, hello);
    assert!(matches!(
        classify_inbound(&frame),
        Ok(InboundClass::Event(_))
    ));
}

#[test]
fn encode_hello_rejects_invalid_payload() {
    let mut bad = hello(Role::GuestAgent, EPOCH, 20, 200);
    bad.epoch = 0;
    let mut out = [0u8; 256];
    assert!(matches!(
        encode_hello(&bad, &mut out),
        Err(AdapterError::Payload(_))
    ));
}

#[test]
fn unknown_extension_type_surfaces_as_unsupported() {
    // EXTENSION-flagged unknown kinds decode (the registry policy rejects
    // them at admission); the classifier must not guess a class for them.
    let flags = Flags::from_bits(Flags::EXTENSION).unwrap();
    let header = Header::new_with_extension_for_version(
        VERSION_FLOOR,
        0x7fff,
        flags,
        9,
        EPOCH,
        0,
        StatusCode::OK,
        8,
        0,
    )
    .unwrap();
    let mut out = [0u8; 256];
    let n = encode_frame(header, &[0xAB; 8], &[], &mut out).unwrap();
    let frame = Frame::decode(&out[..n]).unwrap();
    assert_eq!(
        classify_inbound(&frame),
        Err(AdapterError::UnsupportedMessageType(0x7fff))
    );
}

// ─── Stream-decoder unit tests ─────────────────────────────────────────

fn encoded_request(id: u64) -> ([u8; 256], usize) {
    let payload = start_component_payload().encode().unwrap();
    let mut out = [0u8; 256];
    let n = encode_request_frame(
        MessageType::StartComponent,
        id,
        EPOCH,
        &payload,
        Version::CURRENT,
        &mut out,
    )
    .unwrap();
    (out, n)
}

#[test]
fn stream_decoder_clean_frame() {
    let (buf, n) = encoded_request(1);
    let mut decoder: StreamDecoder = StreamDecoder::new();
    decoder.push(&buf[..n]);
    assert_eq!(decoder.poll(), StreamPoll::Ready);
    let frame = decoder.frame().unwrap();
    assert_eq!(frame.header.request_id, 1);
    let emitted_len = frame.header.total_len as usize;
    drop(frame);
    decoder.consume();
    assert_eq!(decoder.stats().emitted, 1);
    assert_eq!(decoder.stats().dropped, 0);
    assert_eq!(decoder.buffered(), 0);
    assert_eq!(emitted_len, n);
}

#[test]
fn stream_decoder_byte_at_a_time() {
    let (buf, n) = encoded_request(2);
    let mut decoder: StreamDecoder = StreamDecoder::new();
    for (i, &byte) in buf[..n].iter().enumerate() {
        decoder.push(&[byte]);
        if i + 1 < n {
            assert_eq!(decoder.poll(), StreamPoll::NeedMore);
        }
    }
    assert_eq!(decoder.poll(), StreamPoll::Ready);
    assert_eq!(decoder.frame().unwrap().header.request_id, 2);
}

#[test]
fn stream_decoder_resyncs_past_linux_console_text() {
    // The concrete transport this models: the Linux guest's ttyS0 console
    // output shares the byte stream that would carry GCP frames.
    let console = b"[    0.000000] Linux version 6.x\r\nVeridianOS Linux guest init reached\r\n";
    let (buf, n) = encoded_request(3);
    let mut decoder: StreamDecoder = StreamDecoder::new();
    decoder.push(console);
    assert_eq!(decoder.poll(), StreamPoll::NeedMore);
    assert_eq!(decoder.stats().dropped as usize, console.len() - 0);
    decoder.push(&buf[..n]);
    assert_eq!(decoder.poll(), StreamPoll::Ready);
    assert_eq!(decoder.frame().unwrap().header.request_id, 3);
    assert!(decoder.stats().resyncs >= 1);
}

#[test]
fn stream_decoder_magic_split_across_pushes() {
    let (buf, n) = encoded_request(4);
    let mut decoder: StreamDecoder = StreamDecoder::new();
    // Split inside the magic and mid-header; no resync may be lost.
    decoder.push(&buf[..2]); // "VG"
    assert_eq!(decoder.poll(), StreamPoll::NeedMore);
    decoder.push(&buf[2..9]); // "CP" + part of header
    assert_eq!(decoder.poll(), StreamPoll::NeedMore);
    decoder.push(&buf[9..n]);
    assert_eq!(decoder.poll(), StreamPoll::Ready);
    assert_eq!(decoder.frame().unwrap().header.request_id, 4);
    assert_eq!(decoder.stats().dropped, 0);
}

#[test]
fn stream_decoder_false_magic_suffix_is_recovered() {
    // 'V','G' then a non-'P' continuation: the suffix must not be retained.
    let (buf, n) = encoded_request(5);
    let mut decoder: StreamDecoder = StreamDecoder::new();
    decoder.push(b"console VG");
    decoder.push(b"X not magic"); // 'VG' + 'X' is not a marker
    decoder.push(&buf[..n]);
    assert_eq!(decoder.poll(), StreamPoll::Ready);
    assert_eq!(decoder.frame().unwrap().header.request_id, 5);
    assert_eq!(decoder.stats().dropped as usize, 10 + 11);
}

#[test]
fn stream_decoder_rejected_frame_resyncs_to_next() {
    let (buf, n) = encoded_request(6);
    let mut corrupt = buf;
    // Corrupt payload_len so total_len stays consistent but validation fails:
    // payload_offset + payload_len != total_len.
    corrupt[52] = u8::wrapping_add(corrupt[52], 4);
    let mut decoder: StreamDecoder = StreamDecoder::new();
    decoder.push(&corrupt[..n]);
    decoder.push(&buf[..n]); // one valid frame behind the corrupt one
    assert!(matches!(
        decoder.poll(),
        StreamPoll::Rejected(DecodeError::InvalidTotalLength)
    ));
    assert_eq!(decoder.poll(), StreamPoll::Ready);
    assert_eq!(decoder.frame().unwrap().header.request_id, 6);
}

#[test]
fn stream_decoder_oversized_header_is_skipped() {
    let (buf, n) = encoded_request(7);
    assert!(n > 96); // 64-byte header + 40-byte StartComponent payload
    // CAP < declared total_len but >= BASE_HEADER_LEN: the header itself is
    // buffered, declares a frame that can never fit, and is skipped.
    let mut decoder = StreamDecoder::<96>::new();
    decoder.push(&buf[..96]);
    assert_eq!(decoder.poll(), StreamPoll::NeedMore);
    assert_eq!(decoder.stats().oversized, 1);
    // A legal small frame behind it is still delivered.
    let mut small = [0u8; 128];
    let sn = encode_event_frame(
        MessageType::Heartbeat,
        EPOCH,
        &[0u8; 32],
        Version::CURRENT,
        &mut small,
    )
    .unwrap();
    assert_eq!(sn, 96);
    decoder.push(&small[..sn]);
    assert_eq!(decoder.poll(), StreamPoll::Ready);
    assert_eq!(
        decoder.frame().unwrap().header.message_type,
        MessageType::Heartbeat.raw()
    );
}

#[test]
fn stream_decoder_two_frames_one_push() {
    let (a, an) = encoded_request(10);
    let (b, bn) = encoded_request(11);
    let mut decoder: StreamDecoder = StreamDecoder::new();
    decoder.push(&a[..an]);
    decoder.push(&b[..bn]);
    assert_eq!(decoder.poll(), StreamPoll::Ready);
    assert_eq!(decoder.frame().unwrap().header.request_id, 10);
    decoder.consume();
    assert_eq!(decoder.poll(), StreamPoll::Ready);
    assert_eq!(decoder.frame().unwrap().header.request_id, 11);
    decoder.consume();
    assert_eq!(decoder.stats().emitted, 2);
    assert_eq!(decoder.stats().dropped, 0);
}

#[test]
fn stream_decoder_push_does_not_corrupt_ready_frame() {
    let (buf, n) = encoded_request(12);
    let mut decoder: StreamDecoder = StreamDecoder::new();
    decoder.push(&buf[..n]);
    assert_eq!(decoder.poll(), StreamPoll::Ready);
    decoder.push(b"trailing garbage while ready");
    let frame = decoder.frame().unwrap();
    assert_eq!(frame.header.request_id, 12);
    assert_eq!(frame.header.total_len as usize, n);
}

#[test]
fn stream_decoder_reset_clears_partial_state() {
    let (buf, n) = encoded_request(13);
    let mut decoder: StreamDecoder = StreamDecoder::new();
    decoder.push(b"garbage");
    decoder.push(&buf[..16]);
    decoder.reset();
    assert_eq!(decoder.buffered(), 0);
    assert_eq!(decoder.stats().dropped, 0);
    decoder.push(&buf[..n]);
    assert_eq!(decoder.poll(), StreamPoll::Ready);
}

// ─── End-to-end loopback ───────────────────────────────────────────────

/// The honest adapter seam: a supervisor `OutboundRequestTracker` on one end,
/// a `GuestControlPlane` on the other, bytes moved by `encode_request` /
/// `encode_response_frame` and `StreamDecoder`. This is the complete contract
/// a real transport (COM1 UART on the Linux smoke path, virtio-console later)
/// must implement; it does NOT claim a working Linux app-execution channel —
/// `StartComponent` is the GCP component-lifecycle surface, not a Linux
/// process ABI.
#[test]
fn component_start_round_trip_over_stream() {
    let (sup_session, guest_session) = wire_handshake_pair();
    let version = sup_session.selected_version().unwrap();
    assert_eq!(version, Version { major: 1, minor: 1 });

    let mut sup_tracker = OutboundRequestTracker::new();
    sup_tracker.start_initial_epoch(&sup_session).unwrap();
    let mut guest = GuestControlPlane::new();
    guest.start_initial_epoch(&guest_session).unwrap();

    // 1. Supervisor prepares a StartComponent request (Prepared state).
    let request = sup_tracker
        .prepare_start_component(&sup_session, start_component_payload(), 1_000_000)
        .unwrap();
    assert_eq!(request.state, OutboundRequestState::Prepared);

    // 2. Adapter send path: encode the retained record, mark the transport
    //    transitions exactly as the state machine models them.
    let mut tx = [0u8; 256];
    let n = encode_request(&request, version, &mut tx).unwrap();
    sup_tracker.mark_send_attempted(request.id).unwrap();
    // ... UART write would happen here ...
    sup_tracker.mark_send_accepted(request.id).unwrap();
    sup_tracker.mark_pending(request.id).unwrap();

    // 3. Guest receive path: the frame arrives byte-split across
    //    pushes with Linux console text before and after it (the
    //    muxed-ttyS0 reality). Garbage inside a frame is correctly
    //    rejected; garbage between frames is resynchronized past.
    let mut guest_rx: StreamDecoder = StreamDecoder::new();
    let split = n / 2;
    guest_rx.push(b"[    1.337] random: fast init done\r\n");
    guest_rx.push(&tx[..split]);
    guest_rx.push(&tx[split..n]);
    guest_rx.push(b"more console noise\r\n");
    assert_eq!(guest_rx.poll(), StreamPoll::Ready);
    assert!(guest_rx.stats().resyncs >= 1);
    let frame = guest_rx.frame().unwrap();
    let InboundClass::Request(meta) = classify_inbound(&frame).unwrap() else {
        panic!("StartComponent did not classify as a request");
    };
    assert_eq!(meta.message_type, MessageType::StartComponent);
    assert_eq!(meta.request_id, request.id);
    assert_eq!(meta.epoch, EPOCH);
    assert_eq!(meta.version, version);

    // 4. Guest ledger admission + coordinated two-phase lifecycle commit.
    let admission = guest
        .admit_request(&guest_session, meta, frame.payload)
        .unwrap();
    assert_eq!(admission.disposition, RequestDisposition::Accepted);
    let token = admission.token().expect("admitted request has a token");
    guest.prepare(token).unwrap();
    guest.commit(token).unwrap();
    let response = guest.complete(token, StatusCode::OK).unwrap();
    assert_eq!(response.message_type, MessageType::StartComponent);
    assert_eq!(response.status, StatusCode::OK);

    // 5. The component registry crossed its commit points.
    let record = guest
        .components()
        .get(ComponentInstanceId::new(9).unwrap())
        .expect("component record retained");
    assert_eq!(record.state, ComponentRegistryState::Running);

    // 6. Response back over the wire to the supervisor.
    let mut sup_rx: StreamDecoder = StreamDecoder::new();
    let mut rx = [0u8; 256];
    let rn = encode_response_frame(&response, EPOCH, version, &mut rx).unwrap();
    sup_rx.push(&rx[..rn]);
    assert_eq!(sup_rx.poll(), StreamPoll::Ready);
    let frame = sup_rx.frame().unwrap();
    let InboundClass::Response(meta) = classify_inbound(&frame).unwrap() else {
        panic!("response did not classify as a response");
    };
    let disposition = sup_tracker
        .apply_response(&sup_session, meta, frame.payload)
        .unwrap();
    assert_eq!(disposition, ResponseDisposition::Accepted);
    assert_eq!(
        sup_tracker.get(request.id).unwrap().state,
        OutboundRequestState::Completed(StatusCode::OK)
    );
}
