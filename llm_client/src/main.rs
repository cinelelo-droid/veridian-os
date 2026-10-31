#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::ipc::{LookupRequest, OP_LOOKUP, ServiceName};
use libveridian::llm_proto::*;
use libveridian::syscalls::{ipc_call, ipc_receive_timeout, ipc_send_timeout, print, yield_now};
use libveridian::types::{
    CHILD_CSPACE_REGISTRY_SLOT, CHILD_CSPACE_SELF_ENDPOINT_SLOT, CapRights, CapType, Capability,
    MessageRegisters, RecvOutput,
};
use libveridian::SYS_ERR_IPC_TIMEOUT;

const SEND_TIMEOUT_US: u64 = 5_000_000;
const RECV_TIMEOUT_US: u64 = 15_000_000;
const MAX_NEW_FIRST: u32 = 24;
const MAX_NEW_CANCEL: u32 = 12;
const PROMPT_A: &[u8] = b"VeridianOS is a";
const PROMPT_B: &[u8] = b"The kernel enforces";

fn lookup_service(name: &str) -> u64 {
    loop {
        let mut msg = MessageRegisters::new();
        msg.words[0] = OP_LOOKUP;
        let req = LookupRequest {
            name: ServiceName::from_str(name),
        };
        let words = req.name.into_words();
        msg.words[1] = words[0];
        msg.words[2] = words[1];
        msg.words[3] = words[2];
        msg.words[4] = words[3];
        msg.info.length = 5;
        let mut out = RecvOutput::new();
        ipc_call(CHILD_CSPACE_REGISTRY_SLOT, &msg, &mut out, 0);
        if out.words[0] == 0 && out.extra_caps_count > 0 {
            return out.cap_slots[0];
        }
        yield_now();
    }
}

fn send_request(endpoint: u64, words: &[u64; 8]) -> bool {
    let mut msg = MessageRegisters::new();
    msg.words.copy_from_slice(words);
    msg.info.length = 8;
    msg.info.label = LLM_PROTO_LABEL;
    msg.cap_transfer[0] = Some(Capability {
        cap_type: CapType::Endpoint,
        object_ref: CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        rights: CapRights::ALL,
        badge: 0,
    });
    msg.info.extra_caps = 1;
    ipc_send_timeout(endpoint, &msg, SEND_TIMEOUT_US) == 0
}

fn recv_message(session: u32, rid: u32) -> RecvOutput {
    let mut out = RecvOutput::new();
    let ret = ipc_receive_timeout(
        CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        &mut out,
        RECV_TIMEOUT_US,
    );
    if ret == SYS_ERR_IPC_TIMEOUT {
        fail("receive timeout");
    }
    if ret == u64::MAX {
        fail("receive failed");
    }
    if out.label != LLM_PROTO_LABEL {
        fail("response label mismatch");
    }
    if word0_version(out.words[0]) != LLM_PROTO_VERSION {
        fail("response version mismatch");
    }
    if ids_session(out.words[1]) != session || ids_request(out.words[1]) != rid {
        fail("response request id mismatch");
    }
    let op = word0_op(out.words[0]);
    if op == LLM_OP_ERROR {
        print("[llm_client] ERROR code=");
        print_u64(error_code(out.words[2]) as u64);
        print(" detail=");
        print_u64(error_detail(out.words[2]) as u64);
        print("\n");
        fail("service error");
    }
    out
}

fn open_session(endpoint: u64, prompt_len: usize, max_new: u32) -> u32 {
    let rid = 1u32;
    let mut words = [0u64; 8];
    words[0] = word0(LLM_OP_OPEN, LLM_PROTO_VERSION, 0);
    words[1] = ids_word(0, rid);
    words[2] = open_limits_word(max_new, prompt_len as u16);
    words[3] = open_temperature_word(0.0);
    words[4] = open_topk_word(0);
    words[5] = 0;
    if !send_request(endpoint, &words) {
        fail("open send failed");
    }
    let out = recv_message(0, rid);
    if word0_op(out.words[0]) != LLM_OP_OPENED {
        fail("expected OPENED");
    }
    let sid = out.words[2] as u32;
    print("[llm_client] open session id=");
    print_u64(sid as u64);
    print(" context=");
    print_u64(out.words[3]);
    print(" max_prompt=");
    print_u64(out.words[4]);
    print(" vocab=");
    print_u64(out.words[5]);
    print("\n");
    sid
}

fn send_prompt(endpoint: u64, sid: u32, prompt: &[u8], rid: &mut u32) {
    let mut offset = 0usize;
    while offset < prompt.len() {
        *rid += 1;
        let n = core::cmp::min(LLM_PROMPT_CHUNK_BYTES, prompt.len() - offset);
        let mut words = [0u64; 8];
        words[0] = word0(LLM_OP_PROMPT, LLM_PROTO_VERSION, 0);
        words[1] = ids_word(sid, *rid);
        words[2] = n as u64;
        put_text(&mut words, &prompt[offset..offset + n]);
        if !send_request(endpoint, &words) {
            fail("prompt send failed");
        }
        let out = recv_message(sid, *rid);
        if word0_op(out.words[0]) != LLM_OP_PROMPT_ACK {
            fail("expected PROMPT_ACK");
        }
        offset += n;
        if out.words[2] as usize != offset {
            fail("prompt acknowledgement mismatch");
        }
    }
    print("[llm_client] prompt submitted bytes=");
    print_u64(prompt.len() as u64);
    print("\n");
}

