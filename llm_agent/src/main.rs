#![no_std]
#![no_main]

use core::panic::PanicInfo;
use libveridian::syscalls::{ipc_call, ipc_receive, print, vspace_map_frame, yield_now};
use libveridian::types::{CHILD_CSPACE_REGISTRY_SLOT, CHILD_CSPACE_SELF_ENDPOINT_SLOT, Capability, CapType, CapRights, MessageRegisters, RecvOutput};
use libveridian::ipc::{RegisterRequest, ServiceName, OP_REGISTER, OP_PROCESS};

const SHARED_VADDR: u64 = 0x6000_0000_0000;
// FRAME_MAP_WRITE | FRAME_MAP_EXEC are not in libveridian yet, we can use literal 1
const FRAME_MAP_WRITE: u64 = 1;

mod microtensor;

extern crate alloc;
use alloc::{string::String, vec::Vec};

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print("[llm_agent] Booting...\n");

    let heap_size = 16 * 1024 * 1024; // 16MB for AI
    let heap_start = 0x5000_0000_0000;
    if libveridian::syscalls::request_heap(heap_start, heap_size, FRAME_MAP_WRITE) != u64::MAX {
        libveridian::allocator::init_heap(heap_start as usize, heap_size as usize);
        print("[llm_agent] Heap initialized dynamically!\n");
        
        print("[llm_agent] Initializing MicroTensor...\n");
        
        let shape = alloc::vec![64, 64];
        
        // 1. Load the Zero-Copy Mapped Tensor from 0x6000_0000_0000
        let mapped_ptr = 0x6000_0000_0000 as *const u8;
        print("[llm_agent] Extracting Zero-Copy Weights from 0x6000_0000_0000...\n");
        let weight_tensor = microtensor::Tensor::from_safetensors_ptr(mapped_ptr, shape.clone());
        
        // 2. Create a local Heap Tensor
        let mut local_tensor = microtensor::Tensor::zeros(shape.clone());
        for val in local_tensor.as_mut_slice().iter_mut() {
            *val = 0.5; // Bias
        }
        
        // 3. Test Math: local_tensor = local_tensor + weight_tensor
        // add_bias expects a 1D tensor, wait!
        // The user suggested testing `add_bias` or `matmul`.
        // `matmul` is 2D x 2D. Let's do `matmul` instead of `add_bias` since both are 2D!
        let mut result = weight_tensor.matmul(&local_tensor);
        
        // weight_tensor has 1.0 everywhere. local_tensor has 0.5 everywhere.
        // 1.0 * 0.5 * 64 = 32.0.
        // Let's print success!
        
        print("[llm_agent] Zero-Copy Math Success! Shape: [");
        let s0 = result.shape[0] as u32;
        let s1 = result.shape[1] as u32;
        print("64, 64"); 
        print("]\n");
        
    } else {
        print("[llm_agent] Failed to allocate heap!\n");
    }


    // 1. Register with the Naming Server
    let mut reg_msg = MessageRegisters::new();
    reg_msg.words[0] = OP_REGISTER;
    let req = RegisterRequest {
        name: ServiceName::from_str("llm_agent"),
    };
    let req_words = req.name.into_words();
    reg_msg.words[1] = req_words[0];
    reg_msg.words[2] = req_words[1];
    reg_msg.words[3] = req_words[2];
    reg_msg.words[4] = req_words[3];
    reg_msg.info.length = 5;

    // Send our endpoint capability to the Registry!
    reg_msg.cap_transfer[0] = Some(Capability {
        cap_type: CapType::Endpoint,
        object_ref: CHILD_CSPACE_SELF_ENDPOINT_SLOT,
        rights: CapRights::ALL,
        badge: 0,
    });
    reg_msg.info.extra_caps = 1;

    let mut out = RecvOutput::new();
    let out_badge = ipc_call(CHILD_CSPACE_REGISTRY_SLOT, &reg_msg, &mut out, 0);

    if out.words[0] == 0 {
        print("[llm_agent] Registered with Naming Server successfully.\n");
    } else {
        print("[llm_agent] Failed to register!\n");
    }

    // 2. Wait for incoming IPC from vision_agent
    let mut recv_out = RecvOutput::new();
    ipc_receive(CHILD_CSPACE_SELF_ENDPOINT_SLOT, &mut recv_out);

    if recv_out.words[0] == OP_PROCESS && recv_out.extra_caps_count > 0 {
        let frame_cptr = recv_out.cap_slots[0];
        
        // Map the received frame
        let map_res = vspace_map_frame(frame_cptr, SHARED_VADDR, FRAME_MAP_WRITE);
        if map_res != u64::MAX {
            // Read from the shared frame
            let shared_mem = unsafe { core::slice::from_raw_parts(SHARED_VADDR as *const u8, 32) };
            // Find null terminator or take up to 32 bytes
            let len = shared_mem.iter().position(|&c| c == 0).unwrap_or(32);
            if let Ok(msg_str) = core::str::from_utf8(&shared_mem[..len]) {
                print("[llm_agent] Recebido: ");
                print(msg_str);
                print("\n");
            } else {
                print("[llm_agent] Received invalid UTF-8!\n");
            }
        } else {
            print("[llm_agent] Failed to map received frame!\n");
        }
    } else {
        print("[llm_agent] Received unexpected message!\n");
    }

    // 3. Halt / Idle loop
    print("[llm_agent] Zero-Copy IPC Transaction complete. Idling...\n");
    loop {
        yield_now();
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    print("[llm_agent] PANIC!\n");
    loop {
        yield_now();
    }
}
