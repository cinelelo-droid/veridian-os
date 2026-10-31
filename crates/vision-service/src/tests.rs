use super::*;
use alloc::format;
use vision_protocol::{
    Crc32, DataFragment, Response, decode_request, decode_response, label, parse_components,
    parse_ocr, parse_projections, parse_stats, parse_threshold,
};

const OWNER_A: u64 = 0x1001;
const OWNER_B: u64 = 0x2002;
const SLOT_A: u64 = 16;
const SLOT_B: u64 = 17;

fn pgm(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
    assert_eq!(pixels.len(), width as usize * height as usize);
    let mut out = format!("P5\n{} {}\n255\n", width, height).into_bytes();
    out.extend_from_slice(pixels);
    out
}

fn square_pgm(offset: u32) -> Vec<u8> {
    let w = 12u32;
    let h = 8u32;
    let mut px = alloc::vec![255u8; (w * h) as usize];
    for y in 2..4u32 {
        for x in offset..offset + 2 {
            px[(y * w + x) as usize] = 0;
        }
    }
    pgm(w, h, &px)
}

fn text_pgm() -> Vec<u8> {
    let rows = [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11];
    let w = 24u32;
    let h = 30u32;
    let mut px = alloc::vec![255u8; (w * h) as usize];
    let scale = 3u32;
    for (gy, row) in rows.iter().enumerate() {
        for gx in 0..5u32 {
            if row & (1 << (4 - gx)) == 0 {
                continue;
            }
            for sy in 0..scale {
                for sx in 0..scale {
                    let x = 6 + gx * scale + sx;
                    let y = 6 + gy as u32 * scale + sy;
                    px[(y * w + x) as usize] = 0;
                }
            }
        }
    }
    pgm(w, h, &px)
}

fn blank_pgm() -> Vec<u8> {
    pgm(16, 10, &alloc::vec![255u8; 160])
}

fn response(out: Outcome) -> (Response, u64) {
    let action = out.response.expect("service produced no response");
    let parsed = decode_response(action.message.label, &action.message.words).expect("bad response");
    (parsed, action.endpoint_slot)
}

fn status(resp: &Response) -> u16 {
    match resp {
        Response::StartAck { status, .. }
        | Response::DataAck { status, .. }
        | Response::FinishAck { status, .. }
        | Response::RunAck { status, .. }
        | Response::QueryAck { status, .. }
        | Response::Chunk { status, .. }
        | Response::CancelAck { status, .. } => *status,
        Response::Pong { .. } => STATUS_OK,
    }
}

fn start(svc: &mut Service, owner: u64, slot: u64, payload: &[u8], now: u64) -> u32 {
    let out = svc.handle(
        owner,
        Some(slot),
        Request::Start {
            total_len: payload.len() as u32,
        },
        now,
    );
    let (resp, endpoint) = response(out);
    assert_eq!(endpoint, slot);
    match resp {
        Response::StartAck {
            status: STATUS_OK,
            session,
            ..
        } => session,
        other => panic!("start failed: {:?}", status(&other)),
    }
}

fn send_fragment(
    svc: &mut Service,
    owner: u64,
    session: u32,
    index: u16,
    offset: u32,
    bytes: &[u8],
    now: u64,
) -> Response {
    let mut data = [0u8; 48];
    data[..bytes.len()].copy_from_slice(bytes);
    let out = svc.handle(
        owner,
        None,
        Request::Data(DataFragment {
            session,
            index,
            offset,
            len: bytes.len(),
            data,
        }),
        now,
    );
    response(out).0
}

fn send_all(svc: &mut Service, owner: u64, session: u32, payload: &[u8], now: u64) {
    for (i, chunk) in payload.chunks(48).enumerate() {
        let resp = send_fragment(svc, owner, session, i as u16, (i * 48) as u32, chunk, now);
        assert_eq!(status(&resp), STATUS_OK, "fragment {i}: {resp:?}");
    }
}

fn finish(svc: &mut Service, owner: u64, session: u32, payload: &[u8], crc: u32, now: u64) -> Response {
    let frags = ((payload.len() + 47) / 48) as u32;
    let out = svc.handle(
        owner,
        None,
        Request::Finish {
            session,
            total_len: payload.len() as u32,
            crc,
            fragments: frags,
        },
        now,
    );
    response(out).0
}

fn crc(payload: &[u8]) -> u32 {
    let mut c = Crc32::new();
    c.update(payload);
    c.finalize()
}

