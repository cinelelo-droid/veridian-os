#![no_std]
#![no_main]

//! Independent Ring 3 client for the vision service.
//!
//! It looks the service up in the naming server, transfers its own reply
//! endpoint capability in `START`, sends images as bounded 48-byte fragments,
//! runs real operations and verifies the decoded results against ground truth.
//! It does not use the LLM agent or any shared frame.

extern crate alloc;

use alloc::format;
use alloc::vec::Vec;
use core::panic::PanicInfo;

use libveridian::ipc::{LookupRequest, OP_LOOKUP, ServiceName};
use libveridian::syscalls::{ipc_call, ipc_receive_timeout, ipc_send_timeout, print, yield_now};
use libveridian::types::{
    AGENT_HEAP_BASE, CHILD_CSPACE_REGISTRY_SLOT, CHILD_CSPACE_SELF_ENDPOINT_SLOT, CapRights,
    CapType, Capability, MessageRegisters, RecvOutput, VISION_CLIENT_HEAP_SIZE,
};
use vision_protocol::{
    Crc32, MAX_RESULT_BYTES, OP_CANCEL, OP_DATA, OP_FINISH, OP_GET, OP_RUN, OP_START, Response,
    STATUS_CRC, STATUS_OK, STATUS_SEQUENCE, decode_response, label, parse_components, parse_ocr,
};

const SERVER_NAME: &str = "vision_agent";
const SEND_TIMEOUT: u64 = 2_000_000;
const RECV_TIMEOUT: u64 = 20_000_000;
const MAX_FRAGMENT: usize = vision_protocol::MAX_FRAGMENT_PAYLOAD;

const CLEAN_IMG: &[u8] = include_bytes!("../../testdata/vision-corpus/clean_1.pgm");
const CLEAN_GT: &str = include_str!("../../testdata/vision-corpus/clean_1.gt.txt");
const NOISY_IMG: &[u8] = include_bytes!("../../testdata/vision-corpus/noisy_1.pgm");
const NOISY_GT: &str = include_str!("../../testdata/vision-corpus/noisy_1.gt.txt");
const BMP_IMG: &[u8] = include_bytes!("../../testdata/vision-corpus/bmp_text.bmp");
const BMP_GT: &str = include_str!("../../testdata/vision-corpus/bmp_text.gt.txt");
const PPM_IMG: &[u8] = include_bytes!("../../testdata/vision-corpus/ppm_text.ppm");
const PPM_GT: &str = include_str!("../../testdata/vision-corpus/ppm_text.gt.txt");
const LOW_IMG: &[u8] = include_bytes!("../../testdata/vision-corpus/lowcontrast_1.pgm");
const LOW_GT: &str = include_str!("../../testdata/vision-corpus/lowcontrast_1.gt.txt");

const OCR_PARAMS: [u64; 6] = [15, 6, 1, 650_000, 8_000, 3];

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print("[vision_client] Booting...\n");
    libveridian::allocator::init_heap(AGENT_HEAP_BASE as usize, VISION_CLIENT_HEAP_SIZE as usize);
    let (used, free) = libveridian::allocator::heap_stats();
    print("[vision_client] heap used=");
    print_u64(used as u64);
    print(" free=");
    print_u64(free as u64);
    print("\n");

    let server = lookup_service(SERVER_NAME);
    print("[vision_client] service endpoint found\n");

    let mut checks = 0u32;
    let mut failures = 0u32;
    match run_suite(server, &mut checks) {
        Ok(()) => {}
        Err(()) => failures += 1,
    }
    let (used2, free2) = libveridian::allocator::heap_stats();
    print("[vision_client] heap end used=");
    print_u64(used2 as u64);
    print(" free=");
    print_u64(free2 as u64);
    print("\n");
    if failures == 0 {
        print("[vision-e2e] PASS checks=");
        print_u64(checks as u64);
        print("\n");
    } else {
        print("[vision-e2e] FAIL failures=");
        print_u64(failures as u64);
        print("\n");
    }
    loop {
        yield_now();
    }
}

