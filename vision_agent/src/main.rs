#![no_std]
#![no_main]

//! Vision service process.
//!
//! Ring 3 adapter around `vision-service`: it owns the service endpoint, the
//! naming-server registration and the capability bookkeeping for reply slots.
//! All image/OCR work happens in `vision-core` through the pure state machine;
//! this file contains no image logic.
//!
//! Requests and responses use the versioned protocol in `vision-protocol`.
//! Large images arrive as 48-byte fragments in ordinary 8-word IPC messages;
//! no cross-process pointer is dereferenced and no SharedFrame capability is
//! created.

extern crate alloc;

use core::panic::PanicInfo;

use libveridian::ipc::{OP_REGISTER, RegisterRequest, ServiceName};
use libveridian::syscalls::{
    cnode_revoke, ipc_call, ipc_receive, ipc_send_timeout, print, yield_now,
};
use libveridian::types::{
    AGENT_HEAP_BASE, CHILD_CSPACE_REGISTRY_SLOT, CHILD_CSPACE_SELF_ENDPOINT_SLOT,
    CapRights, CapType, Capability, MessageRegisters, RecvOutput, VISION_HEAP_SIZE,
};
use vision_protocol::{
    ProtoError, STATUS_BAD_LABEL, STATUS_BAD_REQUEST, WireMessage, decode_request,
    error_response,
};
use vision_service::{Outcome, Service};

const SEND_TIMEOUT_TICKS: u64 = 5_000;
const SERVICE_NAME: &str = "vision_agent";

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print("[vision_agent] Booting...\n");
    // ADR-0005: pre-provisioned, zeroed RW heap from the dedicated agent
    // untypeds. The service never requests anonymous memory.
    libveridian::allocator::init_heap(AGENT_HEAP_BASE as usize, VISION_HEAP_SIZE as usize);
    let (used, free) = libveridian::allocator::heap_stats();
    print("[vision_agent] heap used=");
    print_u64(used as u64);
    print(" free=");
    print_u64(free as u64);
    print("\n");

    register_with_naming_server();

    let mut service = Service::new();
    print("[vision_agent] ready service=");
    print(SERVICE_NAME);
    print(" proto=1\n");

    loop {
        // Reap sessions whose client stopped talking before blocking.
        let now = rdtsc();
        let swept = service.sweep(now);
        apply_revocations(swept);

        let mut out = RecvOutput::new();
        let received = ipc_receive(CHILD_CSPACE_SELF_ENDPOINT_SLOT, &mut out);
        if received == u64::MAX {
            continue;
        }
        let owner = out.sender_tid;
        let cap_slot = if out.extra_caps_count > 0 {
            Some(out.cap_slots[0])
        } else {
            None
        };
        let request = match decode_request(out.label, &out.words) {
            Ok(req) => req,
            Err(err) => {
                let status = match err {
                    ProtoError::BadMagic | ProtoError::BadVersion | ProtoError::ResponseBitSet => {
                        STATUS_BAD_LABEL
                    }
                    _ => STATUS_BAD_REQUEST,
                };
                if let Some(slot) = cap_slot {
                    let wire = error_response((out.label & 0x7F) as u8, status, 0);
                    let _ = send_wire(slot, &wire);
                    let _ = cnode_revoke(slot);
                }
                continue;
            }
        };
        let is_start = matches!(request, vision_protocol::Request::Start { .. });
        let outcome = service.handle(owner, cap_slot, request, now);
        if !deliver(outcome, owner, &mut service) {
            // A failed delivery means the client is no longer receiving.
            // Drop every session it owns and release their endpoints.
            let expired = service.expire_owner(owner);
            apply_revocations(expired);
        }
        if is_start {
            print("[vision_agent] start owner=");
            print_u64(owner);
            print(" sessions=");
            print_u64(service.session_count() as u64);
            print("\n");
        }
    }
}

fn register_with_naming_server() {
    loop {
        let mut msg = MessageRegisters::empty();
        msg.words[0] = OP_REGISTER;
        let req = RegisterRequest {
            name: ServiceName::from_str(SERVICE_NAME),
        };
        let words = req.name.into_words();
        msg.words[1..5].copy_from_slice(&words);
        msg.info.length = 5;
        msg.cap_transfer[0] = Some(Capability {
            cap_type: CapType::Endpoint,
            object_ref: CHILD_CSPACE_SELF_ENDPOINT_SLOT,
            rights: CapRights::ALL,
            badge: 0,
        });
        msg.info.extra_caps = 1;

        let mut out = RecvOutput::new();
        ipc_call(CHILD_CSPACE_REGISTRY_SLOT, &msg, &mut out, 0);
        if out.words[0] == 0 {
            print("[vision_agent] registered with naming server\n");
            return;
        }
        yield_now();
    }
}

/// Send every response produced by the service. Returns `false` if a send
/// failed or timed out, which the caller treats as client abandonment.
fn deliver(outcome: Outcome, owner: u64, service: &mut Service) -> bool {
    let mut ok = true;
    if let Some(action) = outcome.response {
        let result = send_wire(action.endpoint_slot, &action.message);
        if result != 0 {
            print("[vision_agent] send failed/timeout owner=");
            print_u64(owner);
            print("\n");
            ok = false;
        }
    }
    apply_revocations(outcome);
    let (used, free) = libveridian::allocator::heap_stats();
    if service.session_count() == 0 {
        print("[vision_agent] idle heap used=");
        print_u64(used as u64);
        print(" free=");
        print_u64(free as u64);
        print("\n");
    }
    ok
}

fn send_wire(slot: u64, wire: &WireMessage) -> u64 {
    let mut msg = MessageRegisters::empty();
    msg.words.copy_from_slice(&wire.words);
    msg.info.label = wire.label;
    msg.info.length = 8;
    ipc_send_timeout(slot, &msg, SEND_TIMEOUT_TICKS)
}

fn apply_revocations(outcome: Outcome) {
    for i in 0..outcome.revoke_count as usize {
        let slot = outcome.revoke[i];
        if slot != 0 && cnode_revoke(slot) == u64::MAX {
            print("[vision_agent] warning: reply cap revoke failed slot=");
            print_u64(slot);
            print("\n");
        }
    }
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
    print("[vision_agent] PANIC!\n");
    loop {
        yield_now();
    }
}