fn run(svc: &mut Service, owner: u64, session: u32, op: u8, params: &[u64], now: u64) -> Response {
    let mut p = [0u64; 6];
    p[..params.len()].copy_from_slice(params);
    let out = svc.handle(
        owner,
        None,
        Request::Run {
            session,
            op,
            params: p,
            param_count: params.len() as u8,
        },
        now,
    );
    response(out).0
}

fn get_all(svc: &mut Service, owner: u64, session: u32, total: u32, now: u64) -> Vec<u8> {
    let mut out = Vec::new();
    let mut offset = 0u32;
    while offset < total {
        let resp = response(svc.handle(
            owner,
            None,
            Request::Get {
                session,
                offset,
                max_len: 32,
            },
            now,
        ))
        .0;
        match resp {
            Response::Chunk {
                status: STATUS_OK,
                offset: chunk_offset,
                len,
                total: chunk_total,
                data,
                ..
            } => {
                assert_eq!(chunk_offset, offset);
                assert_eq!(chunk_total, total);
                out.extend_from_slice(&data[..len]);
                offset += len as u32;
            }
            other => panic!("bad chunk {other:?}"),
        }
    }
    out
}

fn run_and_collect(
    svc: &mut Service,
    owner: u64,
    session: u32,
    op: u8,
    params: &[u64],
    now: u64,
) -> Vec<u8> {
    let ack = run(svc, owner, session, op, params, now);
    let len = match ack {
        Response::RunAck {
            status: STATUS_OK,
            result_len,
            ..
        } => result_len,
        other => panic!("run failed: {:?}", status(&other)),
    };
    get_all(svc, owner, session, len, now)
}

#[test]
fn full_session_stats_components_projections() {
    let mut svc = Service::new();
    let img = square_pgm(4);
    let session = start(&mut svc, OWNER_A, SLOT_A, &img, 10);
    send_all(&mut svc, OWNER_A, session, &img, 11);
    let fin = finish(&mut svc, OWNER_A, session, &img, crc(&img), 12);
    assert_eq!(status(&fin), STATUS_OK);
    match fin {
        Response::FinishAck {
            width,
            height,
            format,
            ..
        } => assert_eq!((width, height, format), (12, 8, 0)),
        _ => panic!(),
    }

    let stats = run_and_collect(&mut svc, OWNER_A, session, vision_protocol::RUN_STATS, &[], 13);
    let stats = parse_stats(&stats).unwrap();
    assert_eq!((stats.width, stats.height, stats.format), (12, 8, 0));
    assert_eq!(stats.min, 0);
    assert_eq!(stats.max, 255);
    assert_eq!(stats.pixels, 96);
    assert_eq!(stats.histogram[0], 4);
    assert_eq!(stats.histogram[255], 92);

    let comps = run_and_collect(
        &mut svc,
        OWNER_A,
        session,
        vision_protocol::RUN_COMPONENTS,
        &[0, 0, 1, 8, 32],
        14,
    );
    let comps = parse_components(&comps).unwrap();
    assert_eq!(comps.boxes.len(), 1);
    assert_eq!(
        (comps.boxes[0].x, comps.boxes[0].y, comps.boxes[0].w, comps.boxes[0].h, comps.boxes[0].area),
        (4, 2, 2, 2, 4)
    );

    let proj = run_and_collect(
        &mut svc,
        OWNER_A,
        session,
        vision_protocol::RUN_PROJECTIONS,
        &[0, 0],
        15,
    );
    let proj = parse_projections(&proj).unwrap();
    assert_eq!(proj.width, 12);
    assert_eq!(proj.height, 8);
    assert_eq!(proj.rows[2], 2);
    assert_eq!(proj.rows[0], 0);
    assert_eq!(proj.cols[4], 2);
    assert_eq!(proj.cols[0], 0);

    let thr = run_and_collect(
        &mut svc,
        OWNER_A,
        session,
        vision_protocol::RUN_THRESHOLD,
        &[0, 0],
        16,
    );
    let thr = parse_threshold(&thr).unwrap();
    assert_eq!(thr.foreground, 4);
    assert_eq!(thr.mode, 0);

    let out = svc.handle(
        OWNER_A,
        None,
        Request::Cancel { session },
        17,
    );
    let (resp, slot) = response(out);
    assert_eq!(slot, SLOT_A);
    assert_eq!(status(&resp), STATUS_OK);
    assert_eq!(out.revoke[0], SLOT_A);
    assert_eq!(svc.session_count(), 0);
    assert_eq!(svc.reserved_bytes(), 0);
}