fn lookup_service(name: &str) -> u64 {
    loop {
        let mut msg = MessageRegisters::empty();
        msg.words[0] = OP_LOOKUP;
        let req = LookupRequest {
            name: ServiceName::from_str(name),
        };
        let words = req.name.into_words();
        msg.words[1..5].copy_from_slice(&words);
        msg.info.length = 5;
        let mut out = RecvOutput::new();
        ipc_call(CHILD_CSPACE_REGISTRY_SLOT, &msg, &mut out, 0);
        if out.words[0] == 0 && out.extra_caps_count > 0 {
            return out.cap_slots[0];
        }
        yield_now();
    }
}

fn run_suite(server: u64, checks: &mut u32) -> Result<(), ()> {
    // 1. Full OCR on several formats and degradations.
    let cases: [(&str, &[u8], &str); 5] = [
        ("clean_1", CLEAN_IMG, CLEAN_GT),
        ("noisy_1", NOISY_IMG, NOISY_GT),
        ("lowcontrast_1", LOW_IMG, LOW_GT),
        ("bmp_text", BMP_IMG, BMP_GT),
        ("ppm_text", PPM_IMG, PPM_GT),
    ];
    for (name, image, gt) in cases {
        match ocr_case(server, name, image, gt) {
            Ok((cer, wer)) if cer == 0.0 && wer == 0.0 => *checks += 1,
            Ok(_) => {
                print("[vision-e2e] FAIL ocr mismatch name=");
                print(name);
                print("\n");
                return Err(());
            }
            Err(()) => {
                print("[vision-e2e] FAIL ocr transport name=");
                print(name);
                print("\n");
                return Err(());
            }
        }
    }

    // 2. Runtime-generated geometry, not a fixture: one rectangle at a known
    //    position must produce exactly one bounding box with the exact area.
    if !components_case(server)? {
        return Err(());
    }
    *checks += 1;

    // 3. Two sessions interleaved fragment-by-fragment; results must not mix.
    if !interleaved_case(server, checks)? {
        return Err(());
    }

    // 4. Out-of-order fragment and bad CRC are rejected, then the session
    //    still completes successfully.
    if !negative_case(server)? {
        return Err(());
    }
    *checks += 1;

    // 5. Repeated start/cancel cycles must not wedge the service.
    for i in 0..3 {
        let (session, ack) = start_session(server, CLEAN_IMG.len() as u32)?;
        if status_of(&ack) != STATUS_OK {
            print("[vision-e2e] FAIL repeat start\n");
            return Err(());
        }
        cancel_session(server, session)?;
        print("[vision-e2e] cancel iteration=");
        print_u64(i + 1);
        print("\n");
    }
    *checks += 1;
    Ok(())
}

fn ocr_case(server: u64, name: &str, image: &[u8], gt: &str) -> Result<(f64, f64), ()> {
    let start_cycles = rdtsc();
    let (session, ack) = start_session(server, image.len() as u32)?;
    if status_of(&ack) != STATUS_OK {
        return Err(());
    }
    send_payload(server, session, image)?;
    let fin = finish_session(server, session, image)?;
    if status_of(&fin) != STATUS_OK {
        return Err(());
    }
    let result = run_operation(server, session, vision_protocol::RUN_OCR, &OCR_PARAMS)?;
    let ocr = parse_ocr(&result).map_err(|_| ())?;
    let cycles = rdtsc().wrapping_sub(start_cycles);
    let expected = gt.trim_end();
    let got = ocr.text.trim_end();
    let cer = levenshtein(got.as_bytes(), expected.as_bytes()) as f64 / expected.len().max(1) as f64;
    let expected_words = expected.split_whitespace().collect::<Vec<_>>();
    let got_words = got.split_whitespace().collect::<Vec<_>>();
    let wer = levenshtein(
        got_words.join(" ").as_bytes(),
        expected_words.join(" ").as_bytes(),
    ) as f64
        / expected_words.len().max(1) as f64;
    print("[vision-e2e] OCR name=");
    print(name);
    print(" text=");
    print(got);
    print(" chars=");
    print_u64(ocr.chars.len() as u64);
    print(" unknown=");
    print_u64(ocr.unknown as u64);
    print(" conf_min=");
    print_u64(ocr.conf_min as u64);
    print(" conf_avg=");
    print_u64(ocr.conf_avg as u64);
    print(" cer_x10000=");
    print_u64((cer * 10000.0) as u64);
    print(" wer_x10000=");
    print_u64((wer * 10000.0) as u64);
    print(" cycles=");
    print_u64(cycles);
    print("\n");
    cancel_session(server, session)?;
    Ok((cer, wer))
}

