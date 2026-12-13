#![no_std]
#![no_main]

use core::panic::PanicInfo;
use libveridian::ipc::{LookupRequest, OP_LOOKUP, OP_PROCESS, ServiceName};
use libveridian::syscalls::{ipc_call, print, vspace_map_frame, yield_now};
use libveridian::types::{
    CHILD_CSPACE_REGISTRY_SLOT, CHILD_CSPACE_SCRATCH_FRAME_SLOT, CapRights, CapType, Capability,
    MessageRegisters, RecvOutput,
};

const SHARED_VADDR: u64 = 0x6000_0000_0000;
const FRAME_MAP_WRITE: u64 = 1;

extern crate alloc;
use alloc::{string::String, vec::Vec};

#[unsafe(no_mangle)]
pub extern "C" fn _start(arg_ptr: u64, arg_len: u64) -> ! {
    // Consume the START argv pair delivered by `spawn_agent`
    // (`b"agent\0"`) via the shared helper, under this agent's
    // `[vision_agent]` print tag (see `print` prefixes below);
    // the legacy zero pair returns untouched. Mirrors registry
    // placement: before heap setup and any IPC/main loop.
    libveridian::syscalls::log_delivered_argv("[vision_agent]", arg_ptr, arg_len);

    print("[vision_agent] Booting...\n");

    // ADR-0005: the loader pre-provisions this heap (zeroed, RW) from the
    // system manager's dedicated untypeds — no anon-mapping concession.
    let heap_size = libveridian::types::VISION_HEAP_SIZE;
    let heap_start = libveridian::types::AGENT_HEAP_BASE;
    libveridian::allocator::init_heap(heap_start as usize, heap_size as usize);
    print("[vision_agent] Heap initialized (pre-provisioned)!\n");
    let mut v: Vec<u8> = Vec::new();
    v.push(99);
    let s = String::from("Vision Matrix Ready\n");
    print(&s);

    let mut llm_endpoint = u64::MAX;

    // 1. Look up llm_agent from the Naming Server.
    // Exponential yield backoff (1..=1024 yields): a tight
    // lookup/yield ping-pong with the registry floods serial
    // and starves the very agent we are waiting to register.
    let mut backoff_yields: u64 = 1;
    loop {
        let mut lookup_msg = MessageRegisters::new();
        lookup_msg.words[0] = OP_LOOKUP;
        let req = LookupRequest {
            name: ServiceName::from_str("llm_agent"),
        };
        let req_words = req.name.into_words();
        lookup_msg.words[1] = req_words[0];
        lookup_msg.words[2] = req_words[1];
        lookup_msg.words[3] = req_words[2];
        lookup_msg.words[4] = req_words[3];
        lookup_msg.info.length = 5;

        let mut out = RecvOutput::new();
        ipc_call(CHILD_CSPACE_REGISTRY_SLOT, &lookup_msg, &mut out, 0);

        if out.words[0] == 0 && out.extra_caps_count > 0 {
            // Found it!
            llm_endpoint = out.cap_slots[0];
            print("[vision_agent] Found llm_agent at Naming Server!\n");
            break;
        } else {
            // Not found yet: back off, then retry.
            for _ in 0..backoff_yields {
                yield_now();
            }
            backoff_yields = (backoff_yields * 2).min(1024);
        }
    }

    // 2. Map the scratch frame and write to it
    let map_res = vspace_map_frame(
        CHILD_CSPACE_SCRATCH_FRAME_SLOT,
        SHARED_VADDR,
        FRAME_MAP_WRITE,
    );
    if map_res == u64::MAX {
        print("[vision_agent] Failed to map Scratch Frame!\n");
        loop {
            yield_now();
        }
    }

    let payload = b"Matriz de Visao Pronta\0";
    let shared_mem = unsafe { core::slice::from_raw_parts_mut(SHARED_VADDR as *mut u8, 32) };
    shared_mem[..payload.len()].copy_from_slice(payload);

    // 3. Send IPC to llm_agent with the frame capability
    let mut msg = MessageRegisters::new();
    msg.words[0] = OP_PROCESS;
    msg.info.length = 1;

    msg.cap_transfer[0] = Some(Capability {
        cap_type: CapType::Frame,
        object_ref: CHILD_CSPACE_SCRATCH_FRAME_SLOT,
        rights: CapRights::ALL, // Includes REVOKE for cross-root transfer
        badge: 0,
    });
    msg.info.extra_caps = 1;

    let mut out = RecvOutput::new();
    ipc_call(llm_endpoint, &msg, &mut out, 0);

    print("[vision_agent] Zero-Copy IPC Transaction complete. Idling...\n");

    loop {
        yield_now();
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    print("[vision_agent] PANIC!\n");
    loop {
        yield_now();
    }
}