#[test]
fn ocr_end_to_end_and_blank() {
    let mut svc = Service::new();
    let img = text_pgm();
    let session = start(&mut svc, OWNER_A, SLOT_A, &img, 1);
    send_all(&mut svc, OWNER_A, session, &img, 2);
    assert_eq!(status(&finish(&mut svc, OWNER_A, session, &img, crc(&img), 3)), STATUS_OK);
    let res = run_and_collect(
        &mut svc,
        OWNER_A,
        session,
        vision_protocol::RUN_OCR,
        &[15, 6, 1, 560_000, 8_000, 3],
        4,
    );
    let ocr = parse_ocr(&res).unwrap();
    assert_eq!(ocr.text, "A");
    assert_eq!(ocr.chars.len(), 1);
    assert_eq!(ocr.unknown, 0);
    assert!(ocr.chars[0].confidence > 500);
    assert_eq!(ocr.words.len(), 1);
    assert_eq!(ocr.lines.len(), 1);

    // Blank image: success with empty text, not an error.
    let blank = blank_pgm();
    let s2 = start(&mut svc, OWNER_A, SLOT_A, &blank, 5);
    send_all(&mut svc, OWNER_A, s2, &blank, 6);
    assert_eq!(status(&finish(&mut svc, OWNER_A, s2, &blank, crc(&blank), 7)), STATUS_OK);
    let res = run_and_collect(
        &mut svc,
        OWNER_A,
        s2,
        vision_protocol::RUN_OCR,
        &[15, 6, 1, 560_000, 8_000, 3],
        8,
    );
    let ocr = parse_ocr(&res).unwrap();
    assert!(ocr.text.is_empty());
    assert_eq!(ocr.chars.len(), 0);
}

#[test]
fn interleaved_clients_do_not_mix() {
    let mut svc = Service::new();
    let a = square_pgm(2);
    let b = square_pgm(7);
    let sa = start(&mut svc, OWNER_A, SLOT_A, &a, 1);
    let sb = start(&mut svc, OWNER_B, SLOT_B, &b, 2);
    assert_ne!(sa, sb);

    let mut chunks_a: Vec<&[u8]> = a.chunks(48).collect();
    let mut chunks_b: Vec<&[u8]> = b.chunks(48).collect();
    let mut i = 0u16;
    while !chunks_a.is_empty() || !chunks_b.is_empty() {
        if let Some(chunk) = chunks_a.first().copied() {
            let r = send_fragment(&mut svc, OWNER_A, sa, i, i as u32 * 48, chunk, 3);
            assert_eq!(status(&r), STATUS_OK);
            chunks_a.remove(0);
        }
        if let Some(chunk) = chunks_b.first().copied() {
            let r = send_fragment(&mut svc, OWNER_B, sb, i, i as u32 * 48, chunk, 3);
            assert_eq!(status(&r), STATUS_OK);
            chunks_b.remove(0);
        }
        i += 1;
    }
    assert_eq!(status(&finish(&mut svc, OWNER_A, sa, &a, crc(&a), 4)), STATUS_OK);
    assert_eq!(status(&finish(&mut svc, OWNER_B, sb, &b, crc(&b), 4)), STATUS_OK);

    let ca = run_and_collect(&mut svc, OWNER_A, sa, vision_protocol::RUN_COMPONENTS, &[0, 0, 1, 8, 32], 5);
    let cb = run_and_collect(&mut svc, OWNER_B, sb, vision_protocol::RUN_COMPONENTS, &[0, 0, 1, 8, 32], 5);
    let ca = parse_components(&ca).unwrap();
    let cb = parse_components(&cb).unwrap();
    assert_eq!(ca.boxes[0].x, 2);
    assert_eq!(cb.boxes[0].x, 7);
    assert_eq!(svc.session_count(), 2);
}