fn components_case(server: u64) -> Result<bool, ()> {
    let w = 96u32;
    let h = 64u32;
    let mut pixels = alloc::vec![255u8; (w * h) as usize];
    let (rx, ry, rw, rh) = (10u32, 12u32, 30u32, 20u32);
    for y in ry..ry + rh {
        for x in rx..rx + rw {
            pixels[(y * w + x) as usize] = 0;
        }
    }
    let mut image = format!("P5\n{} {}\n255\n", w, h).into_bytes();
    image.extend_from_slice(&pixels);
    let (session, _) = start_session(server, image.len() as u32)?;
    send_payload(server, session, &image)?;
    if status_of(&finish_session(server, session, &image)?) != STATUS_OK {
        return Err(());
    }
    let bytes = run_operation(server, session, vision_protocol::RUN_COMPONENTS, &[0, 0, 1, 8, 32])?;
    let comps = parse_components(&bytes).map_err(|_| ())?;
    cancel_session(server, session)?;
    if comps.boxes.len() != 1 {
        print("[vision-e2e] FAIL components count\n");
        return Ok(false);
    }
    let b = comps.boxes[0];
    print("[vision-e2e] COMPONENTS count=1 x=");
    print_u64(b.x as u64);
    print(" y=");
    print_u64(b.y as u64);
    print(" w=");
    print_u64(b.w as u64);
    print(" h=");
    print_u64(b.h as u64);
    print(" area=");
    print_u64(b.area as u64);
    print("\n");
    Ok((b.x as u32, b.y as u32, b.w as u32, b.h as u32, b.area) == (rx, ry, rw, rh, rw * rh))
}

fn interleaved_case(server: u64, checks: &mut u32) -> Result<bool, ()> {
    let (sa, ack) = start_session(server, CLEAN_IMG.len() as u32)?;
    if status_of(&ack) != STATUS_OK {
        return Err(());
    }
    let (sb, ack) = start_session(server, NOISY_IMG.len() as u32)?;
    if status_of(&ack) != STATUS_OK {
        return Err(());
    }
    let mut ia = 0usize;
    let mut ib = 0usize;
    let mut oa = 0u32;
    let mut ob = 0u32;
    while ia < CLEAN_IMG.len() || ib < NOISY_IMG.len() {
        if ia < CLEAN_IMG.len() {
            let end = (ia + MAX_FRAGMENT).min(CLEAN_IMG.len());
            let idx = (oa / MAX_FRAGMENT as u32) as u16;
            let r = send_fragment(server, sa, idx, oa, &CLEAN_IMG[ia..end])?;
            if status_of(&r) != STATUS_OK {
                return Err(());
            }
            oa += (end - ia) as u32;
            ia = end;
        }
        if ib < NOISY_IMG.len() {
            let end = (ib + MAX_FRAGMENT).min(NOISY_IMG.len());
            let idx = (ob / MAX_FRAGMENT as u32) as u16;
            let r = send_fragment(server, sb, idx, ob, &NOISY_IMG[ib..end])?;
            if status_of(&r) != STATUS_OK {
                return Err(());
            }
            ob += (end - ib) as u32;
            ib = end;
        }
    }
    if status_of(&finish_session(server, sa, CLEAN_IMG)?) != STATUS_OK
        || status_of(&finish_session(server, sb, NOISY_IMG)?) != STATUS_OK
    {
        return Err(());
    }
    let ra = run_operation(server, sa, vision_protocol::RUN_OCR, &OCR_PARAMS)?;
    let rb = run_operation(server, sb, vision_protocol::RUN_OCR, &OCR_PARAMS)?;
    let oa = parse_ocr(&ra).map_err(|_| ())?;
    let ob = parse_ocr(&rb).map_err(|_| ())?;
    cancel_session(server, sa)?;
    cancel_session(server, sb)?;
    let a_ok = oa.text.trim_end() == CLEAN_GT.trim_end();
    let b_ok = ob.text.trim_end() == NOISY_GT.trim_end();
    print("[vision-e2e] INTERLEAVE a=");
    print(oa.text.trim_end());
    print(" b=");
    print(ob.text.trim_end());
    print("\n");
    if a_ok && b_ok {
        *checks += 1;
        Ok(true)
    } else {
        Ok(false)
    }
}