fn start_session(endpoint: u64, sid: u32, rid: &mut u32) -> RecvOutput {
    *rid += 1;
    let mut words = [0u64; 8];
    words[0] = word0(LLM_OP_START, LLM_PROTO_VERSION, 0);
    words[1] = ids_word(sid, *rid);
    if !send_request(endpoint, &words) {
        fail("start send failed");
    }
    recv_message(sid, *rid)
}

fn next_token(endpoint: u64, sid: u32, rid: &mut u32) -> RecvOutput {
    *rid += 1;
    let mut words = [0u64; 8];
    words[0] = word0(LLM_OP_NEXT, LLM_PROTO_VERSION, 0);
    words[1] = ids_word(sid, *rid);
    if !send_request(endpoint, &words) {
        fail("next send failed");
    }
    recv_message(sid, *rid)
}

fn print_token(out: &RecvOutput) {
    let n = token_text_len(out.words[2]) as usize;
    let text = take_text(&out.words, n);
    print("[llm_client] token id=");
    print_u64(token_id(out.words[2]) as u64);
    print(" text='");
    print_text(&text[..n]);
    print("'\n");
}

fn print_done(out: &RecvOutput) {
    let n = done_text_len(out.words[2]) as usize;
    let text = take_text(&out.words, n);
    print("[llm_client] DONE generated=");
    print_u64(done_generated(out.words[2]) as u64);
    print(" reason=");
    print_u64(done_reason(out.words[2]) as u64);
    if n > 0 {
        print(" final='");
        print_text(&text[..n]);
        print("'");
    }
    print("\n");
}

fn close_session(endpoint: u64, sid: u32, rid: &mut u32) {
    *rid += 1;
    let mut words = [0u64; 8];
    words[0] = word0(LLM_OP_CLOSE, LLM_PROTO_VERSION, 0);
    words[1] = ids_word(sid, *rid);
    if !send_request(endpoint, &words) {
        fail("close send failed");
    }
    let out = recv_message(sid, *rid);
    if word0_op(out.words[0]) != LLM_OP_CLOSED {
        fail("expected CLOSED");
    }
    print("[llm_client] closed session id=");
    print_u64(sid as u64);
    print(" released=");
    print_u64(out.words[2]);
    print("\n");
}

fn cancel_session(endpoint: u64, sid: u32, rid: &mut u32) {
    *rid += 1;
    let mut words = [0u64; 8];
    words[0] = word0(LLM_OP_CANCEL, LLM_PROTO_VERSION, 0);
    words[1] = ids_word(sid, *rid);
    if !send_request(endpoint, &words) {
        fail("cancel send failed");
    }
    let out = recv_message(sid, *rid);
    if word0_op(out.words[0]) != LLM_OP_CANCELLED {
        fail("expected CANCELLED");
    }
    print("[llm_client] CANCELLED session id=");
    print_u64(sid as u64);
    print(" released=");
    print_u64(out.words[2]);
    print("\n");
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print("[llm_client] Booting Ring 3 client...\n");
    let service = lookup_service("llm_agent");
    print("[llm_client] found llm_agent endpoint\n");

    // Session 1: a complete greedy generation, token by token.
    print("[llm_client] prompt='");
    print_text(PROMPT_A);
    print("'\n");
    let sid = open_session(service, PROMPT_A.len(), MAX_NEW_FIRST);
    let mut rid = 1u32;
    send_prompt(service, sid, PROMPT_A, &mut rid);
    let mut out = start_session(service, sid, &mut rid);
    let mut received = 0u32;
    loop {
        match word0_op(out.words[0]) {
            LLM_OP_TOKEN => {
                print_token(&out);
                received += 1;
                out = next_token(service, sid, &mut rid);
            }
            LLM_OP_DONE => {
                print_done(&out);
                break;
            }
            _ => fail("unexpected response during generation"),
        }
    }
    print("[llm_client] received_tokens=");
    print_u64(received as u64);
    print("\n");
    close_session(service, sid, &mut rid);

    // Session 2: cancel after three tokens. Cancellation is applied at a
    // request boundary, so no request is in flight when CANCEL is sent.
    print("[llm_client] prompt='");
    print_text(PROMPT_B);
    print("'\n");
    let sid2 = open_session(service, PROMPT_B.len(), MAX_NEW_CANCEL);
    let mut rid2 = 1u32;
    send_prompt(service, sid2, PROMPT_B, &mut rid2);
    let mut out = start_session(service, sid2, &mut rid2);
    let mut got = 0u32;
    while got < 3 {
        if word0_op(out.words[0]) != LLM_OP_TOKEN {
            fail("expected TOKEN before cancel");
        }
        print_token(&out);
        got += 1;
        if got < 3 {
            out = next_token(service, sid2, &mut rid2);
        }
    }
    cancel_session(service, sid2, &mut rid2);

    print("[llm_client] demo complete\n");
    loop {
        yield_now();
    }
}

fn fail(message: &str) -> ! {
    print("[llm_client] FAIL: ");
    print(message);
    print("\n");
    loop {
        yield_now();
    }
}

fn print_text(bytes: &[u8]) {
    match core::str::from_utf8(bytes) {
        Ok(text) => print(text),
        Err(_) => {
            const HEX: &[u8; 16] = b"0123456789abcdef";
            let mut buf = [0u8; 2];
            for &b in bytes {
                buf[0] = HEX[(b >> 4) as usize];
                buf[1] = HEX[(b & 0x0f) as usize];
                // SAFETY: HEX is ASCII.
                print(unsafe { core::str::from_utf8_unchecked(&buf) });
            }
        }
    }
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
    // SAFETY: only ASCII digits from `buf` are exposed.
    print(unsafe { core::str::from_utf8_unchecked(&buf[idx..]) });
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    print("[llm_client] PANIC!\n");
    loop {
        yield_now();
    }
}