#[test]
fn sequence_offset_and_crc_are_enforced() {
    let mut svc = Service::new();
    let img = square_pgm(4);
    let session = start(&mut svc, OWNER_A, SLOT_A, &img, 1);

    // Out-of-order fragment.
    let r = send_fragment(&mut svc, OWNER_A, session, 1, 0, &img[..10], 2);
    assert_eq!(status(&r), STATUS_SEQUENCE);
    // Wrong offset.
    let r = send_fragment(&mut svc, OWNER_A, session, 0, 5, &img[..10], 2);
    assert_eq!(status(&r), STATUS_SEQUENCE);
    // Overshoot.
    let r = send_fragment(&mut svc, OWNER_A, session, 0, img.len() as u32 - 2, &[0u8; 10], 2);
    assert_eq!(status(&r), STATUS_SEQUENCE);
    // Correct.
    send_all(&mut svc, OWNER_A, session, &img, 3);
    // Wrong CRC keeps the session receiving.
    let r = finish(&mut svc, OWNER_A, session, &img, crc(&img) ^ 1, 4);
    assert_eq!(status(&r), STATUS_CRC);
    let r = finish(&mut svc, OWNER_A, session, &img, crc(&img), 5);
    assert_eq!(status(&r), STATUS_OK);
    // A second finish is a state error, not a crash.
    let r = finish(&mut svc, OWNER_A, session, &img, crc(&img), 6);
    assert_eq!(status(&r), STATUS_BAD_STATE);
}