fn negative_case(server: u64) -> Result<bool, ()> {
    let image = CLEAN_IMG;
    let (session, _) = start_session(server, image.len() as u32)?;
    // Skip the first fragment: index 1 at offset 0 must be rejected.
    let first_len = MAX_FRAGMENT.min(image.len());
    let bad = send_fragment(server, session, 1, 0, &image[..first_len])?;
    if status_of(&bad) != STATUS_SEQUENCE {
        print("[vision-e2e] FAIL negative sequence accepted\n");
        cancel_session(server, session)?;
        return Ok(false);
    }
    send_payload(server, session, image)?;
    let wrong = finish_with_crc(server, session, image, crc32(image) ^ 0xFFFF_FFFF)?;
    if status_of(&wrong) != STATUS_CRC {
        print("[vision-e2e] FAIL negative crc accepted\n");
        cancel_session(server, session)?;
        return Ok(false);
    }
    if status_of(&finish_session(server, session, image)?) != STATUS_OK {
        cancel_session(server, session)?;
        return Err(());
    }
    let result = run_operation(server, session, vision_protocol::RUN_OCR, &OCR_PARAMS)?;
    let ocr = parse_ocr(&result).map_err(|_| ())?;
    let ok = ocr.text.trim_end() == CLEAN_GT.trim_end();
    print("[vision-e2e] NEGATIVE sequence=rejected crc=rejected text=");
    print(ocr.text.trim_end());
    print("\n");
    cancel_session(server, session)?;
    Ok(ok)
}

fn start_session(server: u64, total: u32) -> Result<(u32, Response), ()> {
    let mut msg = MessageRegisters::empty();
    msg.words[0] = total as u64;
    msg.info.label = label(OP_START, false);
    msg.info.length = 1;
    msg.cap_transfer[0] = Some(Capability {
        cap_type: CapType::Endpoint,
        object_ref: CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        rights: CapRights::ALL,
        badge: 0,
    });
    msg.info.extra_caps = 1;
    if ipc_send_timeout(server, &msg, SEND_TIMEOUT) != 0 {
        return Err(());
    }
    let resp = receive_response()?;
    let session = match resp {
        Response::StartAck { session, .. } => session,
        _ => return Err(()),
    };
    Ok((session, resp))
}

fn send_fragment(
    server: u64,
    session: u32,
    index: u16,
    offset: u32,
    bytes: &[u8],
) -> Result<Response, ()> {
    if bytes.len() > MAX_FRAGMENT {
        return Err(());
    }
    let mut words = [0u64; 8];
    words[0] = session as u64 | ((index as u64) << 32) | ((bytes.len() as u64) << 48);
    words[1] = offset as u64;
    let mut packed = [0u8; 48];
    packed[..bytes.len()].copy_from_slice(bytes);
    for i in 0..6 {
        let mut w = [0u8; 8];
        w.copy_from_slice(&packed[i * 8..(i + 1) * 8]);
        words[2 + i] = u64::from_le_bytes(w);
    }
    exchange(server, label(OP_DATA, false), &words)
}

fn send_payload(server: u64, session: u32, payload: &[u8]) -> Result<(), ()> {
    let mut offset = 0usize;
    let mut index = 0u16;
    while offset < payload.len() {
        let end = (offset + MAX_FRAGMENT).min(payload.len());
        let resp = send_fragment(server, session, index, offset as u32, &payload[offset..end])?;
        match resp {
            Response::DataAck {
                status: STATUS_OK,
                received,
                ..
            } if received as usize == end => {}
            _ => return Err(()),
        }
        offset = end;
        index += 1;
    }
    Ok(())
}

