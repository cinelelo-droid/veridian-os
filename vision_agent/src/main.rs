#![no_std]
#![no_main]

use core::panic::PanicInfo;
use libveridian::ipc::{
    LookupRequest, OP_LOOKUP, OP_PROCESS, OP_REGISTER, REGISTER_SCOPE_BOOT_CLASS, RegisterRequest,
    ServiceName,
};
use libveridian::syscalls::{ipc_call, print, vspace_map_frame, yield_now};
use libveridian::types::{
    CHILD_CSPACE_REGISTRY_SLOT, CHILD_CSPACE_SCRATCH_FRAME_SLOT, CHILD_CSPACE_SELF_ENDPOINT_SLOT,
    CapRights, CapType, Capability, MessageRegisters, RecvOutput,
};

const SHARED_VADDR: u64 = 0x6000_0000_0000;
const FRAME_MAP_WRITE: u64 = 1;
/// F-LO-1-10: the registry lookup is bounded like every sibling
/// caller (vfs's BLK_LOOKUP_RETRIES=4096) — an unbounded retry spun
/// the agent forever on a lookup that never resolves.
const LOOKUP_RETRIES: u32 = 4096;

extern crate alloc;
use alloc::{string::String, vec::Vec};

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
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

    // registry-tidpin: self-register so the registry holds this
    // domain's name→tid binding — `llm_agent`'s scoped row names
    // `vision_agent` as its resolve member, and the member check reads
    // this row's kernel-written owner tid against the LOOKUP caller's
    // kernel-written `sender_tid`. The row itself is boot-class
    // scoped (the documented exception shape: it exists as the
    // binding's rendezvous, and nothing in-tree resolves it by name —
    // only the registry's member consult reads its owner field).
    let mut reg_msg = MessageRegisters::new();
    reg_msg.words[0] = OP_REGISTER;
    let req = RegisterRequest {
        name: ServiceName::from_str("vision_agent"),
    };
    let req_words = req.name.into_words();
    reg_msg.words[1] = req_words[0];
    reg_msg.words[2] = req_words[1];
    reg_msg.words[3] = req_words[2];
    reg_msg.words[4] = req_words[3];
    reg_msg.words[5] = REGISTER_SCOPE_BOOT_CLASS;
    reg_msg.info.length = 6;
    reg_msg.cap_transfer[0] = Some(Capability {
        cap_type: CapType::Endpoint,
        object_ref: CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        rights: CapRights::ALL,
        badge: 0,
    });
    reg_msg.info.extra_caps = 1;
    let mut out = RecvOutput::new();
    ipc_call(CHILD_CSPACE_REGISTRY_SLOT, &reg_msg, &mut out, 0);
    if out.words[0] == 0 {
        print("[vision_agent] registered 'vision_agent' (member binding)\n");
    } else {
        // A refused self-claim leaves the member binding absent — the
        // llm_agent LOOKUP below then fails closed into the parked
        // refusal, never minting to a wrong tid.
        print("[vision_agent] self-register refused — member binding absent\n");
    }

    let mut llm_endpoint = u64::MAX;

    // 1. Look up llm_agent from the Naming Server
    for _ in 0..LOOKUP_RETRIES {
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
            // Not found yet, yield and retry
            yield_now();
        }
    }

    // F-LO-1-10: typed refusal — the retry budget is spent and the
    // service never resolved; park like every other failure arm here
    // instead of spinning forever.
    if llm_endpoint == u64::MAX {
        print("[vision_agent] llm_agent lookup refused: retries exhausted\n");
        loop {
            yield_now();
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
        // a-ulib-corr (F-ULIB-1-8): construction-side metadata only —
        // only `object_ref` marshals over the wire; the kernel resolves
        // the slot's resident cap and the delivered copy carries its
        // rights as the kernel narrows them.
        rights: CapRights::ALL,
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