#[test]
fn wrong_owner_cannot_read_or_cancel() {
    let mut svc = Service::new();
    let img = square_pgm(4);
    let session = start(&mut svc, OWNER_A, SLOT_A, &img, 1);
    send_all(&mut svc, OWNER_A, session, &img, 2);
    assert_eq!(status(&finish(&mut svc, OWNER_A, session, &img, crc(&img), 3)), STATUS_OK);

    // No reply endpoint on a non-START message, so the impostor gets no
    // response; crucially, the owner's session is untouched.
    let out = svc.handle(OWNER_B, None, Request::Query { session }, 4);
    assert!(out.response.is_none());
    let out = svc.handle(OWNER_B, None, Request::Cancel { session }, 4);
    assert!(out.response.is_none());
    assert!(svc.session(session, OWNER_A).is_some());

    let out = svc.handle(OWNER_A, None, Request::Query { session }, 5);
    let (resp, _) = response(out);
    match resp {
        Response::QueryAck { status: STATUS_OK, state: SESSION_STATE_READY, .. } => {}
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn limits_budget_and_idle_reaping() {
    let mut svc = Service::new();
    svc.set_idle_ticks(100);
    // Two maximal reservations cannot fit the 1.5 MB budget.
    let big = alloc::vec![0u8; MAX_ENCODED_BYTES as usize];
    let out = svc.handle(
        OWNER_A,
        Some(SLOT_A),
        Request::Start { total_len: big.len() as u32 },
        0,
    );
    let (resp, _) = response(out);
    let first = match resp {
        Response::StartAck { status: STATUS_OK, session, .. } => session,
        other => panic!("first start failed {:?}", status(&other)),
    };
    let out = svc.handle(
        OWNER_B,
        Some(SLOT_B),
        Request::Start { total_len: big.len() as u32 },
        0,
    );
    let (resp, _) = response(out);
    assert_eq!(status(&resp), STATUS_BUDGET);
    assert_eq!(out.revoke[0], SLOT_B);

    assert!(svc.session(first, OWNER_A).is_some());
    let out = svc.sweep(101);
    assert_eq!(out.revoke_count, 1);
    assert_eq!(out.revoke[0], SLOT_A);
    assert_eq!(svc.session_count(), 0);
    assert_eq!(svc.reserved_bytes(), 0);
}

#[test]
fn per_owner_limit() {
    let mut svc = Service::new();
    let img = square_pgm(1);
    let _a = start(&mut svc, OWNER_A, SLOT_A, &img, 1);
    let _b = start(&mut svc, OWNER_A, SLOT_B, &img, 2);
    let out = svc.handle(
        OWNER_A,
        Some(18),
        Request::Start { total_len: img.len() as u32 },
        3,
    );
    let (resp, _) = response(out);
    assert_eq!(status(&resp), STATUS_LIMIT_CLIENTS);
    assert_eq!(out.revoke[0], 18);
}

#[test]
fn decode_error_is_typed_and_recoverable_by_cancel() {
    let mut svc = Service::new();
    let bad = b"P5\n4 4\n255\n\x00\x01".to_vec();
    let session = start(&mut svc, OWNER_A, SLOT_A, &bad, 1);
    send_all(&mut svc, OWNER_A, session, &bad, 2);
    let r = finish(&mut svc, OWNER_A, session, &bad, crc(&bad), 3);
    assert_eq!(status(&r), STATUS_DECODE);
    let r = run(&mut svc, OWNER_A, session, vision_protocol::RUN_STATS, &[], 4);
    assert_eq!(status(&r), STATUS_BAD_STATE);
    let out = svc.handle(OWNER_A, None, Request::Cancel { session }, 5);
    let (resp, _) = response(out);
    assert_eq!(status(&resp), STATUS_OK);
    assert_eq!(svc.reserved_bytes(), 0);
}

#[test]
fn cancellation_and_repetition_leave_no_state() {
    let mut svc = Service::new();
    let img = square_pgm(3);
    for i in 0..200u64 {
        let session = start(&mut svc, OWNER_A, SLOT_A, &img, i * 10);
        send_fragment(&mut svc, OWNER_A, session, 0, 0, &img[..10], i * 10 + 1);
        let out = svc.handle(OWNER_A, None, Request::Cancel { session }, i * 10 + 2);
        let (resp, _) = response(out);
        assert_eq!(status(&resp), STATUS_OK);
        assert_eq!(svc.session_count(), 0);
        assert_eq!(svc.reserved_bytes(), 0);
    }
}

#[test]
fn get_result_ranges_and_chunking() {
    let mut svc = Service::new();
    let img = square_pgm(4);
    let session = start(&mut svc, OWNER_A, SLOT_A, &img, 1);
    send_all(&mut svc, OWNER_A, session, &img, 2);
    finish(&mut svc, OWNER_A, session, &img, crc(&img), 3);
    let ack = run(&mut svc, OWNER_A, session, vision_protocol::RUN_STATS, &[], 4);
    let total = match ack {
        Response::RunAck { result_len, .. } => result_len,
        _ => panic!(),
    };
    assert!(total > 32, "stats should need several chunks");
    let out = svc.handle(
        OWNER_A,
        None,
        Request::Get { session, offset: total + 1, max_len: 32 },
        5,
    );
    let (resp, _) = response(out);
    assert_eq!(status(&resp), STATUS_RESULT_RANGE);
    let bytes = get_all(&mut svc, OWNER_A, session, total, 6);
    assert_eq!(bytes.len(), total as usize);
    assert_eq!(parse_stats(&bytes).unwrap().width, 12);
}

#[test]
fn query_reports_transfer_progress() {
    let mut svc = Service::new();
    let img = square_pgm(4);
    let session = start(&mut svc, OWNER_A, SLOT_A, &img, 1);
    let half = 48.min(img.len() / 2);
    send_fragment(&mut svc, OWNER_A, session, 0, 0, &img[..half], 2);
    let out = svc.handle(OWNER_A, None, Request::Query { session }, 3);
    let (resp, _) = response(out);
    match resp {
        Response::QueryAck {
            status: STATUS_OK,
            state: SESSION_STATE_RECEIVING,
            received,
            expected,
            progress,
            ..
        } => {
            assert_eq!(received as usize, half);
            assert_eq!(expected as usize, img.len());
            assert!(progress > 0 && progress < 1000);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn request_decoder_feeds_service() {
    let mut svc = Service::new();
    let img = square_pgm(1);
    let mut words = [0u64; 8];
    words[0] = img.len() as u64;
    let req = decode_request(label(OP_START, false), &words).unwrap();
    let out = svc.handle(OWNER_A, Some(SLOT_A), req, 1);
    let (resp, _) = response(out);
    assert_eq!(status(&resp), STATUS_OK);
}

#[test]
fn abandon_owner_after_send_timeout() {
    let mut svc = Service::new();
    let img = square_pgm(1);
    let _ = start(&mut svc, OWNER_A, SLOT_A, &img, 1);
    let _ = start(&mut svc, OWNER_B, SLOT_B, &img, 1);
    let out = svc.expire_owner(OWNER_A);
    assert_eq!(out.revoke_count, 1);
    assert_eq!(out.revoke[0], SLOT_A);
    assert_eq!(svc.session_count(), 1);
}

#[test]
fn edges_operation_is_bounded_and_checked() {
    let mut svc = Service::new();
    let img = square_pgm(4);
    let session = start(&mut svc, OWNER_A, SLOT_A, &img, 1);
    send_all(&mut svc, OWNER_A, session, &img, 2);
    finish(&mut svc, OWNER_A, session, &img, crc(&img), 3);
    let bytes = run_and_collect(&mut svc, OWNER_A, session, vision_protocol::RUN_EDGES, &[100], 4);
    let e = vision_protocol::parse_edges(&bytes).unwrap();
    assert_eq!((e.width, e.height), (12, 8));
    assert_eq!(e.threshold, 100);
    assert!(e.max > 100);
    let bad = run(&mut svc, OWNER_A, session, vision_protocol::RUN_EDGES, &[9999], 5);
    assert_eq!(status(&bad), STATUS_BAD_PARAM);
}