fn finish_session(server: u64, session: u32, payload: &[u8]) -> Result<Response, ()> {
    finish_with_crc(server, session, payload, crc32(payload))
}

fn finish_with_crc(
    server: u64,
    session: u32,
    payload: &[u8],
    crc: u32,
) -> Result<Response, ()> {
    let frags = ((payload.len() + MAX_FRAGMENT - 1) / MAX_FRAGMENT) as u64;
    let mut words = [0u64; 8];
    words[0] = session as u64;
    words[1] = payload.len() as u64;
    words[2] = crc as u64;
    words[3] = frags;
    exchange(server, label(OP_FINISH, false), &words)
}

fn run_operation(
    server: u64,
    session: u32,
    op: u8,
    params: &[u64],
) -> Result<Vec<u8>, ()> {
    let mut words = [0u64; 8];
    words[0] = session as u64;
    words[1] = op as u64 | ((params.len() as u64) << 8);
    for (i, p) in params.iter().enumerate() {
        words[2 + i] = *p;
    }
    let resp = exchange(server, label(OP_RUN, false), &words)?;
    let total = match resp {
        Response::RunAck {
            status: STATUS_OK,
            result_len,
            ..
        } => result_len,
        _ => return Err(()),
    };
    if total as usize > MAX_RESULT_BYTES {
        return Err(());
    }
    let mut out = Vec::new();
    out.try_reserve_exact(total as usize).map_err(|_| ())?;
    let mut offset = 0u32;
    while offset < total {
        let mut w = [0u64; 8];
        w[0] = session as u64;
        w[1] = offset as u64;
        w[2] = 32;
        let resp = exchange(server, label(OP_GET, false), &w)?;
        match resp {
            Response::Chunk {
                status: STATUS_OK,
                offset: at,
                len,
                total: t,
                data,
                ..
            } if at == offset && t == total && len > 0 => {
                out.extend_from_slice(&data[..len]);
                offset += len as u32;
            }
            _ => return Err(()),
        }
    }
    Ok(out)
}

fn cancel_session(server: u64, session: u32) -> Result<(), ()> {
    let mut words = [0u64; 8];
    words[0] = session as u64;
    let resp = exchange(server, label(OP_CANCEL, false), &words)?;
    if status_of(&resp) == STATUS_OK {
        Ok(())
    } else {
        Err(())
    }
}

fn exchange(server: u64, label: u64, words: &[u64; 8]) -> Result<Response, ()> {
    let mut msg = MessageRegisters::empty();
    msg.words.copy_from_slice(words);
    msg.info.label = label;
    msg.info.length = 8;
    if ipc_send_timeout(server, &msg, SEND_TIMEOUT) != 0 {
        return Err(());
    }
    receive_response()
}

fn receive_response() -> Result<Response, ()> {
    let mut out = RecvOutput::new();
    let ret = ipc_receive_timeout(CHILD_CSPACE_SELF_ENDPOINT_SLOT, &mut out, RECV_TIMEOUT);
    if ret == u64::MAX || ret == u64::MAX - 1 || ret == u64::MAX - 2 {
        return Err(());
    }
    decode_response(out.label, &out.words).map_err(|_| ())
}

fn status_of(resp: &Response) -> u16 {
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

fn crc32(data: &[u8]) -> u32 {
    let mut c = Crc32::new();
    c.update(data);
    c.finalize()
}

fn levenshtein(a: &[u8], b: &[u8]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = alloc::vec![0usize; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        core::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

fn rdtsc() -> u64 {
    unsafe { core::arch::x86_64::_rdtsc() }
}

fn print_u64(mut value: u64) {
    let mut buf = [0u8; 20];
    if value == 0 {
        print("0");
        return;
    }
    let mut idx = buf.len();
    while value != 0 {
        idx -= 1;
        buf[idx] = b'0' + (value % 10) as u8;
        value /= 10;
    }
    let s = unsafe { core::str::from_utf8_unchecked(&buf[idx..]) };
    print(s);
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    print("[vision_client] PANIC!\n");
    loop {
        yield_now();
    }
}
