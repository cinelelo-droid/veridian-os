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
    use crate::guest_control::adapter::{classify_inbound, AdapterError, StreamDecoder, StreamPoll};
    use crate::guest_control::wire::{
        encode_frame, DecodeError, Flags, Frame, Header, MessageType, StatusCode, Version,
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

    // ─── Feature-on draft coverage ──────────────────────────────────────

    #[cfg(feature = "gcp-exec")]
    mod exec_enabled {
        use super::*;
        use crate::gcp_exec::{
            ExecCommand, ExecCommandSpec, ExecError, ExecOutput, ExecOutputSpec,
            ExecResultPayload, ExecStream, ExecTermReason, ERRNO_ENOSYS, EXEC_COMMAND_PREFIX_LEN,
            EXEC_COMMAND_TYPE, EXEC_FLAG_STDERR, EXEC_FLAG_STDOUT, EXEC_NO_EXIT_CODE,
            EXEC_OUT_FLAG_FINAL, EXEC_OUTPUT_TYPE, MAX_EXEC_ARGS, MAX_EXEC_ARGV_LEN,
            MAX_EXEC_ARG_LEN, MAX_EXEC_OUTPUT_CHUNK, MAX_EXEC_TIMEOUT_MS, MAX_EXIT_CODE,
        };
        use crate::guest_control::exec::{
            classify_exec, dispatch_exec_command, encode_exec_command_frame,
            encode_exec_output_frame, encode_exec_result_frame, exec_not_implemented_response,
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

        #[test]
        fn exec_command_request_roundtrip() {
            let args: [&[u8]; 3] = [b"/bin/echo", b"-n", b"hello"];
            let mut out = [0u8; 8192];
            let n = command_frame(&args, &mut out);
            let frame = Frame::decode(&out[..n]).unwrap();
            assert_eq!(frame.header.message_type, EXEC_COMMAND_TYPE);
            assert!(frame.header.flags.contains(Flags::EXTENSION));
            assert!(!frame.header.flags.contains(Flags::EVENT));
            assert_eq!(frame.header.request_id, REQUEST_ID);
            assert_eq!(frame.header.epoch, EPOCH);
            match classify_exec(&frame).unwrap() {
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
            let n = command_frame(&[b"/bin/sh", b"-c", b"true"], &mut out);
            let frame = Frame::decode(&out[..n]).unwrap();
            let result = dispatch_exec_command(&frame).unwrap();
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
            let n = command_frame(&[b"/usr/bin/env"], &mut req);
            let frame = Frame::decode(&req[..n]).unwrap();

            let mut resp = [0u8; 256];
            let rn = exec_not_implemented_response(&frame, EPOCH, V10, &mut resp).unwrap();
            let rframe = Frame::decode(&resp[..rn]).unwrap();
            assert_eq!(rframe.header.message_type, EXEC_COMMAND_TYPE);
            assert!(rframe.header.flags.contains(Flags::EXTENSION));
            assert!(rframe.header.flags.contains(Flags::RESPONSE));
            assert!(rframe.header.flags.contains(Flags::ACK));
            assert_eq!(rframe.header.request_id, REQUEST_ID);
            assert_eq!(rframe.header.status, StatusCode::OK);
            match classify_exec(&rframe).unwrap() {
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
            match classify_exec(&frame).unwrap() {
                Some(ExecInbound::Result {
                    result: Some(back), ..
                }) => assert_eq!(back, result),
                other => panic!("expected Result, got {other:?}"),
            }
        }

        #[test]
        fn exec_output_event_roundtrip() {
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
            match classify_exec(&frame).unwrap() {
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
            let mut out = [0u8; 8192];
            let n = command_frame(&[b"/bin/ls", b"/"], &mut out);
            let mut decoder: StreamDecoder = StreamDecoder::new();
            decoder.push(b"ttyS0 interleave\r\n");
            decoder.push(&out[..n]);
            assert_eq!(decoder.poll(), StreamPoll::Ready);
            let frame = decoder.frame().unwrap();
            assert!(matches!(
                classify_exec(&frame),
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
                classify_exec(&frame),
                Ok(Some(ExecInbound::Command { request_id: REQUEST_ID, .. }))
            ));
            assert!(decoder.stats().resyncs >= 1);
        }

        #[test]
        fn exec_wrong_flag_shapes_rejected() {
            // Frames that pass the wire envelope but violate per-kind
            // extension flag rules must never reach dispatch.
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
                classify_exec(&frame),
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
                classify_exec(&frame),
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
                classify_exec(&frame),
                Err(ExecAdapterError::Flags(DecodeError::InvalidMessageFlags))
            );
        }

        #[test]
        fn exec_dispatch_wrong_shape_and_non_exec() {
            // Dispatch only accepts the request shape; other exec frames
            // and non-exec frames fail closed with distinct errors.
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
                dispatch_exec_command(&frame),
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
            assert_eq!(classify_exec(&frame), Ok(None));
            assert_eq!(
                dispatch_exec_command(&frame),
                Err(ExecAdapterError::NotExecFrame(MessageType::Heartbeat.raw()))
            );
        }

        #[test]
        fn exec_response_status_without_payload() {
            // A non-OK terminal response carries no result body; the
            // payload-free refusal path classifies cleanly.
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
            match classify_exec(&frame).unwrap() {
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
                classify_exec(&frame),
                Err(ExecAdapterError::UnexpectedPayload)
            );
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
            assert!(!is_exec_message_type(MessageType::StartComponent.raw()));
            assert!(!is_exec_message_type(0x8002));
        }
    }
}
